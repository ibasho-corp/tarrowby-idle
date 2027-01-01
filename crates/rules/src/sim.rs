//! `Sim`: the content and the world together, the game's
//! [`TurnRules`] (`docs/architecture.md` §7.1). Each command goes to its
//! system; a refused command changes nothing. Declared by ticket 0201;
//! ticket 0204 owns it.
//!
//! `apply` runs a command on a copy and keeps the copy only when the
//! command went through, so a system may refuse after changing things and
//! nothing half-applies; `check` is the same run, thrown away.

use std::sync::Arc;

use shuyi_core::TurnRules;
use shuyi_core::hash::{StateHash, state_hash};

use crate::command::Command;
use crate::content::Content;
use crate::content::kinds::action::{ActionKind, Req};
use crate::event::{Discard, Event, Sink, VecSink};
use crate::ids::{ActionId, ProjectId};
use crate::refusal::Refusal;
use crate::state::{Activity, Until, World};
use crate::{
    away, bank_cmd, body, bundle, combat, draughts, farm, gear, ghosts, grove, hunt, in_use,
    kitchen, medicine, pets, projects, queue, ranch, rarity, settings, shelf, shop, tales, time,
    tracks, work,
};

/// The live game: the built content and the world it moves.
#[derive(Clone, Debug)]
pub struct Sim {
    /// The built content, shared.
    pub content: Arc<Content>,
    /// The saved, hashed state.
    pub world: World,
}

/// An endless game never ends: its `TurnRules::Outcome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Never {}

impl Sim {
    /// The steps of the `Advance` that `legal_commands` offers: ten minutes.
    pub const LEGAL_ADVANCE: u32 = 36_000;

    /// A new world on `content`, made with `seed`, from its start part
    /// (skills, characteristics, bank, tools, coins).
    #[must_use]
    pub fn new(content: Arc<Content>, seed: u64) -> Sim {
        let world = World::start(&content, seed);
        Sim { content, world }
    }

    /// The hash of the world: what replays, saves and the properties
    /// compare.
    #[must_use]
    pub fn hash(&self) -> StateHash {
        // A world is plain data: its `Serialize` never refuses.
        state_hash(&self.world).unwrap_or_default()
    }

    /// Whether station or project `p` is there: given at the start or built,
    /// itself or a grade of it.
    #[must_use]
    pub fn has_station(&self, p: ProjectId) -> bool {
        projects::grade(&self.content, &self.world, p).is_some()
    }

    /// Whether `req` is met. A track's level comes with the tracks system:
    /// until then, never.
    #[must_use]
    pub fn met(&self, req: &Req) -> bool {
        match req {
            Req::Skill(skill, at) => self.world.skill(*skill) >= *at,
            Req::Station(p) => self.has_station(*p),
            Req::Track(..) => false,
            Req::Item(item) => self.world.bank.owns(*item),
            Req::Upgrade(id) => self.world.upgrades.contains(id),
        }
    }

