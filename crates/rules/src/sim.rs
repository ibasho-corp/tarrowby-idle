//! `Sim`: the content and the world together, the game's
//! [`TurnRules`] (`docs/architecture.md` §7.1). Each command goes to its
//! system; a refused command changes nothing. Declared by ticket 0201;
//! ticket 0204 owns it.

use std::sync::Arc;

use shuyi_core::TurnRules;

use crate::command::Command;
use crate::content::Content;
use crate::event::{Event, Sink, VecSink};
use crate::refusal::Refusal;
use crate::state::World;
use crate::{
    away, bank_cmd, body, combat, farm, gear, kitchen, projects, queue, ranch, settings, shop,
    time, tracks, work,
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
    /// A new world on `content`, made with `seed`.
    #[must_use]
    pub fn new(content: Arc<Content>, seed: u64) -> Sim {
        Sim {
            content,
            world: World::new(seed),
        }
    }

    /// Sends `command` to its system. On a refusal the caller throws this
    /// `Sim` away, so a system may refuse after changing it.
    fn run(&mut self, command: &Command, sink: &mut dyn Sink) -> Result<(), Refusal> {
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
        let mut trial = self.clone();
        trial.run(command, &mut VecSink::default())
    }

    fn apply(&mut self, command: &Command) -> Result<Vec<Event>, Refusal> {
        let mut trial = self.clone();
        let mut sink = VecSink::default();
        trial.run(command, &mut sink)?;
        self.world = trial.world;
        Ok(sink.events)
    }

    fn legal_commands(&self) -> Vec<Command> {
        vec![Command::Advance { steps: 36_000 }]
    }

    fn outcome(&self) -> Option<Never> {
        None
    }
}
