//! Away time (`docs/architecture.md` §4.2, §10.7; ADR-0004): `Away` opens
//! a run capped by the rules, `CatchUp` simulates it in slices through the
//! same `advance_by` as live play, and the report folds what happened.
//!
//! Away equals live: `Away { seconds }` then `CatchUp`s that add up to the
//! credited steps leave the world exactly as one `Advance` of those steps
//! would, because both are the one event-to-event loop and the split law
//! holds for any slicing. While a run is open, `Sim` refuses every command
//! but `CatchUp` with `Refusal::CatchingUp`, so live frames never
//! interleave with away slices.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::body;
use crate::buffs;
use crate::combat::{self, CombatEvent};
use crate::draughts::DraughtEvent;
use crate::event::{Event, Sink, StopReason};
use crate::farm::{self, FarmEvent, Season};
use crate::hunt;
use crate::ids::{
    ActionId, AnimalId, CasketId, CharId, CreatureId, InstanceId, ItemId, ProjectId, RoadId,
    SkillId, SpeciesId, TagId,
};
use crate::in_use::{Role, Thing};
use crate::medicine::MedicineEvent;
use crate::mods::{self, Target};
use crate::pets::PetEvent;
use crate::projects::ProjectEvent;
use crate::ranch::RanchEvent;
use crate::rarity::{self, How};
use crate::refusal::Refusal;
use crate::roads::RoadEvent;
use crate::sim::Sim;
use crate::state::activity::is_zero;
use crate::state::{Activity, Rarity, StackKey, World};
use crate::time;
use crate::units::{Pts, Ql, Steps};
use crate::veins::VeinEvent;

/// An open away run: what is credited, what is left to simulate, and what
/// has happened so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayRun {
    /// The steps credited (the away time up to the cap).
    pub total: Steps,
    /// The steps not simulated yet.
    pub left: Steps,
    /// The away time past the cap, which is not simulated.
    pub beyond_cap: Steps,
    /// What happened so far.
    pub report: AwayReport,
}

/// What happened while away, folded into counts: the away card's numbers.
///
/// As a [`Sink`] it folds the events of the run; the skills and
/// characteristics that moved are read from the world after each slice
/// (`CatchUp`), since an event says how much was gained, not from where.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayReport {
    /// The steps credited and simulated.
    pub credited: Steps,
    /// The away time past the cap.
    pub beyond_cap: Steps,
    /// The Rested the time past the cap gave.
    pub rested_gained: Steps,
    /// The action being worked when the run opened; for work that goes back to
    /// what it took the place of (a thing brought back to its best, a dish
    /// learned), the one it goes back to.
    pub activity_at_start: Option<ActionId>,
    /// Whether it was a fight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fighting_at_start: bool,
    /// The one creature fought then; none for any of its area's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foe_at_start: Option<CreatureId>,
    /// The dish cooked to learn it, learned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned: Option<ActionId>,
    /// Why the activity last stopped by itself, and when (steps from the
    /// run's start); none when something went on after it.
    pub stopped: Option<(StopReason, Steps)>,
    /// Each time work ended by itself and the character went back to gathering, in
    /// order; the first ended what ran at the start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub went_back: Vec<WentBack>,
    /// Attempts completed, success or not.
    pub completions: u64,
    /// Each skill that moved: its points before and after.
    pub skills: BTreeMap<SkillId, (Pts, Pts)>,
    /// Each characteristic that moved: its points before and after.
    pub chars: BTreeMap<CharId, (Pts, Pts)>,
    /// What came in, by stack (single things by item): how many, and their
    /// raw quality summed (`count × ql`), so the average is exact.
    pub got: BTreeMap<StackKey, (u64, u64)>,
    /// Units used, by stack (instances by item and rarity).
    pub used: BTreeMap<StackKey, u64>,
    /// Of those, the single things.
    pub made: u64,
    /// Each instance upgraded: its quality before and after.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub upgraded: BTreeMap<InstanceId, (Ql, Ql)>,
    /// Each station upgraded: its quality before and after.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raised: BTreeMap<ProjectId, (Ql, Ql)>,
    /// The quality each worn instance got back, summed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub restored: BTreeMap<InstanceId, Ql>,
    /// What each thing upgraded or restored was: as plain copies are counted, the
    /// bank may know it by no number of its own any more ([`AwayReport::thing`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub things: BTreeMap<InstanceId, ItemId>,
    /// The worn things nothing was there to bring back, and what that takes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cant_restore: BTreeMap<ItemId, TagId>,
    /// Food eaten, by item.
    pub eaten: BTreeMap<ItemId, u32>,
    /// When the last meal was over with nothing next to eat (steps from the
    /// run's start).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meal_over: Option<Steps>,
    /// Cures the medicine bag ran out of, the arrow a fight shot last, and when
    /// (steps from the run's start).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ran_out: BTreeMap<ItemId, Steps>,
    /// Kills, by creature (the combat system folds its events here).
    pub kills: BTreeMap<CreatureId, u32>,
    /// The corpses the character cut by itself between fights, by the action
    /// that cuts them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub butchered: BTreeMap<ActionId, Butchered>,
    /// Deaths.
    pub deaths: u32,
    /// The animals born, and those that came home tamed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animals: Vec<AnimalId>,
    /// The coats owned for the first time, by kind, a bit each.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub coats: BTreeMap<SpeciesId, u8>,
    /// How often the character stepped back to heal.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rests: u32,
    /// What went to the hold for want of room, and how many: some may be gone since.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<ItemId, u64>,
    /// What the hold had no room for and was thrown away, and how many.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub thrown_away: BTreeMap<ItemId, u64>,
    /// What work sold as it was made: how many, and what they paid.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sold: BTreeMap<ItemId, (u64, u64)>,
    /// The wares that work used for the first time ever.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub wares_used: BTreeSet<ItemId>,
    /// Rare, supreme and fantastic items that came out.
    pub rarities: [u32; 3],
    /// The pets that came: each one's skill, and the time worked in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pets: Vec<(SkillId, Steps)>,
    /// What they were, the best [`AwayReport::FINDS`] of them, as they came.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finds: Vec<Find>,
    /// What was used in the place of something else, by what for: what was used
    /// when the run opened, and what is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub took_over: BTreeMap<Role, (Thing, Thing)>,
    /// Money gained (or lost), in the smallest coin.
    pub coins: i64,
    /// Of that, what patients paid, by the action that treats them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paid: BTreeMap<ActionId, u64>,
    /// The veins found and the ore taken, by the action that mines it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub veins: BTreeMap<ActionId, (u32, u64)>,
    /// The ores a vein was left alone for: the bank had no room for them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub no_room: BTreeSet<ActionId>,
    /// The caskets found.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub caskets: BTreeMap<CasketId, u32>,
    /// The steps of trails done.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub trail_steps: u32,
    /// The projects finished.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub built: BTreeSet<ProjectId>,
    /// The loads that were done, by station.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub loads: BTreeMap<ProjectId, u32>,
    /// The stations whose fire went out for want of fuel.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub went_out: BTreeSet<ProjectId>,
    /// The stations where something done waits for room in the bank.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub waits: BTreeSet<ProjectId>,
    /// The stations that load themselves again and had nothing left to load.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub ran_dry: BTreeSet<ProjectId>,
    /// The last creature that was too much, and the easier one fought since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<(CreatureId, CreatureId)>,
    /// `World.now` when the run opened.
    pub from: Steps,
    /// The time of the latest events, from the time loop.
    pub at: Steps,
    /// Stretches finished, by road.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roads: BTreeMap<RoadId, u8>,
    /// What became of camps, and the great beasts that turned up.
    #[serde(default, skip_serializing_if = "crate::state::is_default")]
    pub hunt: hunt::Told,
    /// The season that began, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<Season>,
}

