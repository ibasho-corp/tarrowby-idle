//! The world: everything saved and hashed (`docs/architecture.md` §7.1).
//! Declared by ticket 0201 with every part; ticket 0204 fills it.
//!
//! No `usize` is saved or hashed here, and every `Vec` indexed by a dense
//! id is sized from the content when the world is made ([`World::start`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub mod activity;
#[cfg(test)]
mod alike;
pub mod bank;
pub mod bundles;
pub mod singles;

pub use activity::{Activity, ImproveStep, Until, Work};
pub use bank::{Bank, Instance, Lot, Pass, Pick, Rarity, Stack, StackKey, Way};
pub use bundles::Pile;
pub use singles::Singles;

use crate::allow::Choices;
use crate::away::AwayRun;
use crate::content::Content;
use crate::gear::ToolPicks;
use crate::ids::{ActionId, CharId, InstanceId, ItemId, SkillId, SlotId, TagId};
use crate::luck::Rngs;
use crate::units::{Coins, Pts, Ql, Steps};
use crate::{
    body, buffs, farm, ghosts, grove, hunt, kitchen, lessons, medicine, pets, projects, queue,
    ranch, rarity, records, roads, shelf, shop, tales, tracks, trail, veins,
};

/// Whether `part` is as a new world has it: such a part is left out of the
/// hash and the save, so a world from before its system is as it was.
pub(crate) fn is_default<T: Default + PartialEq>(part: &T) -> bool {
    *part == T::default()
}

/// The saved, hashed state of one game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    /// The seed the world was made with.
    pub seed: u64,
    /// The luck streams.
    pub rng: Rngs,
    /// Simulated time since the world began.
    pub now: Steps,
    /// Every skill's points, by `SkillId`.
    pub skills: Vec<Pts>,
    /// Every characteristic's points, by `CharId`.
    pub chars: Vec<Pts>,
    /// Completions of each action; its familiarity level is derived.
    pub familiarity: BTreeMap<ActionId, u32>,
    /// Stacks and instances.
    pub bank: Bank,
    /// What is worn or held, by slot.
    pub equipped: BTreeMap<SlotId, InstanceId>,
    /// Money.
    pub coins: Coins,
    /// What the character is doing.
    pub activity: Activity,
    /// What an errand (bringing a thing back to its best, a dish cooked to
    /// learn it, a round of something due) took the place of, and goes back
    /// to when it is over (`work::again`): idle but while one runs. Left out
    /// then, so such a world hashes as before.
    #[serde(default, skip_serializing_if = "Activity::is_idle")]
    pub back: Activity,
    /// What `back` goes back to when it is an errand itself, the next first:
    /// a dish cooked while a vein is mined goes back to the vein, and that to
    /// the search that found it. Left out while empty, as `back` is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<Activity>,
    /// The gathering that was last under way when the player began something
    /// else, or when it stopped by itself: whatever ends by itself goes back to it (`work::ended`). Left out
    /// until there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gathering: Option<ActionId>,
    /// When the next foe may come, or the next corpse be cut in a rest: a
    /// fight begun before then waits for it, so leaving one and coming back
    /// never brings either sooner. Left out until
    /// there was a fight, so a world without one hashes as before.
    #[serde(default, skip_serializing_if = "no_steps")]
    pub next_foe: Steps,
    /// Work orders after the current one.
    pub queue: queue::Queue,
    /// Wounds.
    pub body: body::Body,
    /// Timed buffs and Rested.
    pub buffs: buffs::Buffs,
    /// Until the next lucky moment.
    pub rarity: rarity::RarityClock,
    /// What was ever found rare or better.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub finds: rarity::Finds,
    /// Stations and assemblies.
    pub projects: projects::Projects,
    /// Plots.
    pub farm: farm::Farm,
    /// Pens and animals.
    pub ranch: ranch::Ranch,
    /// Deity, priesthood, meditation.
    pub tracks: tracks::Tracks,
    /// Recipes written down.
    pub kitchen: kitchen::Kitchen,
    /// The player's toggles the rules read.
    pub settings: PlaySettings,
    /// Counters.
    pub stats: Stats,
    /// Bought upgrades, by content id.
    pub upgrades: BTreeSet<String>,
    /// Purchases of each shop offer (ticket 0406). Left out while empty,
    /// so a world that never bought hashes as before shops counted.
    #[serde(default, skip_serializing_if = "shop::Shops::is_empty")]
    pub shops: shop::Shops,
    /// The lessons learned in each skill.
    #[serde(default, skip_serializing_if = "is_default")]
    pub lessons: lessons::Lessons,
    /// What the character has done, counted.
    #[serde(default, skip_serializing_if = "is_default")]
    pub records: records::Records,
    /// Pets, and the hours worked in each skill.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pets: pets::Pets,
    /// Tales and cheer.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tales: tales::Tales,
    /// The medicine bag.
    #[serde(default, skip_serializing_if = "is_default")]
    pub medicine: medicine::Medicine,
    /// Great beasts and the fighting style.
    #[serde(default, skip_serializing_if = "is_default")]
    pub hunt: hunt::Hunt,
    /// The grove.
    #[serde(default, skip_serializing_if = "is_default")]
    pub grove: grove::Grove,
    /// Veins found.
    #[serde(default, skip_serializing_if = "is_default")]
    pub veins: veins::Veins,
    /// The signs found on each trail.
    #[serde(default, skip_serializing_if = "is_default")]
    pub trails: trail::Trails,
    /// Ghost hunting.
    #[serde(default, skip_serializing_if = "is_default")]
    pub ghosts: ghosts::Ghosts,
    /// Roads laid.
    #[serde(default, skip_serializing_if = "is_default")]
    pub roads: roads::Roads,
    /// The shelf.
    #[serde(default, skip_serializing_if = "is_default")]
    pub shelf: shelf::Shelf,
    /// The recipes whose goods are sold as they are made.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub autosell: crate::autosell::Rules,
    /// The next item instance's number.
    pub next_instance: u32,
    /// An open away run, while away time is being caught up.
    pub away: Option<AwayRun>,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
