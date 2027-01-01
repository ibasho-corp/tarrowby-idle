//! Events: what happened, for the screens, the away report and the bots
//! (`docs/architecture.md` §7.4). The state never reads a sink. Every
//! variant is declared here from the start; ticket 0204 adds coalescing.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::allow::{Off, Taker};
use crate::away::AwayReport;
use crate::ids::{ActionId, CharId, InstanceId, ItemId, SkillId, TagId, ToolKind};
use crate::in_use::{Role, Thing};
use crate::rarity::How;
use crate::state::{Rarity, StackKey};
use crate::units::{Band, Coins, Pts, Ql, Steps};
use crate::{
    combat, draughts, farm, ghosts, grove, hunt, medicine, pets, projects, ranch, roads, shelf,
    tales, tracks, trail, veins,
};

/// What happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Event {
    /// An attempt of an action ended.
    Completed {
        /// The action.
        action: ActionId,
        /// Whether it succeeded.
        success: bool,
    },
    /// A recipe became known (ticket 0215).
    Learned {
        /// The recipe.
        action: ActionId,
    },
    /// A skill gained points.
    Gained {
        /// The skill.
        skill: SkillId,
        /// By how much.
        by: Pts,
    },
    /// A characteristic gained points.
    CharGained {
        /// The characteristic.
        ch: CharId,
        /// By how much.
        by: Pts,
    },
    /// A skill crossed a whole level.
    Whole {
        /// The skill.
        skill: SkillId,
        /// The level reached.
        level: u8,
    },
    /// Stacked items came into the bank.
    Got {
        /// The stack.
        key: StackKey,
        /// How many.
        count: u64,
        /// Their quality.
        ql: Ql,
    },
    /// An instance was made.
    Made {
        /// The instance.
        instance: InstanceId,
        /// Its item.
        item: ItemId,
        /// Its quality.
        ql: Ql,
    },
    /// Something found, gathered or dropped had no room in the bank and is in the
    /// hold ([`crate::hold`]). `Got` says it again once it is taken.
    Held {
        /// The item.
        item: ItemId,
        /// How many came.
        count: u64,
    },
    /// The hold had one kind too many: all of this one, worth the least, is gone.
    ThrownAway {
        /// The item.
        item: ItemId,
        /// How many there were.
        count: u64,
    },
    /// Items were used up by an action.
    Used {
        /// The stack; for instances, their item and rarity at tier 0.
        key: StackKey,
        /// How many.
        count: u64,
    },
    /// Work used a ware of this item for the first time ever
    /// ([`crate::work::ware`]).
    WareUsed {
        /// Its item.
        item: ItemId,
    },
    /// An upgrade pass over an instance ended.
    Improved {
        /// The instance.
        instance: InstanceId,
        /// Its item.
        item: ItemId,
        /// Its quality before.
        from: Ql,
        /// Its quality now (the same, if every step missed).
        ql: Ql,
        /// Whether no step missed.
        clean: bool,
    },
    /// A worn instance got quality back, up to its best.
    Restored {
        /// The instance.
        instance: InstanceId,
        /// Its item.
        item: ItemId,
        /// Its quality before.
        from: Ql,
        /// Its quality now.
        ql: Ql,
    },
    /// Something in use is worn enough to be kept up as the character works,
    /// and there is nothing to do it with. Said once, as it gets there.
    CantRestore {
        /// Its item.
        item: ItemId,
        /// What it would take.
        tag: TagId,
    },
    /// A thing came out rare (or better). Its `Got` or `Made` came before,
    /// unless an upgrade made it so.
    Rarity {
        /// Its rarity.
        tier: Rarity,
        /// The item.
        item: ItemId,
        /// Which one, for a thing that doesn't stack.
        instance: Option<InstanceId>,
        /// How it came to be.
        how: How,
    },
    /// What was made of rare material came out ordinary.
    NotPassed {
        /// What was made.
        item: ItemId,
    },
    /// Work with rare material stopped before it worked, and the material is
    /// still there.
    RareLeft {
        /// The material.
        item: ItemId,
        /// Its rarity.
        tier: Rarity,
        /// Why.
        why: StopReason,
    },
    /// The lucky job failed or brought nothing.
    LuckLost {
        /// The work; `None` for a fight.
        action: Option<ActionId>,
    },
    /// Something that came in or got better is used from now on in the place of
    /// something else.
    TookOver {
        /// For what.
        role: Role,
        /// What was used.
        from: Thing,
        /// What is.
        to: Thing,
    },
    /// The character ate.
    Ate {
        /// The food.
        item: ItemId,
        /// Its quality.
        ql: Ql,
    },
    /// A meal ended, and nothing was there to eat next.
    MealOver {
        /// What it was.
        item: ItemId,
    },
    /// The activity stopped by itself.
    Stopped {
        /// Why.
        why: StopReason,
    },
    /// What only sped the work up ran out: it goes on without
    /// (`ActionDef::without`).
    WentWithout {
        /// The last it used.
        item: ItemId,
        /// What there is no more of.
        why: StopReason,
    },
    /// What the character did ended by itself, and it went back to gathering
    /// (`crate::work::ended`).
    WentBack {
        /// The gathering.
        to: ActionId,
    },
    /// Units or an instance were sold (ticket 0406).
    Sold {
        /// The item.
        item: ItemId,
        /// How many.
        count: u64,
        /// Their quality.
        ql: Ql,
    },
    /// Work sold what it made ([`crate::autosell`]), and was paid.
    AutoSold {
        /// The item.
        item: ItemId,
        /// How many.
        count: u64,
        /// What they paid.
        coins: Coins,
    },
    /// Units or instances were bought (ticket 0406).
    Bought {
        /// The item.
        item: ItemId,
        /// How many.
        count: u64,
        /// Their quality.
        ql: Ql,
    },
    /// Money changed.
    Coins {
        /// By how much, in the smallest coin.
        delta: i64,
    },
    /// The character cut up a corpse by itself between the foes of a fight, or
    /// missed. Its `Used`, `Got` and `Completed` came before.
    Butchered {
        /// The action that cuts its kind.
        action: ActionId,
        /// Whether it succeeded.
        success: bool,
        /// What came of it: each item and how many.
        got: Vec<(ItemId, u64)>,
    },
    /// Something in a fight.
    Combat(combat::CombatEvent),
    /// Something about a project.
    Project(projects::ProjectEvent),
    /// Something on the farm.
    Farm(farm::FarmEvent),
    /// Something on the ranch.
    Ranch(ranch::RanchEvent),
    /// Something on a track.
    Track(tracks::TrackEvent),
    /// Something about a pet.
    Pet(pets::PetEvent),
    /// Something about a tale.
    Tale(tales::TaleEvent),
    /// Something from the medicine bag.
    Medicine(medicine::MedicineEvent),
    /// Something with a goblin camp.
    Camp(hunt::camps::CampEvent),
    /// A great beast came or went.
    Beast(hunt::uniques::BeastEvent),
    /// Something with a blood draught.
    Draught(draughts::DraughtEvent),
    /// Something in the grove.
    Grove(grove::GroveEvent),
    /// Something about a vein.
    Vein(veins::VeinEvent),
    /// A trail is over.
    Trail(trail::TrailEvent),
    /// Something on a ghost hunt.
    Ghost(ghosts::GhostEvent),
    /// Something about a road.
    Road(roads::RoadEvent),
    /// Something about the shelf.
    Shelf(shelf::ShelfEvent),
    /// An away run was caught up.
    AwayOver(Box<AwayReport>),
    /// A patient paid for being treated (`crate::work::pay`).
    Paid {
        /// The action that treats them.
        action: ActionId,
        /// How much.
        coins: Coins,
    },
}