    /// The first of `reqs` not met.
    #[must_use]
    pub fn first_unmet<'a>(&self, reqs: &'a [Req]) -> Option<&'a Req> {
        reqs.iter().find(|r| !self.met(r))
    }

    /// Whether every requirement of `action` is met (an id this content
    /// doesn't have: no).
    #[must_use]
    pub fn unlocked(&self, action: ActionId) -> bool {
        action.0 < self.content.actions.len()
            && self
                .first_unmet(&self.content.actions.get(action).requires)
                .is_none()
    }

    /// Runs `command` with its events going to `sink` (the screens' list,
    /// an away report, or `Discard`): what `TurnRules::apply` does with a
    /// capped `VecSink`. The state never reads the sink, so any sink gives
    /// the same world. A refused command changes nothing and sends the
    /// sink nothing (it is checked first).
    pub fn apply_to(&mut self, command: &Command, sink: &mut dyn Sink) -> Result<(), Refusal> {
        self.check(command)?;
        let mut trial = self.clone();
        trial.run(command, sink)?;
        self.tell_uses(command, &mut trial, sink);
        trial.settle(command);
        self.world = trial.world;
        Ok(())
    }

    /// Counts the plain copies after `command`. The time loop did after each of its
    /// passes: `Advance` leaves it to it, so that advancing by nothing changes nothing.
    fn settle(&mut self, command: &Command) {
        if !matches!(command, Command::Advance { .. }) {
            self.world.gather();
        }
    }

    /// Says what is used in the place of something else after `command`, which
    /// made `trial` of this. The time loop tells of what time brings.
    fn tell_uses(&self, command: &Command, trial: &mut Sim, sink: &mut dyn Sink) {
        if !command.passes_time() {
            in_use::after_command(&self.world, trial, sink);
        }
    }

    /// [`Sim::send`], and what the player leaves for something else is noted, to go
    /// back to; what is over at once goes back to it, unless it was stopped.
    fn run(&mut self, command: &Command, sink: &mut dyn Sink) -> Result<(), Refusal> {
        if command.passes_time() {
            return self.send(command, sink);
        }
        let (busy, left) = (work::is_busy(&self.world), work::left_by(self));
        self.send(command, sink)?;
        work::note_left(self, left);
        let stops = matches!(
            command,
            Command::Stop | Command::Fight(combat::FightCmd::Flee)
        );
        if busy && !stops && self.world.activity.is_idle() {
            work::ended(self, sink);
        }
        Ok(())
    }

    /// Sends `command` to its system. On a refusal the caller throws this
    /// `Sim` away, so a system may refuse after changing it. While an away
    /// run is open only `CatchUp` goes through (§4.2).
    fn send(&mut self, command: &Command, sink: &mut dyn Sink) -> Result<(), Refusal> {
        if self.world.away.is_some() && !matches!(command, Command::CatchUp { .. }) {
            return Err(Refusal::CatchingUp);
        }
        match command {
            Command::Advance { steps } => {
                time::advance_by(self, u64::from(*steps), sink);
                Ok(())
            }
            Command::Away { seconds } => away::away(self, *seconds, sink),
            Command::CatchUp { steps } => away::catch_up(self, *steps, sink),
            Command::Start {
                action,
                target,
                until,
            } => work::start(self, *action, *target, *until, sink),
            Command::Stop => work::stop(self, sink),
            Command::Bank(c) => bank_cmd::apply(self, c, sink),
            Command::Gear(c) => gear::apply(self, c, sink),
            Command::Shop(c) => shop::apply(self, c, sink),
            Command::Body(c) => body::apply(self, c, sink),
            Command::Queue(c) => queue::apply(self, c, sink),
            Command::Fight(c) => combat::apply(self, c, sink),
            Command::Project(c) => projects::apply(self, c, sink),
            Command::Farm(c) => farm::apply(self, c, sink),
            Command::Ranch(c) => ranch::apply(self, c, sink),
            Command::Track(c) => tracks::apply(self, c, sink),
            Command::Kitchen(c) => kitchen::apply(self, c, sink),
            Command::Rare(c) => rarity::apply(self, c, sink),
            Command::Pet(c) => pets::apply(self, c, sink),
            Command::Tale(c) => tales::apply(self, c, sink),
            Command::Medicine(c) => medicine::apply(self, c, sink),
            Command::Grove(c) => grove::apply(self, c, sink),
            Command::Ghost(c) => ghosts::apply(self, c, sink),
            Command::Shelf(c) => shelf::apply(self, c, sink),
            Command::Camp(c) => hunt::camps::apply(self, c, sink),
            Command::Draught(c) => draughts::apply(self, c, sink),
            Command::Setting(c) => settings::apply(self, c, sink),
            #[cfg(feature = "cheats")]
            Command::Cheat(c) => crate::cheat::apply(self, c, sink),
        }
    }
}

impl TurnRules for Sim {
    type Command = Command;
    type Event = Event;
    type Error = Refusal;
    type Outcome = Never;