const fn no_steps(n: &Steps) -> bool {
    n.0 == 0
}

impl World {
    /// What an errand goes back to when it is over, the next first.
    pub fn waiting(&self) -> impl DoubleEndedIterator<Item = &Activity> {
        let back = Some(&self.back).filter(|back| !back.is_idle());
        back.into_iter().chain(&self.behind)
    }

    /// Takes all that waits.
    pub(crate) fn take_waiting(&mut self) -> Vec<Activity> {
        let back = std::mem::take(&mut self.back);
        let behind = std::mem::take(&mut self.behind);
        let back = Some(back).filter(|back| !back.is_idle());
        back.into_iter().chain(behind).collect()
    }

    /// Has `all` wait, the next first, in place of what did.
    pub(crate) fn wait(&mut self, all: Vec<Activity>) {
        let mut all = all.into_iter();
        self.back = all.next().unwrap_or_default();
        self.behind = all.collect();
    }

    /// An empty world made with `seed`; `Sim::new` sizes it from the content.
    #[must_use]
    pub fn new(seed: u64) -> World {
        World {
            seed,
            rng: Rngs::new(seed),
            now: Steps::default(),
            skills: Vec::new(),
            chars: Vec::new(),
            familiarity: BTreeMap::new(),
            bank: Bank::default(),
            equipped: BTreeMap::new(),
            coins: Coins::default(),
            activity: Activity::default(),
            back: Activity::default(),
            behind: Vec::new(),
            gathering: None,
            next_foe: Steps::default(),
            queue: queue::Queue::default(),
            body: body::Body::default(),
            buffs: buffs::Buffs::default(),
            rarity: rarity::RarityClock::default(),
            finds: rarity::Finds::new(),
            projects: projects::Projects::default(),
            farm: farm::Farm::default(),
            ranch: ranch::Ranch::default(),
            tracks: tracks::Tracks::default(),
            kitchen: kitchen::Kitchen::default(),
            settings: PlaySettings::default(),
            stats: Stats::default(),
            upgrades: BTreeSet::new(),
            shops: shop::Shops::default(),
            lessons: lessons::Lessons::default(),
            records: records::Records::default(),
            pets: pets::Pets::default(),
            tales: tales::Tales::default(),
            medicine: medicine::Medicine::default(),
            hunt: hunt::Hunt::default(),
            grove: grove::Grove::default(),
            veins: veins::Veins::default(),
            trails: trail::Trails::default(),
            ghosts: ghosts::Ghosts::default(),
            roads: roads::Roads::default(),
            shelf: shelf::Shelf::default(),
            autosell: crate::autosell::Rules::new(),
            next_instance: 0,
            away: None,
        }
    }

    /// A new world on `content`, made with `seed`: every skill and
    /// characteristic at its own start (or the start part's), and the
    /// start part's bank, tools, worn gear and coins. The start part's stations need
    /// no state (`Sim::has_station`).
    #[must_use]
    pub fn start(content: &Content, seed: u64) -> World {
        let start = &content.tuning.start;
        let mut world = World::new(seed);
        world.skills = content.skills.iter().map(|(_, s)| s.start).collect();
        world.chars = content.chars.iter().map(|(_, c)| c.start).collect();
        for &(skill, to) in &start.skills {
            if let Some(p) = world.skills.get_mut(usize::from(skill.0)) {
                *p = to.min(Pts::MAX);
            }
        }
        for &(ch, to) in &start.chars {
            if let Some(p) = world.chars.get_mut(usize::from(ch.0)) {
                *p = to.min(Pts::MAX);
            }
        }
        world.bank.slots = start.bank_slots;
        world.bank.best_known = crate::home::best_known(content);
        for &(item, count, ql) in &start.bank {
            world.grant(content, item, count, ql);
        }
        for &(item, ql) in &start.tools {
            world.grant(content, item, 1, ql);
        }
        for &(item, ql) in &start.worn {
            let id = InstanceId(world.next_instance);
            world.grant(content, item, 1, ql);
            if let Some(equip) = &content.items.get(item).equip {
                world.equipped.insert(equip.slot, id);
            }
        }
        world.coins = start.coins;
        world
    }

