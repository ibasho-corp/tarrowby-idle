//! The guide, followed by a bot (ticket 0603): a player who has just begun does
//! what the note in the sidebar says, one goal after the other, and only then
//! what it likes. The goals are the game's own (`shell::guide`), which the
//! balance example hands over as [`Lesson`]s.

use super::{Bot, Job};
use crate::bank_cmd::BankCmd;
use crate::combat::FightCmd;
use crate::command::{Command, Holding};
use crate::content::kinds::action::Req;
use crate::content::kinds::shop::Give;
use crate::ids::{ActionId, ItemId, ProjectId};
use crate::state::StackKey;
use crate::units::Ql;
use crate::work::familiarity::completions;

/// A goal of the guide, as a bot goes about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    /// This many attempts at an action.
    Do(ActionId, u32),
    /// This many of an item held.
    Hold(ItemId, u64),
    /// Every one of an item it made sold.
    Sell(ItemId),
    /// More bank slots bought.
    Slots,
    /// This many foes felled.
    Win(u64),
    /// This many steps of upgrading by an action.
    Upgrade(ActionId, u32),
    /// A tool of this quality.
    Tool(Ql),
    /// A station of this kind built.
    Build(ProjectId),
    /// This put in its station.
    Burn(ActionId),
}

impl Bot {
    /// The goal it is at: past every one it has met. One met once is done for
    /// good, whatever it uses up later.
    pub(super) fn learn(&mut self) {
        while self
            .guide
            .get(self.lesson)
            .is_some_and(|&lesson| self.knows(lesson))
        {
            self.lesson += 1;
        }
    }

    /// Whether `lesson` is met now.
    fn knows(&self, lesson: Lesson) -> bool {
        let (content, world) = (&self.sim.content, &self.sim.world);
        match lesson {
            Lesson::Do(action, n) | Lesson::Upgrade(action, n) => completions(world, action) >= n,
            Lesson::Hold(item, n) => self.have(item) >= n,
            Lesson::Sell(item) => self.log.made.contains_key(&item) && self.have(item) == 0,
            Lesson::Slots => world.bank.slots > content.tuning.start.bank_slots,
            Lesson::Win(n) => world.stats.kills >= n,
            Lesson::Tool(ql) => {
                let mut held = world.bank.instances.values();
                held.any(|i| i.best >= ql && content.items.get(i.item).tool.is_some())
            }
            Lesson::Build(station) => self.sim.has_station(station),
            Lesson::Burn(action) => {
                let rooms = world.projects.rooms.values();
                let mut loads = rooms.flat_map(|r| r.loads.iter().flatten());
                loads.any(|load| load.action == action) || completions(world, action) > 0
            }
        }
    }

    /// Whether the fight it is in was for a goal met since: it goes on to the
    /// next one.
    pub(super) fn has_won(&self) -> bool {
        let lesson = self.guide.get(self.lesson);
        lesson.is_some_and(|&l| matches!(l, Lesson::Win(_)) && self.knows(l))
    }

    /// The step towards the goal it is at; none once it is past the last, and
    /// for one it can do nothing for now.
    pub(super) fn guided(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        match *self.guide.get(self.lesson)? {
            Lesson::Do(action, n) => {
                let left = u64::from(n).saturating_sub(completions(&self.sim.world, action).into());
                self.run(action, left, job, 0)
            }
            Lesson::Hold(item, n) => self.get(item, n, job, 0),
            Lesson::Sell(item) => {
                let mut held = self.sim.world.bank.instances.iter();
                let one = held.find(|(_, i)| i.item == item);
                let what = one.map_or(Holding::Stack(StackKey::common(item)), |(&id, _)| {
                    Holding::Instance(id)
                });
                let sale = BankCmd::Sell {
                    what,
                    count: self.have(item),
                };
                // One it made and used up is made again.
                match self.have(item) {
                    0 => self.get(item, 1, job, 0),
                    _ => Some(Command::Bank(sale)),
                }
            }
            Lesson::Slots => self.buy(|give| matches!(give, Give::BankSlots(_))),
            Lesson::Win(_) => {
                let area = crate::combat::first_area(content)?;
                let creature = content.areas.get(area).foes.first().map(|&(c, _)| c);
                Some(Command::Fight(FightCmd::Engage { area, creature }))
            }
            Lesson::Tool(_) => self.better(job, true),
            Lesson::Build(station) => self.station(station, job, 0),
            Lesson::Burn(action) => self.burn(action, 1, job, 0),
            Lesson::Upgrade(action, _) => {
                let needs = self.sim.first_unmet(&content.actions.get(action).requires);
                match needs {
                    Some(&Req::Skill(skill, _)) => self.train(skill, job, 0),
                    _ => self.upgrade(job),
                }
            }
        }
    }
}