/// Why an activity stopped by itself. Saved inside an open away run's
/// report, so it reads back too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopReason {
    /// An input ran out.
    OutOfInputs(ItemId),
    /// An input that takes any of a kind ran out.
    OutOfAny(TagId),
    /// An input ran out in the one quality band the action takes.
    OutOfInputsIn(ItemId, Band),
    /// An input that takes any of a kind ran out in that band.
    OutOfAnyIn(TagId, Band),
    /// What may be used of an input that takes any of a kind ran out: the
    /// player switched the rest off.
    NoneAllowed(Taker, TagId, Off),
    /// The fire the work needs ran out of fuel; any of this feeds it, and
    /// what of it the player switched off, if that is why.
    OutOfFuel(TagId, Option<Off>),
    /// No tool of the kind is owned.
    NoTool(ToolKind),
    /// Its `Until` was met.
    UntilMet,
    /// The bank has no room.
    BankFull,
    /// The character died.
    Died,
    /// A system's own reason: its text key (`Cow::Borrowed("...")`; a
    /// saved one reads back owned).
    Rule(Cow<'static, str>),
}

/// Where events go: the live screens' list or an away report.
pub trait Sink {
    /// Takes one event.
    fn push(&mut self, e: Event);

    /// Simulated time has reached `now`: the events pushed until the next
    /// call happened then. The time loop calls it before each pass's
    /// firings; a sink that keeps no times ignores it.
    fn now(&mut self, _now: Steps) {}
}

/// The live sink: coalesces the `Gained`, `Got` and `Used` of one key
/// within one command into the first of them, and keeps at most `cap`
/// events, counting the rest. Made fresh for each command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VecSink {
    /// The events kept, in order.
    pub events: Vec<Event>,
    /// The most it keeps; 0 keeps every one.
    pub cap: u16,
    /// How many it dropped past `cap`.
    pub dropped: u32,
    /// Where each coalesced key's event is, and for `Got` its quality sum.
    merged: BTreeMap<Merge, (usize, u64)>,
}

