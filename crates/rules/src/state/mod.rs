//! The world: everything saved and hashed (`docs/architecture.md` §7.1).
//! Declared by ticket 0201 with every part; ticket 0204 fills it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub mod activity;
pub mod bank;

pub use activity::{Activity, ImproveStep, Until};
pub use bank::{Bank, Rarity, StackKey};

use crate::away::AwayRun;
use crate::ids::{ActionId, InstanceId, SlotId};
use crate::luck::Rngs;
use crate::units::{Coins, Pts, Steps};
use crate::{body, buffs, farm, kitchen, projects, queue, ranch, rarity, tracks};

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
    /// Work orders after the current one.
    pub queue: queue::Queue,
    /// Stamina, hunger, nutrition, wounds.
    pub body: body::Body,
    /// Timed buffs and Rested.
    pub buffs: buffs::Buffs,
    /// The spark clock.
    pub rarity: rarity::RarityClock,
    /// Stations and assemblies.
    pub projects: projects::Projects,
    /// Plots.
    pub farm: farm::Farm,
    /// Pens and animals.
    pub ranch: ranch::Ranch,
    /// Deity, priesthood, meditation.
    pub tracks: tracks::Tracks,
    /// Discovered recipes and knacks.
    pub kitchen: kitchen::Kitchen,
    /// The player's toggles the rules read.
    pub settings: PlaySettings,
    /// Counters.
    pub stats: Stats,
    /// Bought upgrades, by content id.
    pub upgrades: BTreeSet<String>,
    /// The next item instance's number.
    pub next_instance: u32,
    /// An open away run, while away time is being caught up.
    pub away: Option<AwayRun>,
}

impl World {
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
            queue: queue::Queue::default(),
            body: body::Body::default(),
            buffs: buffs::Buffs::default(),
            rarity: rarity::RarityClock::default(),
            projects: projects::Projects::default(),
            farm: farm::Farm::default(),
            ranch: ranch::Ranch::default(),
            tracks: tracks::Tracks::default(),
            kitchen: kitchen::Kitchen::default(),
            settings: PlaySettings::default(),
            stats: Stats::default(),
            upgrades: BTreeSet::new(),
            next_instance: 0,
            away: None,
        }
    }
}

/// The player's toggles the rules read: larder rules, pins, Rested saving.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySettings {}

/// Counters: completions, kills, items made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {}