/// What the character cut of one kind of corpse by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Butchered {
    /// The corpses cut.
    pub cut: u32,
    /// The attempts that missed, which keep the corpse.
    pub missed: u32,
    /// What came of them, by item.
    pub got: BTreeMap<ItemId, u64>,
}

impl Butchered {
    /// Adds `more`.
    fn join(&mut self, more: Butchered) {
        let Butchered { cut, missed, got } = more;
        self.cut.add(cut);
        self.missed.add(missed);
        summed(&mut self.got, got);
    }
}

/// Work that ended by itself while away, and what went on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WentBack {
    /// Why it ended.
    pub why: StopReason,
    /// The gathering the character went back to.
    pub to: ActionId,
    /// When, in steps from the run's start.
    pub at: Steps,
}

/// Something found rare or better while away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Find {
    /// Its rarity.
    pub tier: Rarity,
    /// The item.
    pub item: ItemId,
    /// Which one, for a thing that doesn't stack.
    pub instance: Option<InstanceId>,
    /// Whether it came from a rare material, not by a lucky moment.
    pub passed: bool,
    /// When, in steps from the run's start.
    pub at: Steps,
}

impl Sink for AwayReport {
    fn push(&mut self, e: Event) {
        match e {
            Event::Completed { .. } => {
                self.completions = self.completions.saturating_add(1);
                self.stopped = None;
            }
            Event::Got { key, count, ql } => self.came(key, count, ql),
            Event::Used { key, count } => self.spent(key, count),
            Event::Made { item, ql, .. } => {
                self.made = self.made.saturating_add(1);
                self.came(StackKey::common(item), 1, ql);
            }
            Event::Improved { from, ql, .. } if from == ql => {}
            Event::Improved { instance, item, from, ql, .. } => {
                self.things.insert(instance, item);
                self.upgraded.entry(instance).or_insert((from, ql)).1 = ql;
            }
            Event::Restored { instance, item, from, ql } => {
                self.got_back((instance, item), ql.sub_floor(from));
            }
            Event::CantRestore { item, tag } => {
                self.cant_restore.insert(item, tag);
            }
            Event::MealOver { .. } => self.meal_over = Some(self.since()),
            Event::Learned { action } => self.learned = Some(action),
            Event::Combat(CombatEvent::Spawned { .. }) => self.stopped = None,
            Event::Ate { item, .. } => {
                self.meal_over = None;
                let n = self.eaten.entry(item).or_default();
                *n = n.saturating_add(1);
            }
            // Nothing new: the thing was as rare already. A sure material is counted
            // among what came.
            Event::Rarity { how: How::Again | How::Sure, .. } => {}
            Event::Rarity { tier, item, instance, how } => {
                self.found(Find {
                    tier,
                    item,
                    instance,
                    passed: how == How::Passed,
                    at: self.since(),
                });
            }
            Event::TookOver { role, from, to } => self.took_over(&role, from, to),
            Event::Pet(PetEvent::Joined { skill, after }) => self.pets.push((skill, after)),
            Event::Coins { delta } => self.coins = self.coins.saturating_add(delta),
            Event::Paid { action, coins } => self.was_paid(action, coins.0),
            Event::Combat(CombatEvent::Killed { creature, .. }) => {
                self.kills.entry(creature).or_default().add(1);
            }
            Event::Butchered { action, success, got } => self.cut_up(action, (success, got)),
            Event::Combat(CombatEvent::Died { .. }) => self.deaths = self.deaths.saturating_add(1),
            Event::Road(RoadEvent::Stretch { road, .. }) => {
                let n = self.roads.entry(road).or_insert(0);
                *n = n.saturating_add(1);
            }
            Event::Vein(event) => self.dug(&event),
            Event::Combat(CombatEvent::Fled) => self.rests = self.rests.saturating_add(1),
            Event::Held { item, count } => self.held.entry(item).or_default().add(count),
            Event::ThrownAway { item, count } => {
                self.thrown_away.entry(item).or_default().add(count);
            }
            Event::AutoSold { item, count, coins } => self.was_sold(item, (count, coins.0)),
            Event::WareUsed { item } => self.wares_used.extend([item]),
            Event::Stopped { why } => self.stopped = Some((why, self.since())),
            Event::WentBack { to } => self.gathers(to),
            Event::Project(event) => self.burnt(&event),
            Event::Combat(CombatEvent::Settled { from, to }) => self.settled = Some((from, to)),
            Event::Medicine(MedicineEvent::Out { item, .. })
            | Event::WentWithout { item, .. }
            | Event::Draught(DraughtEvent::Over { item })
            | Event::Combat(CombatEvent::NoArrows { item } | CombatEvent::NoTraps { item }) => {
                self.ran_out.insert(item, self.since());
            }
            Event::Ranch(RanchEvent::Born { animal } | RanchEvent::Joined { animal }) => {
                self.animals.push(animal);
            }
            Event::Ranch(RanchEvent::Coat { species, coat, .. }) => {
                *self.coats.entry(species).or_default() |= 1 << coat.min(7);
            }
            Event::Farm(FarmEvent::Season { season }) => self.season = Some(season),
            Event::Camp(event) => self.hunt.camps.note(&event),
            Event::Beast(event) => self.hunt.beasts.note(&event),
            // Skills and characteristics are read from the world after each
            // slice.
            Event::Gained { .. }
            | Event::CharGained { .. }
            | Event::Whole { .. }
            | Event::LuckLost { .. }
            | Event::NotPassed { .. }
            | Event::RareLeft { .. }
            // Player commands: never while away.
            | Event::Sold { .. }
            | Event::Bought { .. }
            | Event::Combat(_)
            | Event::Farm(_)
            | Event::Ranch(_)
            | Event::Track(_)
            // What lay at its end is counted with the rest.
            | Event::Trail(_)
            // What it used is counted with the rest.
            | Event::Medicine(_)
            | Event::Grove(_)
            | Event::Draught(_)
            | Event::AwayOver(_) => {}
        }
    }

