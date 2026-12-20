//! `WorldDto` and the per-part DTOs, every dense id as its string id (`docs/architecture.md` §12).
//!
//! Dense ids are valid for one built `Content` only, so a save never holds
//! one: each part of the world turns itself into a DTO of raw integers and
//! string ids ([`SavePart::to_dto`]) and back ([`SavePart::from_dto`])
//! through a [`Loader`], which maps old ids through `content.renames` and
//! keeps every row this content doesn't know as an orphan, written back on
//! the next save so a content rollback restores it.
//!
//! **No enum variants.** Every DTO is made of structs, maps, sequences,
//! options, strings and numbers, so a save reads into a `ron::Value` and
//! back without loss: that is what the migration chain moves
//! (`migrate.rs`). A kind of thing is a string (`"working"`, `"rare"`).
//!
//! **Later systems.** The queue, body, buffs, rarity clock, projects,
//! farm, ranch, tracks and kitchen are stubs with nothing to save yet.
//! Each system's ticket implements [`SavePart`] for its state in its own
//! file and adds its field here with `#[serde(default)]` (nothing yet),
//! which keeps older saves of this version readable (§12).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::away::AwayRun;
use crate::combat::Fight;
use crate::content::{Content, RenameKind, Renames};
use crate::ids::{ActionId, CharId, InstanceId, ItemId, Names, SkillId, SlotId, TagId};
use crate::luck::Rngs;
use crate::state::{
    Activity, Bank, ImproveStep, Instance, PlaySettings, Rarity, Stack, StackKey, Stats, Until,
    Work, World,
};
use crate::units::{Coins, Power, Pts, Ql, Steps};

use super::LoadNotes;

/// A part of the world that saves itself as a DTO of string ids.
pub trait SavePart: Sized {
    /// Its saved shape: raw integers, string ids, no enum variants.
    type Dto;
    /// Its saved shape on `content`.
    fn to_dto(&self, content: &Content) -> Self::Dto;
    /// The part back from `dto` on the loader's content: renamed ids
    /// mapped, unknown rows kept as orphans, what can't resume stopped.
    fn from_dto(dto: Self::Dto, load: &mut Loader<'_>) -> Self;
}

/// What a load carries from part to part: the content, the notes, the
/// orphans found, and the instances loaded (which `equipped` and a work
/// target must name).
#[derive(Debug)]
pub struct Loader<'a> {
    /// The content the save loads into.
    pub content: &'a Content,
    /// What the load changed.
    pub notes: LoadNotes,
    /// Rows this content doesn't know, by key (`"stack:log_ash:common:0"`),
    /// each the RON of its DTO.
    pub orphans: BTreeMap<String, String>,
    /// The instances the bank loaded.
    pub instances: BTreeSet<InstanceId>,
}

impl<'a> Loader<'a> {
    /// A loader onto `content`, with nothing found yet.
    #[must_use]
    pub fn new(content: &'a Content) -> Loader<'a> {
        Loader {
            content,
            notes: LoadNotes::default(),
            orphans: BTreeMap::new(),
            instances: BTreeSet::new(),
        }
    }

    /// Keeps `row`, which this content doesn't know, under `key`.
    pub fn orphan<T: Serialize>(&mut self, key: String, row: &T) {
        // A DTO is plain data: RON writes every value of it.
        let text = ron::to_string(row).unwrap_or_default();
        self.orphans.insert(key, text);
    }

    /// The skill `id` is now, renamed or not.
    pub fn skill(&mut self, id: &str) -> Option<SkillId> {
        let c = self.content;
        find(
            &c.skills.names,
            &c.renames,
            Some(RenameKind::Skill),
            id,
            &mut self.notes,
        )
    }

    /// The characteristic `id` is now.
    pub fn char(&mut self, id: &str) -> Option<CharId> {
        let c = self.content;
        find(
            &c.chars.names,
            &c.renames,
            Some(RenameKind::Char),
            id,
            &mut self.notes,
        )
    }

    /// The item `id` is now.
    pub fn item(&mut self, id: &str) -> Option<ItemId> {
        let c = self.content;
        find(
            &c.items.names,
            &c.renames,
            Some(RenameKind::Item),
            id,
            &mut self.notes,
        )
    }

    /// The action `id` is now.
    pub fn action(&mut self, id: &str) -> Option<ActionId> {
        let c = self.content;
        find(
            &c.actions.names,
            &c.renames,
            Some(RenameKind::Action),
            id,
            &mut self.notes,
        )
    }

    /// The equipment slot `id` (slots are never renamed).
    pub fn slot(&mut self, id: &str) -> Option<SlotId> {
        self.content.slots.get(id)
    }

    /// The item tag `id` (tags are never renamed).
    pub fn tag(&mut self, id: &str) -> Option<TagId> {
        self.content.tags.get(id)
    }
}

/// `id` in `names`, or the id it was renamed to (noted).
fn find<I: Copy + From<u16> + Into<u16>>(
    names: &Names<I>,
    renames: &Renames,
    kind: Option<RenameKind>,
    id: &str,
    notes: &mut LoadNotes,
) -> Option<I> {
    if let Some(found) = names.get(id) {
        return Some(found);
    }
    let to = renames.get(kind?, id)?;
    let found = names.get(to)?;
    let pair = (id.to_owned(), to.to_owned());
    if !notes.renamed.contains(&pair) {
        notes.renamed.push(pair);
    }
    Some(found)
}

/// A rarity's saved name.
fn rarity_name(r: Rarity) -> &'static str {
    match r {
        Rarity::Common => "common",
        Rarity::Rare => "rare",
        Rarity::Supreme => "supreme",
        Rarity::Fantastic => "fantastic",
    }
}