    fn check(&self, command: &Command) -> Result<(), Refusal> {
        // Time always passes, live unless an away run is open and away
        // only while one is: no need to simulate it to know.
        match (command, self.world.away.is_some()) {
            (Command::Advance { .. }, false) | (Command::CatchUp { .. }, true) => return Ok(()),
            (Command::Advance { .. }, true) => return Err(Refusal::CatchingUp),
            (Command::CatchUp { .. }, false) => return Err(Refusal::NotCatchingUp),
            _ => {}
        }
        let mut trial = self.clone();
        trial.run(command, &mut Discard)
    }

    fn apply(&mut self, command: &Command) -> Result<Vec<Event>, Refusal> {
        let mut trial = self.clone();
        let mut sink = VecSink::new(VecSink::LIVE_CAP);
        trial.run(command, &mut sink)?;
        self.tell_uses(command, &mut trial, &mut sink);
        trial.settle(command);
        self.world = trial.world;
        Ok(sink.events)
    }

    /// In a fixed order: `Stop` (when there is something to stop); `Start`
    /// of each known action that can start now, other than the one being
    /// worked, then of upgrading each thing that can be; `Engage` of each area the character can fight in now (any
    /// of its creatures); what the farm waits for (`farm::legal`); `Advance`
    /// of ten minutes; of each unlocked stack of two or more, selling half of what sells
    /// by itself, and making half the bundles there can be of the rest; selling one bundle
    /// of each kind, and breaking one up. While an away run is open, only
    /// `CatchUp`.
    fn legal_commands(&self) -> Vec<Command> {
        if self.world.away.is_some() {
            return vec![Command::CatchUp {
                steps: Self::LEGAL_ADVANCE,
            }];
        }
        let mut legal = Vec::new();
        if !matches!(self.world.activity, Activity::Idle | Activity::Dead { .. }) {
            legal.push(Command::Stop);
        }
        let working = self.world.activity.action();
        for action in self.content.actions.names.ids() {
            if working == Some(action) {
                continue;
            }
            if work::startable(self, action, None, Until::Forever).is_ok() {
                legal.push(Command::Start {
                    action,
                    target: None,
                    until: Until::Forever,
                });
            }
        }
        for (action, def) in self.content.actions.iter() {
            if def.kind != ActionKind::Improve || working == Some(action) {
                continue;
            }
            for (id, ..) in self.world.bank.instances.entries() {
                if work::startable(self, action, Some(id), Until::Forever).is_ok() {
                    legal.push(Command::Start {
                        action,
                        target: Some(id),
                        until: Until::Forever,
                    });
                }
            }
        }
        for area in self.content.areas.names.ids() {
            if combat::engageable(self, area, None).is_ok() {
                legal.push(Command::Fight(combat::FightCmd::Engage {
                    area,
                    creature: None,
                }));
            }
        }
        legal.extend(farm::legal(self));
        legal.push(Command::Advance {
            steps: Self::LEGAL_ADVANCE,
        });
        for (key, stack) in &self.world.bank.stacks {
            if stack.locked || stack.count < 2 {
                continue;
            }
            let what = crate::command::Holding::Stack(*key);
            let loose = bank_cmd::loose(self, *key);
            if loose < stack.count {
                let count = stack.count / 2;
                legal.push(Command::Bank(bank_cmd::BankCmd::Sell { what, count }));
            }
            let offer = bundle::offer(self, what).filter(|_| loose > 0);
            if let Some(most) = offer.map(|offer| offer.most()).filter(|most| *most > 0) {
                let count = most.div_ceil(2);
                legal.push(Command::Bank(bank_cmd::BankCmd::Bundle { what, count }));
            }
        }
        for key in self.world.bank.bundles.keys().copied() {
            if self.world.bank.stack(key).is_none_or(|stack| !stack.locked) {
                let one = bank_cmd::BankCmd::SellBundles { key, count: 1 };
                legal.push(Command::Bank(one));
            }
            let apart = bank_cmd::BankCmd::BreakUp { key, count: 1 };
            legal.push(Command::Bank(apart));
        }
        legal
    }

    fn outcome(&self) -> Option<Never> {
        None
    }
}