    fn now(&mut self, now: Steps) {
        self.at = now;
    }
}

impl AwayReport {
    /// The item of the thing `id` it says was upgraded or restored: as noted, or as
    /// the bank has it in a report saved before that was noted.
    #[must_use]
    pub fn thing(&self, world: &World, id: InstanceId) -> Option<ItemId> {
        let held = || world.bank.instances.get(&id).map(|held| held.item);
        self.things.get(&id).copied().or_else(held)
    }

    /// The worn thing `id`, an `item`, got `by` of its quality back.
    fn got_back(&mut self, (id, item): (InstanceId, ItemId), by: Ql) {
        self.cant_restore.remove(&item);
        self.things.insert(id, item);
        let back = self.restored.entry(id).or_default();
        *back = Ql(back.0.saturating_add(by.0));
    }

    /// The patient of `action` paid `coins`.
    fn was_paid(&mut self, action: ActionId, coins: u64) {
        let delta = i64::try_from(coins).unwrap_or(i64::MAX);
        self.coins = self.coins.saturating_add(delta);
        let paid = self.paid.entry(action).or_default();
        *paid = paid.saturating_add(coins);
    }

    /// What patients paid, and the rest of the money gained or lost.
    #[must_use]
    pub fn earned(&self) -> (u64, i64) {
        let paid = self
            .paid
            .values()
            .fold(0, |all: u64, n| all.saturating_add(*n));
        let rest = i64::try_from(paid).unwrap_or(i64::MAX);
        (paid, self.coins.saturating_sub(rest))
    }

    /// The most finds a report names.
    pub const FINDS: usize = 40;

    /// Notes a thing found rare or better.
    fn found(&mut self, find: Find) {
        let Some(at) = rarity::place(find.tier) else {
            return;
        };
        self.rarities[at] = self.rarities[at].saturating_add(1);
        self.name(find);
    }

    /// Adds `find` to those named, of which the best stay.
    fn name(&mut self, find: Find) {
        self.finds.push(find);
        if self.finds.len() > Self::FINDS {
            // The plainest goes, the oldest of those.
            let all = self.finds.iter().enumerate();
            if let Some((least, _)) = all.min_by_key(|(_, f)| f.tier) {
                self.finds.remove(least);
            }
        }
    }

    /// Notes a corpse cut by `action`, or missed, and what came of it.
    fn cut_up(&mut self, action: ActionId, (success, got): (bool, Vec<(ItemId, u64)>)) {
        let one = Butchered {
            cut: success.into(),
            missed: (!success).into(),
            got: got.into_iter().collect(),
        };
        self.all_cut(BTreeMap::from([(action, one)]));
    }

    /// Adds the corpses `more` cut.
    fn all_cut(&mut self, more: BTreeMap<ActionId, Butchered>) {
        for (action, more) in more {
            self.butchered.entry(action).or_default().join(more);
        }
    }

    /// Notes what came of digging: veins, their ore, caskets and trails.
    fn dug(&mut self, event: &VeinEvent) {
        match event {
            VeinEvent::Found { action, .. } => {
                let row = self.veins.entry(*action).or_default();
                row.0 = row.0.saturating_add(1);
            }
            VeinEvent::Taken { action, count } => {
                let row = self.veins.entry(*action).or_default();
                row.1 = row.1.saturating_add((*count).into());
            }
            VeinEvent::Casket { casket, .. } => {
                let n = self.caskets.entry(*casket).or_default();
                *n = n.saturating_add(1);
            }
            VeinEvent::Step { .. } => {
                self.trail_steps = self.trail_steps.saturating_add(1);
            }
            VeinEvent::NoRoom { action } => {
                self.no_room.insert(*action);
            }
            VeinEvent::Dry { .. } | VeinEvent::Map { .. } => {}
        }
    }

    /// Notes what came of building and of the stations.
    fn burnt(&mut self, event: &ProjectEvent) {
        match *event {
            ProjectEvent::Raised { from, ql, .. } if from == ql => {}
            ProjectEvent::Raised {
                project, from, ql, ..
            } => {
                self.raised.entry(project).or_insert((from, ql)).1 = ql;
            }
            ProjectEvent::Built { project, .. } => {
                self.built.insert(project);
            }
            ProjectEvent::Burnt { station, waits, .. } => {
                if waits {
                    self.waits.insert(station);
                }
                let n = self.loads.entry(station).or_default();
                *n = n.saturating_add(1);
            }
            ProjectEvent::Out { station, .. } => {
                self.went_out.insert(station);
            }
            ProjectEvent::Dry { station, .. } => {
                self.ran_dry.insert(station);
            }
            ProjectEvent::Piece { .. } => {}
        }
    }

    /// Notes that `to` is used in the place of `from`: of several that came one
    /// after the other, the first that was used and the last.
    fn took_over(&mut self, role: &Role, from: Thing, to: Thing) {
        let row = self.took_over.entry(role.clone()).or_insert((from, to));
        row.1 = to;
        if row.0.what == row.1.what {
            self.took_over.remove(role);
        }
    }

    /// Notes `count` of `key` used up: of what ran out there was more (a jar
    /// was done).
    fn spent(&mut self, key: StackKey, count: u64) {
        let n = self.used.entry(key).or_default();
        *n = n.saturating_add(count);
        self.ran_out.remove(&key.item);
    }