/// The rarity of a saved name.
fn rarity_of(name: &str) -> Option<Rarity> {
    match name {
        "common" => Some(Rarity::Common),
        "rare" => Some(Rarity::Rare),
        "supreme" => Some(Rarity::Supreme),
        "fantastic" => Some(Rarity::Fantastic),
        _ => None,
    }
}

/// The world, saved: every dense id replaced by its string id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldDto {
    /// The seed the world was made with.
    pub seed: u64,
    /// The luck streams, as they are.
    pub rng: Rngs,
    /// Simulated time, in steps.
    pub now: u64,
    /// Skill points in millionths, by skill id.
    pub skills: BTreeMap<String, u32>,
    /// Characteristic points in millionths, by characteristic id.
    pub chars: BTreeMap<String, u32>,
    /// Completions, by action id.
    pub familiarity: BTreeMap<String, u32>,
    /// Stacks and instances.
    pub bank: BankDto,
    /// Instance numbers, by slot id.
    pub equipped: BTreeMap<String, u32>,
    /// Money, in the smallest coin.
    pub coins: u64,
    /// What the character is doing.
    pub activity: ActivityDto,
    /// The player's toggles.
    pub settings: SettingsDto,
    /// Counters.
    pub stats: StatsDto,
    /// Bought upgrades, by content id.
    pub upgrades: BTreeSet<String>,
    /// The next instance's number.
    pub next_instance: u32,
    /// Whether an away run is open. The away system (ticket 0206) gives
    /// the run its fields and replaces this with the run's DTO.
    pub away: bool,
}

/// The bank, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankDto {
    /// The stacks.
    pub stacks: Vec<StackDto>,
    /// The instances.
    pub instances: Vec<InstanceDto>,
    /// Each item's split quality, in ten-thousandths, by item id.
    pub splits: BTreeMap<String, u32>,
    /// Slots.
    pub slots: u16,
}

/// A stack, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackDto {
    /// The item id.
    pub item: String,
    /// Its rarity: `common`, `rare`, `supreme` or `fantastic`.
    pub rarity: String,
    /// Its tier.
    pub tier: u8,
    /// How many units.
    pub count: u64,
    /// Their quality summed, in ten-thousandths.
    pub ql_sum: u64,
    /// Locked.
    pub locked: bool,
}

impl StackDto {
    /// Its orphan key.
    fn key(&self) -> String {
        format!("stack:{}:{}:{}", self.item, self.rarity, self.tier)
    }
}

/// An instance, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceDto {
    /// Its number.
    pub id: u32,
    /// The item id.
    pub item: String,
    /// Quality, in ten-thousandths.
    pub ql: u32,
    /// Damage, in ten-thousandths.
    pub damage: u32,
    /// Its rarity.
    pub rarity: String,
    /// Enchant power in ten-thousandths, by enchant id.
    pub enchants: BTreeMap<String, u32>,
    /// Locked.
    pub locked: bool,
}