/// What coalesces: one skill's gains, one stack's gets, one stack's uses, what
/// patients of a kind pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Merge {
    Gained(SkillId),
    Got(StackKey),
    Used(StackKey),
    Paid(ActionId),
}

impl VecSink {
    /// The most events a live command keeps: a long `Advance` reports
    /// its first ones, and its counts are in the state.
    pub const LIVE_CAP: u16 = 1_000;

    /// An empty sink that keeps at most `cap` events (0: every one).
    #[must_use]
    pub fn new(cap: u16) -> VecSink {
        VecSink {
            cap,
            ..VecSink::default()
        }
    }

    /// Folds `e` into the event already kept for its key; `false` when it
    /// has none.
    fn coalesce(&mut self, e: &Event) -> bool {
        let key = match e {
            Event::Gained { skill, .. } => Merge::Gained(*skill),
            Event::Got { key, .. } => Merge::Got(*key),
            Event::Used { key, .. } => Merge::Used(*key),
            Event::Paid { action, .. } => Merge::Paid(*action),
            _ => return false,
        };
        let Some((at, sum)) = self.merged.get_mut(&key) else {
            return false;
        };
        match (self.events.get_mut(*at), e) {
            (Some(Event::Gained { by, .. }), Event::Gained { by: more, .. }) => {
                *by = by.add_capped(*more);
            }
            (
                Some(Event::Got { count, ql, .. }),
                Event::Got {
                    count: more, ql: q, ..
                },
            ) => {
                *count = count.saturating_add(*more);
                *sum = sum.saturating_add(more.saturating_mul(u64::from(q.0)));
                let avg = sum.checked_div(*count).unwrap_or(0);
                *ql = Ql(u32::try_from(avg).unwrap_or(u32::MAX));
            }
            (Some(Event::Used { count, .. }), Event::Used { count: more, .. }) => {
                *count = count.saturating_add(*more);
            }
            (Some(Event::Paid { coins, .. }), Event::Paid { coins: more, .. }) => {
                coins.0 = coins.0.saturating_add(more.0);
            }
            _ => return false,
        }
        true
    }

    /// Remembers where the event just kept is, if it coalesces.
    fn remember(&mut self, e: &Event, at: usize) {
        let (key, sum) = match e {
            Event::Gained { skill, .. } => (Merge::Gained(*skill), 0),
            Event::Got { key, count, ql } => {
                (Merge::Got(*key), count.saturating_mul(u64::from(ql.0)))
            }
            Event::Used { key, .. } => (Merge::Used(*key), 0),
            Event::Paid { action, .. } => (Merge::Paid(*action), 0),
            _ => return,
        };
        self.merged.insert(key, (at, sum));
    }
}

impl Sink for VecSink {
    fn push(&mut self, e: Event) {
        if self.coalesce(&e) {
            return;
        }
        if self.cap == 0 || self.events.len() < usize::from(self.cap) {
            self.remember(&e, self.events.len());
            self.events.push(e);
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }
}

/// A sink that keeps nothing: for `check`, which only asks whether a
/// command goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Discard;

impl Sink for Discard {
    fn push(&mut self, _e: Event) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ItemId;

    fn got(item: u16, count: u64, ql: u32) -> Event {
        Event::Got {
            key: StackKey::common(ItemId(item)),
            count,
            ql: Ql(ql),
        }
    }

    #[test]
    fn coalesces_gains_gets_and_uses_of_one_key() {
        let mut sink = VecSink::default();
        let skill = SkillId(1);
        sink.push(Event::Gained { skill, by: Pts(5) });
        sink.push(got(0, 1, 100_000));
        sink.push(Event::Stopped {
            why: StopReason::UntilMet,
        });
        sink.push(got(0, 3, 200_000));
        sink.push(got(1, 1, 300_000));
        sink.push(Event::Gained { skill, by: Pts(7) });
        sink.push(Event::Used {
            key: StackKey::common(ItemId(2)),
            count: 2,
        });
        sink.push(Event::Used {
            key: StackKey::common(ItemId(2)),
            count: 1,
        });
        assert_eq!(
            sink.events,
            vec![
                Event::Gained { skill, by: Pts(12) },
                got(0, 4, 175_000),
                Event::Stopped {
                    why: StopReason::UntilMet
                },
                got(1, 1, 300_000),
                Event::Used {
                    key: StackKey::common(ItemId(2)),
                    count: 3
                },
            ]
        );
    }

    #[test]
    fn keeps_at_most_cap_and_counts_the_rest() {
        let mut sink = VecSink::new(2);
        sink.push(got(0, 1, 100_000));
        for a in 0..5 {
            sink.push(Event::Completed {
                action: crate::ids::ActionId(a),
                success: true,
            });
        }
        // A coalesced event takes no room, even past the cap.
        sink.push(got(0, 1, 100_000));
        assert_eq!(sink.events.len(), 2);
        assert_eq!(sink.events[0], got(0, 2, 100_000));
        assert_eq!(sink.dropped, 4);
    }
}