    /// Notes `count` of `key` at quality `ql`.
    fn came(&mut self, key: StackKey, count: u64, ql: Ql) {
        let (n, sum) = self.got.entry(key).or_default();
        *n = n.saturating_add(count);
        *sum = sum.saturating_add(count.saturating_mul(u64::from(ql.0)));
    }

    /// The steps from the run's start to the latest events.
    const fn since(&self) -> Steps {
        Steps(self.at.0.saturating_sub(self.from.0))
    }

    /// Adds the report of the run after this one, for a player who has read
    /// neither: they become one, over both times. It takes `next` apart by
    /// name, so that nothing a report says later can be forgotten here.
    pub fn join(&mut self, next: AwayReport) {
        let AwayReport {
            credited,
            beyond_cap,
            rested_gained,
            activity_at_start,
            fighting_at_start,
            foe_at_start,
            learned,
            stopped,
            went_back,
            completions,
            skills,
            chars,
            got,
            used,
            made,
            upgraded,
            raised,
            restored,
            things,
            cant_restore,
            eaten,
            meal_over,
            ran_out,
            kills,
            butchered,
            deaths,
            animals,
            coats,
            rests,
            held,
            thrown_away,
            sold,
            wares_used,
            rarities,
            pets,
            finds,
            coins,
            paid,
            veins,
            no_room,
            caskets,
            trail_steps,
            built,
            loads,
            went_out,
            waits,
            ran_dry,
            settled,
            from: _,
            at,
            roads,
            hunt,
            season,
            took_over,
        } = next;
        let first = self.credited.0.saturating_add(self.beyond_cap.0);
        let later = |at: Steps| Steps(first.saturating_add(at.0));
        self.began(activity_at_start, fighting_at_start, foe_at_start);
        self.latest(learned, settled, season);
        let over = self.meal_over.filter(|_| eaten.is_empty());
        self.meal_over = meal_over.map(later).or(over);
        let went_on = completions > 0 || !kills.is_empty();
        self.stops((stopped, went_back), later, went_on);
        self.lasted(credited, beyond_cap, rested_gained);
        self.completions.add(completions);
        self.made.add(made);
        self.fell_back(deaths, rests);
        self.trail_steps.add(trail_steps);
        self.earned_more(coins, paid, sold);
        let tiers = self.rarities.iter_mut().zip(rarities);
        tiers.for_each(|(have, n)| have.add(n));
        moved_on(&mut self.skills, skills);
        moved_on(&mut self.chars, chars);
        moved_on(&mut self.upgraded, upgraded);
        let unused = |item: &ItemId| used.keys().all(|key| key.item != *item);
        self.ran_out.retain(|item, _| unused(item));
        self.ran_out
            .extend(ran_out.into_iter().map(|(item, at)| (item, later(at))));
        self.cant_restore.extend(cant_restore);
        self.things.extend(things);
        summed(&mut self.got, got);
        summed(&mut self.veins, veins);
        summed(&mut self.used, used);
        self.lacked_room(held, thrown_away, no_room);
        self.wares_used.extend(wares_used);
        summed(&mut self.restored, restored);
        summed(&mut self.eaten, eaten);
        summed(&mut self.kills, kills);
        self.all_cut(butchered);
        summed(&mut self.caskets, caskets);
        summed(&mut self.loads, loads);
        summed(&mut self.roads, roads);
        self.hunt.join(hunt);
        self.animals.extend(animals);
        self.owned(coats, took_over);
        self.pets.extend(pets);
        self.stations(raised, [built, went_out, waits, ran_dry]);
        self.found_later(finds, first);
        self.at = at;
    }

    /// Adds what had no room in the run after this one.
    fn lacked_room(
        &mut self,
        held: BTreeMap<ItemId, u64>,
        thrown_away: BTreeMap<ItemId, u64>,
        no_room: BTreeSet<ActionId>,
    ) {
        summed(&mut self.held, held);
        summed(&mut self.thrown_away, thrown_away);
        self.no_room.extend(no_room);
    }

    /// Adds the times of the run after this one.
    fn lasted(&mut self, credited: Steps, beyond_cap: Steps, rested_gained: Steps) {
        self.credited.0.add(credited.0);
        self.beyond_cap.0.add(beyond_cap.0);
        self.rested_gained.0.add(rested_gained.0);
    }

    /// Adds the deaths of the run after this one, and how often it stepped back.
    fn fell_back(&mut self, deaths: u32, rests: u32) {
        self.deaths.add(deaths);
        self.rests.add(rests);
    }

    /// Work sold `count` of `item` as it made them, for `coins`.
    fn was_sold(&mut self, item: ItemId, (count, coins): (u64, u64)) {
        self.coins = self.coins.saturating_add_unsigned(coins);
        let (n, paid) = self.sold.entry(item).or_default();
        n.add(count);
        paid.add(coins);
    }

    /// Adds the money of the run after this one, and what of it patients and goods paid.
    fn earned_more(
        &mut self,
        coins: i64,
        paid: BTreeMap<ActionId, u64>,
        sold: BTreeMap<ItemId, (u64, u64)>,
    ) {
        self.coins = self.coins.saturating_add(coins);
        summed(&mut self.paid, paid);
        summed(&mut self.sold, sold);
    }

    /// Adds what came of building and of the stations in the run after this one:
    /// `raised` in quality, built, out, waiting for room, and with nothing to load.
    fn stations(
        &mut self,
        raised: BTreeMap<ProjectId, (Ql, Ql)>,
        [built, went_out, waits, ran_dry]: [BTreeSet<ProjectId>; 4],
    ) {
        moved_on(&mut self.raised, raised);
        self.built.extend(built);
        self.went_out.extend(went_out);
        self.waits.extend(waits);
        self.ran_dry.extend(ran_dry);
    }

    /// Names the finds of the run after this one, which was `first` steps long.
    fn found_later(&mut self, finds: Vec<Find>, first: u64) {
        for mut find in finds {
            find.at = Steps(first.saturating_add(find.at.0));
            self.name(find);
        }
    }

    /// Adds the coats the run after this one owned first, and what it used in the
    /// place of something else.
    fn owned(&mut self, coats: BTreeMap<SpeciesId, u8>, took_over: BTreeMap<Role, (Thing, Thing)>) {
        for (role, (from, to)) in took_over {
            self.took_over(&role, from, to);
        }
        for (species, new) in coats {
            *self.coats.entry(species).or_default() |= new;
        }
    }

    /// The most times going back to gathering is told: the last ones.
    const WENT_BACK: usize = 8;