/// A timer, saved: its length and what is left, in steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerDto {
    /// Its length.
    pub length: u32,
    /// What is left of it.
    pub left: u32,
}

impl TimerDto {
    /// `timer`, saved.
    fn of(timer: Countdown) -> TimerDto {
        TimerDto {
            length: timer.length(),
            left: timer.remaining(),
        }
    }

    /// The timer back (what is left at most its length).
    fn countdown(self) -> Countdown {
        let mut timer = Countdown::new(self.length);
        timer.advance(self.length - self.left.min(self.length));
        timer
    }
}

/// What the character is doing, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityDto {
    /// `idle`, `working`, `fighting`, `resting` or `dead`.
    pub kind: String,
    /// Working: the work.
    pub work: Option<WorkDto>,
    /// Resting, dead: the timer.
    pub timer: Option<TimerDto>,
    /// Resting: what resumes after.
    pub then: Option<Box<ActivityDto>>,
}

/// An action being repeated, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkDto {
    /// The action id.
    pub action: String,
    /// The instance worked on.
    pub target: Option<u32>,
    /// This attempt's timer.
    pub timer: TimerDto,
    /// Stops after this many completions.
    pub count: Option<u32>,
    /// Stops once the target reaches this quality (ten-thousandths).
    pub ql_at_least: Option<u32>,
    /// Completions since it started.
    pub done: u32,
    /// Improving: what the item asks for next.
    pub step: Option<StepDto>,
}

/// What an item being improved asks for next, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepDto {
    /// `tool` or `material`.
    pub kind: String,
    /// The tool kind's or the tag's id.
    pub id: String,
}

/// The player's toggles, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsDto {
    /// The pinned stacks.
    pub pins: Vec<PinDto>,
}

/// One pinned stack, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinDto {
    /// The action id.
    pub action: String,
    /// The input's tag id.
    pub tag: String,
    /// The pinned stack's item id.
    pub item: String,
    /// Its rarity.
    pub rarity: String,
    /// Its tier.
    pub tier: u8,
}

/// The counters, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatsDto {
    /// Attempts completed.
    pub completions: u64,
    /// Stacked units got.
    pub got: u64,
    /// Instances made.
    pub made: u64,
}

impl WorldDto {
    /// Puts `orphans`, rows an earlier load couldn't place, back among the
    /// rows they came from, so the load places them if this content knows
    /// them now (each is orphaned again if not). A row of the save wins
    /// over an orphan of the same key. Says the orphans whose key or text
    /// this build doesn't read, which are kept as they are.
    pub fn adopt(&mut self, orphans: BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut kept = BTreeMap::new();
        let mut enchants = Vec::new();
        for (key, text) in orphans {
            let placed = match key.split_once(':') {
                Some(("enchant", _)) => {
                    // After the instances, which an enchant joins.
                    enchants.push((key, text));
                    continue;
                }
                Some((kind, id)) => self.adopt_one(kind, id, &text),
                None => false,
            };
            if !placed {
                kept.insert(key, text);
            }
        }
        for (key, text) in enchants {
            if !self.adopt_enchant(&key, &text) {
                kept.insert(key, text);
            }
        }
        kept
    }

    /// Places one orphan of `kind` and `id`; `false` when it can't.
    fn adopt_one(&mut self, kind: &str, id: &str, text: &str) -> bool {
        let number = || ron::from_str::<u32>(text).ok();
        let into = |map: &mut BTreeMap<String, u32>| {
            number().is_some_and(|n| {
                map.entry(id.to_owned()).or_insert(n);
                true
            })
        };
        match kind {
            "skill" => into(&mut self.skills),
            "char" => into(&mut self.chars),
            "familiarity" => into(&mut self.familiarity),
            "split" => into(&mut self.bank.splits),
            "equipped" => into(&mut self.equipped),
            "stack" => ron::from_str::<StackDto>(text).is_ok_and(|s| {
                self.bank.stacks.push(s);
                true
            }),
            "instance" => ron::from_str::<InstanceDto>(text).is_ok_and(|i| {
                if self.bank.instances.iter().any(|have| have.id == i.id) {
                    return false;
                }
                self.bank.instances.push(i);
                true
            }),
            "pin" => ron::from_str::<PinDto>(text).is_ok_and(|p| {
                self.settings.pins.push(p);
                true
            }),
            _ => false,
        }
    }