    /// Puts `count` of `item` at quality `ql` (clamped to the made range)
    /// in the bank, room or not: a stack if it stacks, else one instance
    /// each. A sure material comes as Rare. Says the stack's key, or `None` for instances.
    pub fn grant(
        &mut self,
        content: &Content,
        item: ItemId,
        count: u32,
        ql: Ql,
    ) -> Option<StackKey> {
        let ql = ql.clamp(Ql::MIN_MADE, Ql::MAX);
        if content.items.get(item).stack {
            let rarity = crate::rarity::sure::lies_as(content, item, Rarity::Common);
            return Some(self.bank.put(item, rarity, u64::from(count), ql));
        }
        for _ in 0..count {
            let id = self.new_instance();
            self.bank.instances.insert(id, Instance::new(item, ql));
        }
        None
    }

    /// The next instance's id, deterministic.
    pub fn new_instance(&mut self) -> InstanceId {
        let id = InstanceId(self.next_instance);
        self.next_instance = self
            .next_instance
            .saturating_add(1)
            .min(singles::FIRST_COPY - 1);
        id
    }

    /// The thing `id` as one of its own, to have something happen to it: a plain
    /// copy is taken out of the count under a new number, which it says.
    pub fn own(&mut self, id: InstanceId) -> InstanceId {
        if id.0 < singles::FIRST_COPY || !self.bank.instances.contains_key(&id) {
            return id;
        }
        let new = self.new_instance();
        self.bank.instances.take_out(id, new);
        new
    }

    /// Counts the single things that have nothing to remember, but for those in
    /// use: at the end of each command and each pass of the time loop, and by what puts
    /// things in a world with no command.
    pub fn gather(&mut self) {
        let mut singles = std::mem::take(&mut self.bank.instances);
        singles.gather(|id| self.stays_own(id));
        self.bank.instances = singles;
    }

    /// Whether the single thing `id` stays one of its own, whatever it is like: it
    /// is worn, worked on or picked for a work.
    fn stays_own(&self, id: InstanceId) -> bool {
        let what = crate::command::Holding::Instance(id);
        let picked = |activity: &Activity| match activity {
            Activity::Working(work) => work.rare.iter().any(|&(picked, _)| picked == what),
            _ => false,
        };
        let mut all = std::iter::once(&self.activity).chain(self.waiting());
        crate::bank_cmd::in_use(self, id) || all.any(picked)
    }

    /// The number the single thing `id` has once the plain copies are counted, at the
    /// end of the command or of the pass of the time loop.
    pub(crate) fn counted_as(&self, id: InstanceId) -> InstanceId {
        let counted = self.bank.instances.counts_as(id);
        counted.filter(|_| !self.stays_own(id)).unwrap_or(id)
    }

    /// A skill's points (0 for an id this world doesn't have).
    #[must_use]
    pub fn skill(&self, skill: SkillId) -> Pts {
        self.skills
            .get(usize::from(skill.0))
            .copied()
            .unwrap_or(Pts::ZERO)
    }

    /// A characteristic's points (0 for an id this world doesn't have).
    #[must_use]
    pub fn char(&self, ch: CharId) -> Pts {
        self.chars
            .get(usize::from(ch.0))
            .copied()
            .unwrap_or(Pts::ZERO)
    }
}

/// The player's settings the rules read: pinned stacks, and whether gear is
/// left worn. (Food to eat is in `Body`, keeping Rested in `Buffs`.)
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySettings {
    /// For an action's tag input, the stack the player picked: taken
    /// while it qualifies, else the highest quality.
    pub pins: BTreeMap<ActionId, BTreeMap<TagId, StackKey>>,
    /// Whether what the character uses is left worn: it is brought back to its
    /// best as it works unless the player says no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_upkeep: bool,
    /// Which units an action takes first, where the player said: the best
    /// where not.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<ActionId, Pick>,
    /// Whether corpses are left for the Butchery page: the character cuts
    /// them between fights unless the player says no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_butcher: bool,
    /// Whether fights open without the bow.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_bow: bool,
    /// What work that takes any of a kind may use.
    #[serde(default, skip_serializing_if = "Choices::is_empty")]
    pub allow: Choices,
    /// Which tools are used, where the player picked.
    #[serde(default, skip_serializing_if = "ToolPicks::is_empty")]
    pub tools: ToolPicks,
}

impl PlaySettings {
    /// Which units of the bank's `action` takes first.
    #[must_use]
    pub fn pick(&self, action: ActionId) -> Pick {
        self.picks.get(&action).copied().unwrap_or_default()
    }

    /// The stack pinned for `action`'s input of `tag`.
    #[must_use]
    pub fn pin(&self, action: ActionId, tag: TagId) -> Option<StackKey> {
        self.pins.get(&action)?.get(&tag).copied()
    }
}

/// Counters: completions, kills, items made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    /// Attempts completed, success or not.
    pub completions: u64,
    /// Stacked units that came into the bank from work.
    pub got: u64,
    /// Instances made by work (and dropped by kills).
    pub made: u64,
    /// Foes killed.
    pub kills: u64,
    /// Deaths.
    pub deaths: u64,
}