    /// Notes that the work that stopped last gave way to gathering.
    fn gathers(&mut self, to: ActionId) {
        let why = self.stopped.take();
        let why = why.map_or(StopReason::UntilMet, |(why, _)| why);
        let at = self.since();
        self.back_to([WentBack { why, to, at }]);
    }

    /// Notes what work ended and what went on.
    fn back_to(&mut self, then: impl IntoIterator<Item = WentBack>) {
        self.went_back.extend(then);
        let past = self.went_back.len().saturating_sub(Self::WENT_BACK);
        self.went_back.drain(..past);
    }

    /// What stopped the run after this one, which `went_on` after this one's
    /// own stop or not, and the gathering it went back to; its times are told `later`.
    fn stops(
        &mut self,
        (stopped, went_back): (Option<(StopReason, Steps)>, Vec<WentBack>),
        later: impl Fn(Steps) -> Steps,
        went_on: bool,
    ) {
        let stopped = stopped.map(|(why, when)| (why, later(when)));
        self.back_to(went_back.into_iter().map(|b| WentBack {
            at: later(b.at),
            ..b
        }));
        if went_on {
            self.stopped = None;
        }
        self.stopped = stopped.or(self.stopped.take());
    }

    /// The dish learned, the easier foe and the season, as last told.
    fn latest(
        &mut self,
        learned: Option<ActionId>,
        settled: Option<(CreatureId, CreatureId)>,
        season: Option<Season>,
    ) {
        self.learned = learned.or(self.learned);
        self.settled = settled.or(self.settled);
        self.season = season.or(self.season);
    }

    /// What ran when the run after this one opened, for one that opened with
    /// nothing under way.
    fn began(&mut self, action: Option<ActionId>, fighting: bool, foe: Option<CreatureId>) {
        if self.activity_at_start.is_none() && !self.fighting_at_start {
            self.activity_at_start = action;
            self.fighting_at_start = fighting;
            self.foe_at_start = foe;
        }
    }

    /// Notes the skills and characteristics that moved over a slice:
    /// `skills` and `chars` were the world's at its start, and `sim` is
    /// the world at its end. A first move keeps where it started from;
    /// every move updates where it is now.
    fn settle(&mut self, skills: &[Pts], chars: &[Pts], sim: &Sim) {
        settle_into(&mut self.skills, skills, &sim.world.skills, SkillId);
        settle_into(&mut self.chars, chars, &sim.world.chars, CharId);
    }
}

/// Goes on from `map`'s last values to `next`'s: the first value either had,
/// and the last.
fn moved_on<K: Ord, V: Copy>(map: &mut BTreeMap<K, (V, V)>, next: BTreeMap<K, (V, V)>) {
    for (id, moved) in next {
        map.entry(id).or_insert(moved).1 = moved.1;
    }
}

/// An amount of a report, which two reports add up.
trait Amount: Copy + Default {
    /// Adds `more`, as far as it goes.
    fn add(&mut self, more: Self);
}

impl Amount for u8 {
    fn add(&mut self, more: u8) {
        *self = self.saturating_add(more);
    }
}

impl Amount for u32 {
    fn add(&mut self, more: u32) {
        *self = self.saturating_add(more);
    }
}

impl Amount for u64 {
    fn add(&mut self, more: u64) {
        *self = self.saturating_add(more);
    }
}

impl Amount for Ql {
    fn add(&mut self, more: Ql) {
        self.0.add(more.0);
    }
}

impl<A: Amount, B: Amount> Amount for (A, B) {
    fn add(&mut self, more: (A, B)) {
        self.0.add(more.0);
        self.1.add(more.1);
    }
}

/// Adds `next`'s amounts to `map`'s.
fn summed<K: Ord, V: Amount>(map: &mut BTreeMap<K, V>, next: BTreeMap<K, V>) {
    for (id, more) in next {
        map.entry(id).or_default().add(more);
    }
}

/// For each index whose value went from `was` to `now`, keeps the first
/// value it had in `map` and sets where it is now.
fn settle_into<K: Ord>(
    map: &mut BTreeMap<K, (Pts, Pts)>,
    was: &[Pts],
    now: &[Pts],
    id: impl Fn(u16) -> K,
) {
    for (i, (a, b)) in was.iter().zip(now).enumerate() {
        if a == b {
            continue;
        }
        let Ok(i) = u16::try_from(i) else {
            break;
        };
        map.entry(id(i)).or_insert((*a, *b)).1 = *b;
    }
}

/// The most away time that counts, in seconds: the tuning's
/// `offline_cap`, raised by the characteristics (`Target::OfflineCap`:
/// Endurance) as they are when the time away is counted, before any of it
/// is played.
#[must_use]
pub fn cap_seconds(sim: &Sim) -> u64 {
    let base = Steps::secs(sim.content.tuning.core.offline_cap).0;
    let steps = combat::fold(
        mods::everything(&sim.content, &sim.world),
        |t| matches!(t, Target::OfflineCap),
        i64::try_from(base).unwrap_or(i64::MAX),
    );
    u64::try_from(steps).unwrap_or(0) / Steps::secs(1).0
}

/// `Command::Away`: opens a run of `seconds` up to the cap, the time past
/// it noted for Rested. Simulates nothing.
pub(crate) fn away(sim: &mut Sim, seconds: u64, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    if sim.world.away.is_some() {
        return Err(Refusal::CatchingUp);
    }
    let credited = seconds.min(cap_seconds(sim));
    let beyond = seconds - credited;
    let world = &sim.world;
    // An errand is brief: what it goes back to in the end is what goes on.
    let last = world.waiting().last();
    let doing = last.unwrap_or(&world.activity);
    let activity_at_start = doing.action();
    let fighting_at_start = matches!(doing, Activity::Fighting(_));
    let foe_at_start = match doing {
        Activity::Fighting(fight) => fight.pick,
        _ => None,
    };
    let (total, beyond_cap) = (Steps::secs(credited), Steps::secs(beyond));
    sim.world.away = Some(AwayRun {
        total,
        left: total,
        beyond_cap,
        report: AwayReport {
            credited: total,
            beyond_cap,
            activity_at_start,
            fighting_at_start,
            foe_at_start,
            from: sim.world.now,
            at: sim.world.now,
            ..AwayReport::default()
        },
    });
    Ok(())
}