    /// Places an orphaned enchant (`enchant:<instance>:<enchant>`) on its
    /// instance, if the save has it.
    fn adopt_enchant(&mut self, key: &str, text: &str) -> bool {
        let Some((instance, enchant)) = key
            .strip_prefix("enchant:")
            .and_then(|rest| rest.split_once(':'))
        else {
            return false;
        };
        let (Ok(instance), Ok(power)) = (instance.parse::<u32>(), ron::from_str::<u32>(text))
        else {
            return false;
        };
        let Some(i) = self.bank.instances.iter_mut().find(|i| i.id == instance) else {
            return false;
        };
        i.enchants.entry(enchant.to_owned()).or_insert(power);
        true
    }
}

impl SavePart for World {
    type Dto = WorldDto;

    fn to_dto(&self, content: &Content) -> WorldDto {
        let points = |names: &dyn Fn(u16) -> String, values: &[Pts]| {
            (0u16..)
                .zip(values)
                .map(|(i, p)| (names(i), p.0))
                .filter(|(name, _)| !name.is_empty())
                .collect()
        };
        WorldDto {
            seed: self.seed,
            rng: self.rng.clone(),
            now: self.now.0,
            skills: points(
                &|i| content.skills.names.name(SkillId(i)).to_owned(),
                &self.skills,
            ),
            chars: points(
                &|i| content.chars.names.name(CharId(i)).to_owned(),
                &self.chars,
            ),
            familiarity: self
                .familiarity
                .iter()
                .map(|(a, n)| (content.actions.names.name(*a).to_owned(), *n))
                .collect(),
            bank: self.bank.to_dto(content),
            equipped: self
                .equipped
                .iter()
                .map(|(s, i)| (content.slots.name(*s).to_owned(), i.0))
                .collect(),
            coins: self.coins.0,
            activity: self.activity.to_dto(content),
            settings: self.settings.to_dto(content),
            stats: self.stats.to_dto(content),
            upgrades: self.upgrades.clone(),
            next_instance: self.next_instance,
            away: self.away.is_some(),
        }
    }

    fn from_dto(dto: WorldDto, load: &mut Loader<'_>) -> World {
        let content = load.content;
        // Skills and characteristics the save lacks start at their start.
        let mut world = World::start(content, dto.seed);
        world.rng = dto.rng;
        world.now = Steps(dto.now);
        for (name, raw) in dto.skills {
            match load.skill(&name) {
                Some(id) => set_points(&mut world.skills, id.0, raw),
                None => load.orphan(format!("skill:{name}"), &raw),
            }
        }
        for (name, raw) in dto.chars {
            match load.char(&name) {
                Some(id) => set_points(&mut world.chars, id.0, raw),
                None => load.orphan(format!("char:{name}"), &raw),
            }
        }
        world.familiarity.clear();
        for (name, n) in dto.familiarity {
            match load.action(&name) {
                Some(id) => {
                    let have = world.familiarity.entry(id).or_insert(0);
                    *have = have.saturating_add(n);
                }
                None => load.orphan(format!("familiarity:{name}"), &n),
            }
        }
        world.bank = Bank::from_dto(dto.bank, load);
        world.equipped.clear();
        for (name, instance) in dto.equipped {
            match load.slot(&name) {
                Some(slot) if load.instances.contains(&InstanceId(instance)) => {
                    world.equipped.insert(slot, InstanceId(instance));
                }
                _ => load.orphan(format!("equipped:{name}"), &instance),
            }
        }
        world.coins = Coins(dto.coins);
        world.activity = Activity::from_dto(dto.activity, load);
        world.settings = PlaySettings::from_dto(dto.settings, load);
        world.stats = Stats::from_dto(dto.stats, load);
        world.upgrades = dto.upgrades;
        // Never hand out a number an instance has.
        let past_last = load.instances.last().map_or(0, |i| i.0.saturating_add(1));
        world.next_instance = dto.next_instance.max(past_last);
        world.away = dto.away.then(AwayRun::default);
        world
    }
}

/// Sets point `id` of `values` to `raw`, at most `Pts::MAX`.
fn set_points(values: &mut [Pts], id: u16, raw: u32) {
    if let Some(p) = values.get_mut(usize::from(id)) {
        *p = Pts(raw).min(Pts::MAX);
    }
}

impl SavePart for Bank {
    type Dto = BankDto;

    fn to_dto(&self, content: &Content) -> BankDto {
        let item = |id: ItemId| content.items.names.name(id).to_owned();
        BankDto {
            stacks: self
                .stacks
                .iter()
                .map(|(key, s)| StackDto {
                    item: item(key.item),
                    rarity: rarity_name(key.rarity).to_owned(),
                    tier: key.tier,
                    count: s.count,
                    ql_sum: s.ql_sum,
                    locked: s.locked,
                })
                .collect(),
            instances: self
                .instances
                .iter()
                .map(|(id, i)| InstanceDto {
                    id: id.0,
                    item: item(i.item),
                    ql: i.ql.0,
                    damage: i.damage.0,
                    rarity: rarity_name(i.rarity).to_owned(),
                    enchants: i
                        .enchants
                        .iter()
                        .map(|(e, p)| (content.enchants.names.name(*e).to_owned(), p.0))
                        .collect(),
                    locked: i.locked,
                })
                .collect(),
            splits: self.splits.iter().map(|(i, q)| (item(*i), q.0)).collect(),
            slots: self.slots,
        }
    }

    fn from_dto(dto: BankDto, load: &mut Loader<'_>) -> Bank {
        let mut bank = Bank {
            slots: dto.slots,
            ..Bank::default()
        };
        for (name, below) in dto.splits {
            match load.item(&name) {
                Some(item) => {
                    bank.splits.insert(item, Ql(below));
                }
                None => load.orphan(format!("split:{name}"), &below),
            }
        }
        for s in dto.stacks {
            let (Some(item), Some(rarity)) = (load.item(&s.item), rarity_of(&s.rarity)) else {
                load.orphan(s.key(), &s);
                continue;
            };
            let key = StackKey {
                item,
                rarity,
                tier: s.tier,
            };
            // A renamed id can meet its new one: the two stacks join.
            let stack: &mut Stack = bank.stacks.entry(key).or_default();
            stack.count = stack.count.saturating_add(s.count);
            stack.ql_sum = stack.ql_sum.saturating_add(s.ql_sum);
            stack.locked |= s.locked;
        }
        for mut i in dto.instances {
            let (Some(item), Some(rarity)) = (load.item(&i.item), rarity_of(&i.rarity)) else {
                load.orphan(format!("instance:{}", i.id), &i);
                continue;
            };
            let mut enchants = BTreeMap::new();
            for (name, power) in std::mem::take(&mut i.enchants) {
                match load.content.enchants.names.get(&name) {
                    Some(e) => {
                        enchants.insert(e, Power(power));
                    }
                    None => load.orphan(format!("enchant:{}:{name}", i.id), &power),
                }
            }
            let id = InstanceId(i.id);
            bank.instances.insert(
                id,
                Instance {
                    item,
                    ql: Ql(i.ql).min(Ql::MAX),
                    damage: Ql(i.damage).min(Ql::MAX),
                    rarity,
                    enchants,
                    locked: i.locked,
                },
            );
            load.instances.insert(id);
        }
        bank
    }
}

impl SavePart for Activity {
    type Dto = ActivityDto;

    fn to_dto(&self, content: &Content) -> ActivityDto {
        let kind = |k: &str| ActivityDto {
            kind: k.to_owned(),
            ..ActivityDto::default()
        };
        match self {
            Activity::Idle => kind("idle"),
            Activity::Working(w) => ActivityDto {
                work: Some(work_dto(w, content)),
                ..kind("working")
            },
            // The combat system (ticket 0208) saves the fight.
            Activity::Fighting(_) => kind("fighting"),
            Activity::Resting { timer, then } => ActivityDto {
                timer: Some(TimerDto::of(*timer)),
                then: Some(Box::new(then.to_dto(content))),
                ..kind("resting")
            },
            Activity::Dead { timer } => ActivityDto {
                timer: Some(TimerDto::of(*timer)),
                ..kind("dead")
            },
        }
    }