/// `Command::CatchUp`: simulates up to `steps` of the open run into its
/// report; when none is left, closes the run and says `AwayOver`.
pub(crate) fn catch_up(sim: &mut Sim, steps: u32, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let Some(mut run) = sim.world.away.take() else {
        return Err(Refusal::NotCatchingUp);
    };
    let n = u64::from(steps).min(run.left.0);
    if n > 0 {
        let (skills, chars) = (sim.world.skills.clone(), sim.world.chars.clone());
        time::advance_by(sim, n, &mut run.report);
        run.report.settle(&skills, &chars, sim);
        run.left = Steps(run.left.0 - n);
    }
    if run.left.0 == 0 {
        // What stopped had something to go on with.
        if body::busy(&sim.world) {
            run.report.stopped = None;
        }
        // The time past the cap comes last: the run doesn't use it up.
        run.report.rested_gained = buffs::earn(sim, run.beyond_cap);
        farm::skip(sim, run.beyond_cap, &mut run.report);
        sink.push(Event::AwayOver(Box::new(run.report)));
    } else {
        sim.world.away = Some(run);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use shuyi_core::TurnRules;

    use super::*;
    use crate::command::Command;
    use crate::content::{Content, ContentFile, fixtures};
    use crate::ids::{AreaId, PrefixId};
    use crate::state::Until;

    fn sim() -> Sim {
        Sim::new(fixtures::tiny(), 7)
    }

    #[test]
    fn caps_the_credit_and_records_the_rest() {
        let mut s = sim();
        let cap = s.content.tuning.core.offline_cap;
        s.apply(&Command::Away { seconds: cap + 90 }).unwrap();
        let run = s.world.away.as_ref().unwrap();
        assert_eq!(run.total, Steps::secs(cap));
        assert_eq!(run.left, run.total);
        assert_eq!(run.beyond_cap, Steps::secs(90));
        assert_eq!(run.report.credited, Steps::secs(cap));
        assert_eq!(run.report.beyond_cap, Steps::secs(90));
        assert_eq!(run.report.rested_gained, Steps(0));
        // Opening a run simulates nothing.
        assert_eq!(s.world.now, Steps(0));
    }

    #[test]
    fn two_reports_not_read_join_into_one() {
        let s = sim();
        let (log, _) = s.content.items.find("log_birch").unwrap();
        let (skill, _) = s.content.skills.find("woodcutting").unwrap();
        let key = StackKey::common(log);
        let of = |from: u32, to: u32, n: u64| AwayReport {
            credited: Steps(600),
            completions: n,
            skills: BTreeMap::from([(skill, (Pts(from), Pts(to)))]),
            got: BTreeMap::from([(key, (n, n * 10))]),
            veins: BTreeMap::from([(ActionId(0), (1, n))]),
            no_room: BTreeSet::from([ActionId(u16::from(n == 3))]),
            caskets: BTreeMap::from([(CasketId(0), 1)]),
            trail_steps: 2,
            built: BTreeSet::from([ProjectId(u16::from(n == 3))]),
            loads: BTreeMap::from([(ProjectId(0), 2)]),
            went_out: BTreeSet::from([ProjectId(u16::from(n == 3))]),
            ..AwayReport::default()
        };
        let mut first = of(5, 7, 2);
        let mut next = of(7, 9, 3);
        next.stopped = Some((StopReason::BankFull, Steps(60)));
        first.join(next);
        assert_eq!(first.credited, Steps(1_200));
        assert_eq!(first.completions, 5);
        assert_eq!(first.skills[&skill], (Pts(5), Pts(9)));
        assert_eq!(first.got[&key], (5, 50));
        assert_eq!(first.veins[&ActionId(0)], (2, 5));
        assert_eq!(first.no_room, BTreeSet::from([ActionId(0), ActionId(1)]));
        assert_eq!((first.caskets[&CasketId(0)], first.trail_steps), (2, 4));
        let both = BTreeSet::from([ProjectId(0), ProjectId(1)]);
        assert_eq!((&first.built, &first.went_out), (&both, &both));
        assert_eq!(first.loads[&ProjectId(0)], 4);
        assert_eq!(first.stopped, Some((StopReason::BankFull, Steps(660))));
    }

    fn back(at: u64) -> WentBack {
        let (why, to, at) = (StopReason::UntilMet, ActionId(1), Steps(at));
        WentBack { why, to, at }
    }

    #[test]
    fn a_report_with_everything_in_it_joins_whole() {
        let key = StackKey::common(ItemId(1));
        let thing = |id| Thing {
            what: crate::command::Holding::Instance(InstanceId(id)),
            item: ItemId(1),
            rarity: Rarity::Common,
            ql: Ql(id),
        };
        // No field may be left out here either.
        let full = AwayReport {
            credited: Steps(600),
            beyond_cap: Steps(60),
            rested_gained: Steps(30),
            activity_at_start: Some(ActionId(1)),
            fighting_at_start: true,
            foe_at_start: Some(CreatureId(1)),
            learned: Some(ActionId(2)),
            stopped: Some((StopReason::BankFull, Steps(5))),
            went_back: vec![back(4)],
            completions: 3,
            skills: BTreeMap::from([(SkillId(0), (Pts(1), Pts(2)))]),
            chars: BTreeMap::from([(CharId(0), (Pts(1), Pts(2)))]),
            got: BTreeMap::from([(key, (2, 20))]),
            used: BTreeMap::from([(key, 4)]),
            made: 1,
            upgraded: BTreeMap::from([(InstanceId(1), (Ql(1), Ql(2)))]),
            raised: BTreeMap::from([(ProjectId(1), (Ql(1), Ql(2)))]),
            restored: BTreeMap::from([(InstanceId(1), Ql(7))]),
            things: BTreeMap::from([(InstanceId(1), ItemId(5))]),
            cant_restore: BTreeMap::from([(ItemId(3), TagId(0))]),
            eaten: BTreeMap::from([(ItemId(4), 2)]),
            meal_over: Some(Steps(9)),
            ran_out: BTreeMap::from([(ItemId(5), Steps(8))]),
            kills: BTreeMap::from([(CreatureId(1), 6)]),
            butchered: BTreeMap::from([(
                ActionId(3),
                Butchered {
                    cut: 5,
                    missed: 1,
                    got: BTreeMap::from([(ItemId(7), 9)]),
                },
            )]),
            deaths: 1,
            animals: vec![AnimalId(3)],
            coats: BTreeMap::from([(SpeciesId(0), 5)]),
            rests: 2,
            held: BTreeMap::from([(ItemId(5), 7)]),
            thrown_away: BTreeMap::from([(ItemId(6), 5)]),
            sold: BTreeMap::from([(ItemId(6), (4, 3))]),
            wares_used: BTreeSet::from([ItemId(6)]),
            rarities: [1, 0, 0],
            pets: vec![(SkillId(0), Steps(100))],
            finds: vec![Find {
                tier: Rarity::Rare,
                item: ItemId(1),
                instance: None,
                passed: false,
                at: Steps(4),
            }],
            coins: 12,
            paid: BTreeMap::from([(ActionId(2), 12)]),
            veins: BTreeMap::from([(ActionId(1), (1, 9))]),
            no_room: BTreeSet::from([ActionId(1)]),
            caskets: BTreeMap::from([(CasketId(0), 1)]),
            trail_steps: 1,
            built: BTreeSet::from([ProjectId(1)]),
            loads: BTreeMap::from([(ProjectId(1), 2)]),
            went_out: BTreeSet::from([ProjectId(1)]),
            waits: BTreeSet::from([ProjectId(1)]),
            ran_dry: BTreeSet::from([ProjectId(2)]),
            settled: Some((CreatureId(1), CreatureId(0))),
            from: Steps(0),
            at: Steps(600),
            roads: BTreeMap::from([(RoadId(0), 2)]),
            took_over: BTreeMap::from([(Role::Weapon, (thing(1), thing(2)))]),
            hunt: hunt::Told {
                camps: hunt::camps::Told {
                    found: 1,
                    cleared: 2,
                    too_strong: Some((AreaId(0), PrefixId(0))),
                    gone: Some((AreaId(0), PrefixId(0))),
                },
                beasts: hunt::uniques::Told {
                    came: vec![CreatureId(2)],
                    left: vec![CreatureId(1)],
                    lost: vec![CreatureId(1)],
                },
            },
            season: Some(Season::Winter),
        };
        let mut joined = AwayReport::default();
        joined.join(full.clone());
        assert_eq!(joined, full);
        joined.join(full.clone());
        assert_eq!(joined.animals.len(), 2);
        assert_eq!(joined.pets.len(), 2);
        assert_eq!(joined.went_back, [back(4), back(664)]);
        assert_eq!(joined.roads[&RoadId(0)], 4);
        let cut = &joined.butchered[&ActionId(3)];
        assert_eq!((cut.cut, cut.missed, cut.got[&ItemId(7)]), (10, 2, 18));
        assert_eq!(joined.sold[&ItemId(6)], (8, 6));
        assert_eq!(joined.stopped, Some((StopReason::BankFull, Steps(665))));
    }

    #[test]
    fn work_that_went_on_since_is_no_longer_stopped() {
        let mut joined = AwayReport {
            stopped: Some((StopReason::BankFull, Steps(5))),
            ..AwayReport::default()
        };
        let went_on = AwayReport {
            completions: 1,
            ..AwayReport::default()
        };
        joined.join(went_on);
        assert_eq!(joined.stopped, None);
    }

    #[test]
    fn joined_reports_name_the_best_finds_of_both() {
        let of = |tiers: &[Rarity]| {
            let mut report = AwayReport {
                credited: Steps(600),
                ..AwayReport::default()
            };
            for &tier in tiers {
                report.push(Event::Rarity {
                    tier,
                    item: ItemId(1),
                    instance: None,
                    how: How::Luck,
                });
            }
            report
        };
        let mut first = of(&[Rarity::Rare; AwayReport::FINDS]);
        first.join(of(&[Rarity::Rare, Rarity::Fantastic]));
        assert_eq!(first.finds.len(), AwayReport::FINDS);
        assert_eq!(first.rarities, [41, 0, 1]);
        let last = first.finds.last().map(|f| (f.tier, f.at));
        assert_eq!(last, Some((Rarity::Fantastic, Steps(600))));
    }

    #[test]
    fn endurance_raises_the_cap() {
        let text = fixtures::TINY.replace(
            r#"(id: "reason", group: "wits", start: "10", base: "10")"#,
            r#"(id: "reason", group: "wits", start: "10", base: "10",
                per_point: [(target: OfflineCap, op: Add("15m"))])"#,
        );
        assert_ne!(text, fixtures::TINY);
        let file = ContentFile {
            path: "tiny.ron",
            text: &text,
        };
        let mut s = Sim::new(Arc::new(Content::build(&[file]).unwrap()), 7);
        let base = s.content.tuning.core.offline_cap;
        assert_eq!(cap_seconds(&s), base, "below its base it gives nothing");
        let reason = s.content.chars.find("reason").unwrap().0;
        // Whole points count: 14.9 is four above 10.
        s.world.chars[usize::from(reason.0)] = Pts(14_900_000);
        assert_eq!(cap_seconds(&s), base + 4 * 15 * 60);
        s.apply(&Command::Away { seconds: base * 2 }).unwrap();
        let run = s.world.away.as_ref().unwrap();
        assert_eq!(run.total, Steps::secs(base + 3_600));
        assert_eq!(run.beyond_cap, Steps::secs(base - 3_600));
    }

    #[test]
    fn under_the_cap_credits_it_all() {
        let mut s = sim();
        s.apply(&Command::Away { seconds: 61 }).unwrap();
        let run = s.world.away.as_ref().unwrap();
        assert_eq!(run.total, Steps(61 * 60));
        assert_eq!(run.beyond_cap, Steps(0));
        let huge = Command::Away { seconds: u64::MAX };
        let mut t = sim();
        t.apply(&huge).unwrap();
        let cap = t.content.tuning.core.offline_cap;
        assert_eq!(
            t.world.away.unwrap().beyond_cap,
            Steps::secs(u64::MAX - cap)
        );
    }

    #[test]
    fn catch_up_without_a_run_is_refused() {
        let mut s = sim();
        let before = s.hash();
        assert_eq!(
            s.apply(&Command::CatchUp { steps: 10 }),
            Err(Refusal::NotCatchingUp)
        );
        assert_eq!(
            s.check(&Command::CatchUp { steps: 0 }),
            Err(Refusal::NotCatchingUp)
        );
        assert_eq!(s.hash(), before);
    }

    #[test]
    fn an_open_run_refuses_everything_but_catch_up() {
        let mut s = sim();
        s.apply(&Command::Away { seconds: 600 }).unwrap();
        let before = s.hash();
        let commands = [
            Command::Advance { steps: 1 },
            Command::Away { seconds: 5 },
            Command::Stop,
            Command::Start {
                action: ActionId(0),
                target: None,
                until: Until::Forever,
            },
        ];
        for c in &commands {
            assert_eq!(s.check(c), Err(Refusal::CatchingUp), "{c:?}");
            assert_eq!(s.apply(c), Err(Refusal::CatchingUp), "{c:?}");
            assert_eq!(s.hash(), before, "{c:?}");
        }
        assert_eq!(
            s.legal_commands(),
            vec![Command::CatchUp {
                steps: Sim::LEGAL_ADVANCE
            }]
        );
    }

    #[test]
    fn slices_close_the_run_with_its_report() {
        let mut s = sim();
        s.apply(&Command::Away { seconds: 10 }).unwrap();
        assert_eq!(s.apply(&Command::CatchUp { steps: 0 }), Ok(Vec::new()));
        assert_eq!(s.apply(&Command::CatchUp { steps: 599 }), Ok(Vec::new()));
        assert_eq!(s.world.away.as_ref().unwrap().left, Steps(1));
        let events = s.apply(&Command::CatchUp { steps: 50 }).unwrap();
        assert_eq!(s.world.now, Steps(600));
        assert!(s.world.away.is_none());
        let [Event::AwayOver(report)] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(report.credited, Steps(600));
        assert_eq!(report.from, Steps(0));
        // Closed: live play again.
        assert!(s.apply(&Command::Advance { steps: 1 }).is_ok());
    }

    #[test]
    fn a_run_of_nothing_closes_at_the_first_catch_up() {
        let mut s = sim();
        s.apply(&Command::Away { seconds: 0 }).unwrap();
        let events = s.apply(&Command::CatchUp { steps: 0 }).unwrap();
        assert!(matches!(events.as_slice(), [Event::AwayOver(_)]));
        assert!(s.world.away.is_none());
    }

    #[test]
    fn the_report_says_what_stopped_the_work_and_when() {
        let mut s = sim();
        let (saw, _) = s.content.actions.find("saw_plank_birch").unwrap();
        let (log, _) = s.content.items.find("log_birch").unwrap();
        let (plank, _) = s.content.items.find("plank_birch").unwrap();
        s.world.bank.put(log, Rarity::Common, 2, Ql(300_000));
        // Skilled enough that the attempts succeed (chance 99%).
        let skill = s.content.actions.get(saw).skill;
        s.world.skills[usize::from(skill.0)] = Pts::points(90);
        s.apply(&Command::Start {
            action: saw,
            target: None,
            until: Until::Forever,
        })
        .unwrap();
        s.apply(&Command::Advance { steps: 30 }).unwrap();
        // The same minute played live, one step at a time: the plan
        // (ticket 0205) sets the attempt's length and luck the outcome, so
        // the report is checked against live play, not fixed numbers.
        let mut live = s.clone();
        let (mut stopped, mut completions, mut planks, mut logs) = (None, 0, (0, 0), 0);
        for step in 1..=Steps::secs(60).0 {
            for event in live.apply(&Command::Advance { steps: 1 }).unwrap() {
                match event {
                    Event::Stopped { why } => stopped = Some((why, Steps(step))),
                    Event::Completed { .. } => completions += 1,
                    Event::Got { key, count, ql } if key == StackKey::common(plank) => {
                        planks.0 += count;
                        planks.1 += count * u64::from(ql.0);
                    }
                    Event::Used { key, count } if key == StackKey::common(log) => logs += count,
                    _ => {}
                }
            }
        }
        s.apply(&Command::Away { seconds: 60 }).unwrap();
        let mut events = Vec::new();
        for _ in 0..4 {
            events.extend(s.apply(&Command::CatchUp { steps: 1_000 }).unwrap());
        }
        let [Event::AwayOver(report)] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(report.activity_at_start, Some(saw));
        assert_eq!(report.from, Steps(30));
        // The logs ran out within the minute, at the same step as live.
        assert!(matches!(stopped, Some((StopReason::OutOfInputs(l), _)) if l == log));
        assert_eq!(report.stopped, stopped);
        assert!(completions >= 2);
        assert!(planks.0 > 0);
        assert_eq!(report.completions, completions);
        assert_eq!(report.got[&StackKey::common(plank)], planks);
        assert_eq!(report.used[&StackKey::common(log)], logs);
        assert_eq!(logs, 2);
    }

    #[test]
    fn the_report_folds_counts() {
        let key = StackKey::common(ItemId(1));
        let mut r = AwayReport {
            from: Steps(100),
            ..AwayReport::default()
        };
        r.push(Event::Got {
            key,
            count: 2,
            ql: Ql(100_000),
        });
        r.push(Event::Got {
            key,
            count: 1,
            ql: Ql(400_000),
        });
        r.push(Event::Used { key, count: 3 });
        r.push(Event::Completed {
            action: ActionId(0),
            success: false,
        });
        r.push(Event::Rarity {
            tier: Rarity::Supreme,
            item: ItemId(1),
            instance: None,
            how: How::Luck,
        });
        r.push(Event::Coins { delta: -5 });
        r.push(Event::Ate {
            item: ItemId(2),
            ql: Ql(1),
        });
        r.now(Steps(160));
        r.push(Event::Stopped {
            why: StopReason::UntilMet,
        });
        assert_eq!(r.got[&key], (3, 600_000));
        assert_eq!(r.used[&key], 3);
        assert_eq!(r.completions, 1);
        assert_eq!(r.rarities, [0, 1, 0]);
        assert_eq!(r.finds.len(), 1);
        assert_eq!(r.coins, -5);
        assert_eq!(r.eaten[&ItemId(2)], 1);
        assert_eq!(r.stopped, Some((StopReason::UntilMet, Steps(60))));
    }

    #[test]
    fn settling_keeps_the_first_value_and_the_latest() {
        let s = sim();
        let mut r = AwayReport::default();
        let mut was = s.world.skills.clone();
        was[0] = Pts(5);
        r.settle(&was, &s.world.chars, &s);
        let now = s.world.skills[0];
        assert_eq!(r.skills[&SkillId(0)], (Pts(5), now));
        // A later slice keeps where it started.
        let mut was = s.world.skills.clone();
        was[0] = Pts(9);
        r.settle(&was, &s.world.chars, &s);
        assert_eq!(r.skills[&SkillId(0)], (Pts(5), now));
        assert_eq!(r.skills.len(), 1);
        assert!(r.chars.is_empty());
    }
}