    fn from_dto(dto: ActivityDto, load: &mut Loader<'_>) -> Activity {
        let timer = dto.timer.unwrap_or_default().countdown();
        let activity = match dto.kind.as_str() {
            "idle" => Some(Activity::Idle),
            "working" => dto
                .work
                .and_then(|w| work_from(w, load))
                .map(Activity::Working),
            "fighting" => Some(Activity::Fighting(Box::<Fight>::default())),
            "resting" => Some(Activity::Resting {
                timer,
                then: Box::new(
                    dto.then
                        .map_or(Activity::Idle, |t| Activity::from_dto(*t, load)),
                ),
            }),
            "dead" => Some(Activity::Dead { timer }),
            _ => None,
        };
        activity.unwrap_or_else(|| {
            load.notes.stopped = true;
            Activity::Idle
        })
    }
}

/// `w`, saved.
fn work_dto(w: &Work, content: &Content) -> WorkDto {
    let (count, ql_at_least) = match w.until {
        Until::Forever => (None, None),
        Until::Count(n) => (Some(n), None),
        Until::QlAtLeast(q) => (None, Some(q.0)),
    };
    WorkDto {
        action: content.actions.names.name(w.action).to_owned(),
        target: w.target.map(|t| t.0),
        timer: TimerDto::of(w.timer),
        count,
        ql_at_least,
        done: w.done,
        step: w.step.map(|s| match s {
            ImproveStep::Tool(k) => StepDto {
                kind: "tool".to_owned(),
                id: content.tool_kinds.name(k).to_owned(),
            },
            ImproveStep::Material(t) => StepDto {
                kind: "material".to_owned(),
                id: content.tags.name(t).to_owned(),
            },
        }),
    }
}

/// The work of `w`, or `None` when it can't resume: its action, target or
/// step is gone, or its timer has no length (§4.4, invariant 4).
fn work_from(w: WorkDto, load: &mut Loader<'_>) -> Option<Work> {
    let action = load.action(&w.action)?;
    let target = match w.target {
        Some(t) if load.instances.contains(&InstanceId(t)) => Some(InstanceId(t)),
        Some(_) => return None,
        None => None,
    };
    let step = match w.step {
        None => None,
        Some(s) => Some(match s.kind.as_str() {
            "tool" => ImproveStep::Tool(load.content.tool_kinds.get(&s.id)?),
            "material" => ImproveStep::Material(load.tag(&s.id)?),
            _ => return None,
        }),
    };
    if w.timer.length == 0 {
        return None;
    }
    let until = match (w.count, w.ql_at_least) {
        (Some(n), _) => Until::Count(n),
        (None, Some(q)) => Until::QlAtLeast(Ql(q)),
        (None, None) => Until::Forever,
    };
    Some(Work {
        action,
        target,
        timer: w.timer.countdown(),
        until,
        done: w.done,
        step,
    })
}

impl SavePart for PlaySettings {
    type Dto = SettingsDto;

    fn to_dto(&self, content: &Content) -> SettingsDto {
        let mut pins = Vec::new();
        for (action, tags) in &self.pins {
            for (tag, key) in tags {
                pins.push(PinDto {
                    action: content.actions.names.name(*action).to_owned(),
                    tag: content.tags.name(*tag).to_owned(),
                    item: content.items.names.name(key.item).to_owned(),
                    rarity: rarity_name(key.rarity).to_owned(),
                    tier: key.tier,
                });
            }
        }
        SettingsDto { pins }
    }

    fn from_dto(dto: SettingsDto, load: &mut Loader<'_>) -> PlaySettings {
        let mut settings = PlaySettings::default();
        for p in dto.pins {
            let found = (
                load.action(&p.action),
                load.tag(&p.tag),
                load.item(&p.item),
                rarity_of(&p.rarity),
            );
            let (Some(action), Some(tag), Some(item), Some(rarity)) = found else {
                load.orphan(format!("pin:{}:{}", p.action, p.tag), &p);
                continue;
            };
            let key = StackKey {
                item,
                rarity,
                tier: p.tier,
            };
            settings.pins.entry(action).or_default().insert(tag, key);
        }
        settings
    }
}

impl SavePart for Stats {
    type Dto = StatsDto;

    fn to_dto(&self, _content: &Content) -> StatsDto {
        StatsDto {
            completions: self.completions,
            got: self.got,
            made: self.made,
        }
    }

    fn from_dto(dto: StatsDto, _load: &mut Loader<'_>) -> Stats {
        Stats {
            completions: dto.completions,
            got: dto.got,
            made: dto.made,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::fixtures;

    #[test]
    fn rarities_round_trip_by_name() {
        for r in [
            Rarity::Common,
            Rarity::Rare,
            Rarity::Supreme,
            Rarity::Fantastic,
        ] {
            assert_eq!(rarity_of(rarity_name(r)), Some(r));
        }
        assert_eq!(rarity_of("legendary"), None);
    }

    #[test]
    fn a_timer_keeps_its_length_and_what_is_left() {
        let mut t = Countdown::new(300);
        t.advance(120);
        let back = TimerDto::of(t).countdown();
        assert_eq!(back, t);
        let odd = TimerDto {
            length: 10,
            left: 99,
        };
        assert_eq!(odd.countdown(), Countdown::new(10));
    }

    #[test]
    fn every_activity_round_trips() {
        let content = fixtures::tiny();
        let Some((action, _)) = content.actions.find("fell_oak") else {
            panic!("no fell_oak");
        };
        let mut timer = Countdown::new(360);
        timer.advance(7);
        let work = Work {
            action,
            target: None,
            timer,
            until: Until::QlAtLeast(Ql(500_000)),
            done: 3,
            step: Some(ImproveStep::Material(TagId(0))),
        };
        let all = [
            Activity::Idle,
            Activity::Working(work.clone()),
            Activity::Fighting(Box::default()),
            Activity::Dead { timer },
            Activity::Resting {
                timer,
                then: Box::new(Activity::Working(Work {
                    until: Until::Count(4),
                    step: None,
                    ..work
                })),
            },
        ];
        for a in all {
            let mut load = Loader::new(&content);
            let back = Activity::from_dto(a.to_dto(&content), &mut load);
            assert_eq!(back, a);
            assert!(!load.notes.stopped);
        }
    }

    #[test]
    fn work_that_cannot_resume_stops() {
        let content = fixtures::tiny();
        let ok = WorkDto {
            action: "fell_oak".to_owned(),
            timer: TimerDto {
                length: 60,
                left: 30,
            },
            ..WorkDto::default()
        };
        let cases = [
            WorkDto {
                action: "fell_gone".to_owned(),
                ..ok.clone()
            },
            WorkDto {
                target: Some(42),
                ..ok.clone()
            },
            WorkDto {
                timer: TimerDto::default(),
                ..ok.clone()
            },
            WorkDto {
                step: Some(StepDto {
                    kind: "tool".to_owned(),
                    id: "spoon".to_owned(),
                }),
                ..ok.clone()
            },
        ];
        let mut load = Loader::new(&content);
        assert!(work_from(ok, &mut load).is_some());
        for w in cases {
            let dto = ActivityDto {
                kind: "working".to_owned(),
                work: Some(w),
                ..ActivityDto::default()
            };
            let mut load = Loader::new(&content);
            assert_eq!(Activity::from_dto(dto, &mut load), Activity::Idle);
            assert!(load.notes.stopped);
        }
        let mut load = Loader::new(&content);
        let odd = ActivityDto {
            kind: "flying".to_owned(),
            ..ActivityDto::default()
        };
        assert_eq!(Activity::from_dto(odd, &mut load), Activity::Idle);
        assert!(load.notes.stopped);
    }

    #[test]
    fn orphans_go_back_where_they_came_from() {
        let content = fixtures::tiny();
        let mut dto = World::start(&content, 1).to_dto(&content);
        let have = dto.skills.get("woodcutting").copied();
        let orphans: BTreeMap<String, String> = [
            ("skill:woodcutting", "5"),
            ("skill:fishing", "7000000"),
            ("enchant:0:sharp", "120000"),
            ("enchant:99:sharp", "1"),
            (
                "instance:50",
                "(id:50,item:\"axe\",ql:1,damage:0,rarity:\"common\",enchants:{},locked:false)",
            ),
            ("weird", "1"),
            ("pin:x:y", "not ron ("),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let kept = dto.adopt(orphans);
        assert_eq!(
            dto.skills.get("woodcutting").copied(),
            have,
            "the save's row wins"
        );
        assert_eq!(dto.skills.get("fishing"), Some(&7_000_000));
        assert!(dto.bank.instances.iter().any(|i| i.id == 50));
        let on_first = &dto.bank.instances[0];
        assert_eq!(on_first.enchants.get("sharp"), Some(&120_000));
        assert_eq!(
            kept.keys().map(String::as_str).collect::<Vec<_>>(),
            ["enchant:99:sharp", "pin:x:y", "weird"]
        );
    }
}
