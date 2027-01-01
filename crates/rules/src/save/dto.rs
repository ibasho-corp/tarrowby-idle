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
//! **Later systems.** The queue and the
//! tracks are stubs with nothing to save yet; the body saves
//! the wounds combat (ticket 0208) deals, a fight saves itself
//! (`combat::FightDto`), and an open away run (ticket 0206) saves its
//! report.
//! Each system's ticket implements [`SavePart`] for its state in its own
//! file and adds its field here with `#[serde(default)]` (nothing yet),
//! which keeps older saves of this version readable (§12).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use std::borrow::Cow;

use crate::allow::{self, AllowDto};
use crate::autosell;
use crate::away::{AwayReport, AwayRun, Butchered, Find, WentBack};
use crate::body::{Body, Meal};
use crate::buffs::Buffs;
use crate::combat::{Fight, FightDto};
use crate::command::Holding;
use crate::content::{Content, RenameKind, Renames};
use crate::draughts::DraughtDto;
use crate::event::StopReason;
use crate::farm::Season;
use crate::fires;
use crate::gear::pick::{self, ToolPickDto};
use crate::hold;
use crate::ids::{
    ActionId, AnimalId, AreaId, CharId, CreatureId, CropId, InstanceId, ItemId, Names, ProjectId,
    RoadId, SkillId, SlotId, TagId,
};
use crate::in_use::{Role, Thing};
use crate::lessons::Lessons;
use crate::luck::Rngs;
use crate::mods;
use crate::projects::{self, Projects, ProjectsDto};
use crate::ranch::{self, Ranch, RanchDto};
use crate::records::{HadDto, Records, RecordsDto};
use crate::state::activity::is_zero;
use crate::state::singles::FIRST_COPY;
use crate::state::{
    Activity, Bank, ImproveStep, Instance, Lot, Pass, Pick, Pile, PlaySettings, Rarity, Singles,
    Stack, StackKey, Stats, Until, Work, World, is_default,
};
use crate::units::{BANDS, Band, Coins, Power, Pts, Ql, Steps, Worth, apply_mults};
use crate::{
    draughts, farm, ghosts, grove, hunt, medicine, pets, rarity, roads, shelf, tales, trail, veins,
    work,
};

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
    /// What the things that are no more are worth, by item id.
    owed: BTreeMap<String, Worth>,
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
            owed: BTreeMap::new(),
        }
    }

    /// Keeps `row`, which this content doesn't know, under `key`. Goods are kept beside
    /// others of the same key (loose ones and each bundle of them), which gets a number
    /// then: [`WorldDto::adopt`] reads what they are in the row.
    pub fn orphan<T: Serialize>(&mut self, mut key: String, row: &T) {
        // A DTO is plain data: RON writes every value of it.
        let text = ron::to_string(row).unwrap_or_default();
        let goods = ["stack:", "copies:", "instance:"];
        if goods.iter().any(|kind| key.starts_with(kind)) && self.orphans.contains_key(&key) {
            let mut more = (2_u32..).map(|n| format!("{key}#{n}"));
            key = more
                .find(|own| !self.orphans.contains_key(own))
                .unwrap_or(key);
        }
        self.orphans.insert(key, text);
    }

    /// Whether the skill `id`, which is none now, was cut: the content still has its
    /// name (`was.<id>`).
    #[must_use]
    pub fn cut(&self, id: &str) -> bool {
        self.content.text.contains_key(&format!("was.{id}"))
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

    /// Pays for `count` of the item `id` of quality `ql` if it is one the
    /// game has no more; says whether it is.
    fn pay_gone(&mut self, id: &str, rarity: Rarity, ql: Ql, count: u64) -> bool {
        let Some(&item) = self.content.gone.get(id) else {
            return false;
        };
        let worth = rarity::gone_worth(self.content, item, rarity, ql, count);
        let owed = self.owed.entry(id.to_owned()).or_default();
        owed.0 = owed.0.saturating_add(worth.0);
        let gone = &mut self.notes.gone;
        match gone.iter_mut().find(|(have, ..)| have == id) {
            Some((_, n, _)) => *n = n.saturating_add(count),
            // What it pays is known when all of it is.
            None if count > 0 => gone.push((id.to_owned(), count, Coins(0))),
            None => {}
        }
        true
    }

    /// Gives `world` what the things that are no more sold for, the bonuses to
    /// prices with it and the part of a copper made whole, and what lessons in skills that
    /// are one now cost.
    fn pay_out(&mut self, world: &mut World) {
        let better = mods::prices(self.content, world);
        for (id, _, paid) in &mut self.notes.gone {
            let owed = self.owed.get(id).copied().unwrap_or_default();
            *paid = Worth(apply_mults(owed.0, &[better])).copper_up();
            world.coins.0 = world.coins.0.saturating_add(paid.0);
        }
        let lessons = self.notes.lessons.0;
        world.coins.0 = world.coins.0.saturating_add(lessons);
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

    /// The project `id` is now.
    pub fn project(&mut self, id: &str) -> Option<ProjectId> {
        let c = self.content;
        find(
            &c.projects.names,
            &c.renames,
            Some(RenameKind::Project),
            id,
            &mut self.notes,
        )
    }

    /// The crop `id` is now.
    pub fn crop(&mut self, id: &str) -> Option<CropId> {
        let c = self.content;
        find(
            &c.crops.names,
            &c.renames,
            Some(RenameKind::Crop),
            id,
            &mut self.notes,
        )
    }

    /// The road `id` is now.
    pub fn road(&mut self, id: &str) -> Option<RoadId> {
        let c = self.content;
        find(
            &c.roads.names,
            &c.renames,
            Some(RenameKind::Road),
            id,
            &mut self.notes,
        )
    }

    /// The combat area `id` is now.
    pub fn area(&mut self, id: &str) -> Option<AreaId> {
        let c = self.content;
        find(
            &c.areas.names,
            &c.renames,
            Some(RenameKind::Area),
            id,
            &mut self.notes,
        )
    }

    /// The creature `id` is now.
    pub fn creature(&mut self, id: &str) -> Option<CreatureId> {
        let c = self.content;
        find(
            &c.creatures.names,
            &c.renames,
            Some(RenameKind::Creature),
            id,
            &mut self.notes,
        )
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

/// [`rarity_name`], and nothing for the common one: where many are saved.
fn rarity_said(r: Rarity) -> String {
    match r {
        Rarity::Common => String::new(),
        _ => rarity_name(r).to_owned(),
    }
}

/// The rarity of a saved name.
fn rarity_of(name: &str) -> Option<Rarity> {
    match name {
        "" | "common" => Some(Rarity::Common),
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
    /// What an errand goes back to (ticket 0220; left out while nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<ActivityDto>,
    /// What that goes back to in turn, the next first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<ActivityDto>,
    /// The action id of the gathering that work which ends by itself goes back to
    /// (ticket 0741; left out while there is none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gathering: Option<String>,
    /// When the next foe may come, in steps (left out until there was a
    /// fight).
    #[serde(default, skip_serializing_if = "no_steps")]
    pub next_foe: u64,
    /// Wounds.
    #[serde(default)]
    pub body: BodyDto,
    /// Rested (ticket 0306).
    #[serde(default, skip_serializing_if = "BuffsDto::is_none")]
    pub buffs: BuffsDto,
    /// What the kitchen has written down (ticket 0215).
    #[serde(default, skip_serializing_if = "KitchenDto::is_empty")]
    pub kitchen: KitchenDto,
    /// Until the next lucky moment (ticket 0232).
    #[serde(default, skip_serializing_if = "is_default")]
    pub rarity: rarity::RarityDto,
    /// Rare, Masterwork and Fabled things found, by item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub finds: BTreeMap<String, Vec<u32>>,
    /// The player's toggles.
    pub settings: SettingsDto,
    /// Counters.
    pub stats: StatsDto,
    /// Bought upgrades, by content id.
    pub upgrades: BTreeSet<String>,
    /// Purchases by shop id and offer place (left out while none).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shops: BTreeMap<String, BTreeMap<u16, u32>>,
    /// Lessons learned, by skill id (ticket 0698).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lessons: BTreeMap<String, u32>,
    /// Projects, stations and their loads (ticket 0309).
    #[serde(default, skip_serializing_if = "is_default")]
    pub projects: ProjectsDto,
    /// Plots and what grows on them (ticket 0350).
    #[serde(default, skip_serializing_if = "is_default")]
    pub farm: farm::FarmDto,
    /// The ranch (ticket 0355).
    #[serde(default, skip_serializing_if = "is_default")]
    pub ranch: RanchDto,
    /// What was done, counted (ticket 0309).
    #[serde(default, skip_serializing_if = "is_default")]
    pub records: RecordsDto,
    /// Pets, and the hours worked in each skill.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pets: pets::PetsDto,
    /// Tales and cheer.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tales: tales::TalesDto,
    /// The medicine bag.
    #[serde(default, skip_serializing_if = "is_default")]
    pub medicine: medicine::MedicineDto,
    /// Great beasts and the fighting style.
    #[serde(default, skip_serializing_if = "is_default")]
    pub hunt: hunt::HuntDto,
    /// The grove.
    #[serde(default, skip_serializing_if = "is_default")]
    pub grove: grove::GroveDto,
    /// Veins found.
    #[serde(default, skip_serializing_if = "is_default")]
    pub veins: veins::VeinsDto,
    /// The signs found on each trail.
    #[serde(default, skip_serializing_if = "is_default")]
    pub trails: trail::TrailsDto,
    /// Ghost hunting.
    #[serde(default, skip_serializing_if = "is_default")]
    pub ghosts: ghosts::GhostsDto,
    /// Roads laid.
    #[serde(default, skip_serializing_if = "is_default")]
    pub roads: roads::RoadsDto,
    /// The shelf.
    #[serde(default, skip_serializing_if = "is_default")]
    pub shelf: shelf::ShelfDto,
    /// The next instance's number.
    pub next_instance: u32,
    /// The open away run, if any.
    #[serde(default)]
    pub away: Option<AwayDto>,
    /// The recipes whose goods are sold as they are made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub autosell: Vec<String>,
}

/// For what is left out of a save while it is 0.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for one")]
const fn no_steps(n: &u64) -> bool {
    *n == 0
}

/// The kitchen, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KitchenDto {
    /// The recipes known without having been cooked, by action id.
    pub learned: BTreeSet<String>,
}

impl KitchenDto {
    /// Whether nothing is written down.
    fn is_empty(&self) -> bool {
        self.learned.is_empty()
    }
}

/// The body, saved: wounds in ten-thousandths. Saves from before ticket
/// 0212 have `stamina` and `hunger` too, which are read past.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyDto {
    /// Wounds, 0 to 100.
    #[serde(default)]
    pub wounds: u32,
    /// Natural healing's clock.
    #[serde(default)]
    pub heal: TimerDto,
    /// The meal the character is on (ticket 0305).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meal: Option<MealDto>,
    /// The foods it eats by itself, by item id.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub auto_eat: BTreeSet<String>,
}

/// Rested, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuffsDto {
    /// What is left, in ten-thousandths of a step.
    #[serde(default)]
    pub rested: u64,
    /// Whether it is kept for later.
    #[serde(default)]
    pub keep_rested: bool,
    /// Whether what is being done keeps it, when that isn't `keep_rested`:
    /// the player chose otherwise since it started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<bool>,
    /// The blood draught at work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draught: Option<DraughtDto>,
}

impl BuffsDto {
    /// Whether there is nothing to save.
    const fn is_none(&self) -> bool {
        let rested = self.rested == 0 && !self.keep_rested && self.kept.is_none();
        rested && self.draught.is_none()
    }
}

/// A meal, saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MealDto {
    /// The food's id.
    pub item: String,
    /// Its quality, in ten-thousandths.
    pub ql: u32,
    /// How long it still lasts.
    pub left: TimerDto,
    /// Its rarity, if it is no common one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<String>,
}

impl Default for BodyDto {
    /// A new character's: unhurt.
    fn default() -> BodyDto {
        let body = Body::default();
        BodyDto {
            wounds: body.wounds.0,
            heal: TimerDto::of(body.heal),
            meal: None,
            auto_eat: BTreeSet::new(),
        }
    }
}

/// An open away run, saved: its times in steps and its report so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayDto {
    /// The steps credited.
    pub total: u64,
    /// The steps not simulated yet.
    pub left: u64,
    /// The away time past the cap.
    pub beyond_cap: u64,
    /// What happened so far.
    pub report: ReportDto,
}

/// An away report, saved. It is a summary: a row whose id this content
/// doesn't know is dropped, not orphaned.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportDto {
    /// The steps credited and simulated.
    pub credited: u64,
    /// The away time past the cap.
    pub beyond_cap: u64,
    /// The Rested the time past the cap gave.
    pub rested_gained: u64,
    /// The action id worked when the run opened.
    pub activity_at_start: Option<String>,
    /// Whether the run opened on a fight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fighting_at_start: bool,
    /// The creature id of the one fought then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foe_at_start: Option<String>,
    /// The action id of the dish learned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned: Option<String>,
    /// Why the activity last stopped, and when.
    pub stopped: Option<StopDto>,
    /// What ended and the gathering that went on, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub went_back: Vec<WentBackDto>,
    /// Attempts completed.
    pub completions: u64,
    /// Each skill that moved, by skill id.
    pub skills: BTreeMap<String, MovedDto>,
    /// Each characteristic that moved, by characteristic id.
    pub chars: BTreeMap<String, MovedDto>,
    /// Stacked units that came in.
    pub got: Vec<CountDto>,
    /// Stacked units used (`ql_sum` 0).
    pub used: Vec<CountDto>,
    /// Instances made.
    pub made: u64,
    /// Each instance upgraded, by its number: its quality before and after.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub upgraded: BTreeMap<u32, MovedDto>,
    /// Each station upgraded, by the id of its grade: its quality before and after.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raised: BTreeMap<String, MovedDto>,
    /// The quality each worn instance got back, by its number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub restored: BTreeMap<u32, u32>,
    /// What each of those was, by its number. None in a save from before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub things: BTreeMap<u32, String>,
    /// The worn things nothing was there to bring back, by item id: the tag
    /// of what that takes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cant_restore: BTreeMap<String, String>,
    /// Food eaten, by item id.
    pub eaten: BTreeMap<String, u32>,
    /// When the last meal was over with nothing next to eat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meal_over: Option<u64>,
    /// When the medicine bag ran out, by item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ran_out: BTreeMap<String, u64>,
    /// Kills, by creature id.
    pub kills: BTreeMap<String, u32>,
    /// The corpses cut between fights, by the id of the action that cuts them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub butchered: BTreeMap<String, ButcheredDto>,
    /// The animals that came, by their numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animals: Vec<u32>,
    /// The coats owned for the first time, by species id, a bit each.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub coats: BTreeMap<String, u8>,
    /// Deaths.
    pub deaths: u32,
    /// How often the character stepped back.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rests: u32,
    /// What went to the hold, by item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<String, u64>,
    /// What was thrown away for want of room, by item id. Before there was a hold
    /// (ticket 0755) it was left behind.
    #[serde(
        default,
        alias = "left_behind",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub thrown_away: BTreeMap<String, u64>,
    /// The wares used for the first time, by item id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wares_used: Vec<String>,
    /// Rare, supreme and fantastic items that came out.
    pub rarities: Vec<u32>,
    /// The pets that came: skill id, and the steps worked in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pets: Vec<(String, u64)>,
    /// What they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finds: Vec<FindDto>,
    /// What was used in the place of something else: for what, by its id, what
    /// was used and what is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub took_over: Vec<(String, ThingDto, ThingDto)>,
    /// Money gained (or lost), in the smallest coin.
    pub coins: i64,
    /// Of that, what patients paid, by the id of the action that treats them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paid: BTreeMap<String, u64>,
    /// The veins found and the ore taken, by the id of the action that mines it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub veins: BTreeMap<String, (u32, u64)>,
    /// The ores the bank had no room for, by the same ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_room: Vec<String>,
    /// What work sold as it was made: how many, and what they paid.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sold: BTreeMap<String, (u64, u64)>,
    /// The caskets found, by casket id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub caskets: BTreeMap<String, u32>,
    /// The steps of trails done.
    #[serde(default, skip_serializing_if = "is_default")]
    pub trail_steps: u32,
    /// The projects finished, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub built: Vec<String>,
    /// The loads that were done, by station id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub loads: BTreeMap<String, u32>,
    /// The stations whose fire went out, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub went_out: Vec<String>,
    /// The stations where something done waits for room, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<String>,
    /// The stations that had nothing left to load, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ran_dry: Vec<String>,
    /// The creature that was too much and the easier one, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<(String, String)>,
    /// `World.now` when the run opened.
    pub from: u64,
    /// The time of the latest events.
    pub at: u64,
    /// Stretches of road finished, by road id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roads: BTreeMap<String, u8>,
    /// What became of camps, and the great beasts that turned up.
    #[serde(default, skip_serializing_if = "is_default")]
    pub hunt: hunt::ToldDto,
    /// The season that began, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
}

/// What was cut of one kind of corpse while away, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButcheredDto {
    /// The corpses cut.
    pub cut: u32,
    /// The attempts that missed.
    pub missed: u32,
    /// What came of them, by item id.
    pub got: BTreeMap<String, u64>,
}

/// Something found rare or better while away, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindDto {
    /// The item id.
    pub item: String,
    /// Its rarity.
    pub rarity: String,
    /// The instance's number, for a thing that doesn't stack.
    pub instance: Option<u32>,
    /// Whether it came from a rare material.
    pub passed: bool,
    /// Steps from the run's start.
    pub at: u64,
}

/// A thing as a notice names it, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingDto {
    /// The item id.
    pub item: String,
    /// Its rarity.
    pub rarity: String,
    /// Its tier, of a stack.
    pub tier: u8,
    /// Its number, of a thing that doesn't stack.
    pub instance: Option<u32>,
    /// Its quality then, raw.
    pub ql: u32,
}

/// Work that ended while away and the gathering that went on, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WentBackDto {
    /// Why it ended, and when.
    pub stopped: StopDto,
    /// The action id of the gathering.
    pub to: String,
}

/// Why an activity stopped, and when, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopDto {
    /// `out_of_inputs`, `out_of_any`, `no_tool`, `until_met`, `bank_full`,
    /// `died` or `rule`.
    pub kind: String,
    /// The item id, the tag, the tool kind's id or the rule's text key; empty for
    /// the others.
    pub id: String,
    /// Steps from the run's start.
    pub at: u64,
}

/// Points (in millionths) or a quality (in ten-thousandths) before and
/// after, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovedDto {
    /// Before.
    pub before: u32,
    /// After.
    pub after: u32,
}

impl MovedDto {
    /// The qualities it is of.
    const fn back(self) -> (Ql, Ql) {
        (Ql(self.before), Ql(self.after))
    }
}

/// The rows of [`moved_dto`] again.
fn moved_back<I: Ord>(rows: BTreeMap<I, MovedDto>) -> BTreeMap<I, (Ql, Ql)> {
    rows.into_iter().map(|(id, m)| (id, m.back())).collect()
}

/// The qualities `rows` moved from and to, saved, each by its `id`.
fn moved_dto<K: Copy, I: Ord>(
    rows: &BTreeMap<K, (Ql, Ql)>,
    id: impl Fn(K) -> I,
) -> BTreeMap<I, MovedDto> {
    let rows = rows.iter().map(|(&k, (before, after))| {
        let (before, after) = (before.0, after.0);
        (id(k), MovedDto { before, after })
    });
    rows.collect()
}

/// A count of one stack's units, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountDto {
    /// The item id.
    pub item: String,
    /// Its rarity.
    pub rarity: String,
    /// Its tier.
    pub tier: u8,
    /// How many units.
    pub count: u64,
    /// Their quality summed, raw.
    pub ql_sum: u64,
}

/// The bank, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankDto {
    /// The stacks.
    #[serde(default, skip_serializing_if = "is_default")]
    pub held: HeldDto,
    /// The stacks of a save from before the fine bands (ticket 0725), and those that
    /// were orphans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stacks: Vec<StackDto>,
    /// The single things with something to remember.
    pub instances: Vec<InstanceDto>,
    /// The plain copies.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<CopiesDto>,
    /// Each item's split quality, in ten-thousandths, by item id.
    pub splits: BTreeMap<String, u32>,
    /// Slots.
    pub slots: u16,
    /// What is set aside in bundles, of the items that stack.
    #[serde(default, skip_serializing_if = "is_default")]
    pub bundled: HeldDto,
    /// What is set aside in bundles, of those that don't; of a save from before the
    /// fine bands, all of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bundles: Vec<PileDto>,
    /// What is in the hold, the oldest kind first (ticket 0755).
    #[serde(default, skip_serializing_if = "is_default")]
    pub hold: HeldDto,
}

/// Many stacks, saved side by side: like beside like is the smallest, as text and
/// compressed (ADR-0021).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldDto {
    /// Which each is: the item's id, then `:rare` (or another rarity) if it isn't
    /// common, `:1` if that is its tier, and `!` if it is locked.
    pub of: Vec<String>,
    /// The units of each ([`lots`]), with a space between two.
    pub units: String,
    /// Of bundles, how many units one has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<u64>,
}

impl HeldDto {
    /// Adds a stack.
    pub fn push(&mut self, stack: &StackDto) {
        let mut of = stack.item.clone();
        if stack.rarity != rarity_name(Rarity::Common) {
            of = format!("{of}:{}", stack.rarity);
        }
        if stack.tier > 0 {
            of = format!("{of}:{}", stack.tier);
        }
        if stack.locked {
            of.push('!');
        }
        if !self.of.is_empty() {
            self.units.push(' ');
        }
        self.of.push(of);
        self.units.push_str(&stack.lots);
    }

    /// The stacks, one by one. One with no units written has none.
    fn stacks(self) -> impl Iterator<Item = StackDto> {
        let units = self.units;
        let mut at = 0;
        self.of.into_iter().map(move |of| {
            let rest = units.get(at..).unwrap_or_default();
            let lots = rest.split(' ').next().unwrap_or_default();
            at += lots.len() + 1;
            let (of, locked) = match of.strip_suffix('!') {
                Some(of) => (of, true),
                None => (&*of, false),
            };
            let mut parts = of.split(':');
            let item = parts.next().unwrap_or_default().to_owned();
            let (mut rarity, mut tier) = (rarity_name(Rarity::Common), 0);
            for part in parts {
                match part.parse() {
                    Ok(n) => tier = n,
                    Err(_) => rarity = part,
                }
            }
            let all = read_lots(lots).map(|(lots, _)| whole(&lots));
            let all = all.unwrap_or_default();
            StackDto {
                item,
                rarity: rarity.to_owned(),
                tier,
                count: all.count,
                ql_sum: all.ql_sum,
                locked,
                lots: lots.to_owned(),
                ..StackDto::default()
            }
        })
    }
}

/// All the units of `lots`.
fn whole(lots: &[Lot]) -> Lot {
    let mut all = Lot::default();
    for lot in lots {
        all.put(*lot);
    }
    all
}

/// Says the units of a stack in the digits of [`qualities`]: how many lots it has, and
/// then of each lot, the worst first, one thing after another (like beside like packs
/// the smallest): how many whole points ([`POINT`]) its average is above the last one's;
/// how many more than one it has; what its average has over those points; and, of a lot
/// of more than one, what its sum has over so many times the average. After them `^`
/// and what the best unit has over the last average, where it is known.
#[must_use]
pub fn lots(stack: &Stack) -> String {
    let all = stack.lots();
    let mut out = String::new();
    if all.is_empty() {
        return out;
    }
    number(&mut out, all.len() as u64);
    let average = |lot: &Lot| u64::from(lot.ql().0);
    let mut last = 0;
    for lot in all {
        let at = average(lot) / POINT;
        number(&mut out, at - last);
        last = at;
    }
    for lot in all {
        number(&mut out, lot.count - 1);
    }
    for lot in all {
        number(&mut out, average(lot) % POINT);
    }
    for lot in all.iter().filter(|lot| lot.count > 1) {
        number(&mut out, lot.ql_sum - average(lot) * lot.count);
    }
    if let (Some(top), Some(lot)) = (stack.top(), all.last()) {
        out.push('^');
        number(&mut out, u64::from(top.0 - lot.ql().0));
    }
    out
}

/// What [`lots`] counts qualities in, raw. Of the save alone: no matter how fine the
/// bands are, it stays.
const POINT: u64 = Ql::SCALE as u64;

/// Reads [`lots`]: them, and the best unit known; `None` for nonsense.
fn read_lots(text: &str) -> Option<(Vec<Lot>, Ql)> {
    let mut signs = text.bytes().peekable();
    if signs.peek().is_none() {
        return Some((Vec::new(), Ql::ZERO));
    }
    let many = read_number(&mut signs)?;
    // Each takes three signs or more, so no text makes room for more than it has.
    if many == 0 || many > text.len() as u64 / 3 {
        return None;
    }
    let mut out = Vec::new();
    let mut at = 0_u64;
    for _ in 0..many {
        at = at.checked_add(read_number(&mut signs)?)?;
        let ql_sum = at.checked_mul(POINT)?;
        out.push(Lot { count: 1, ql_sum });
    }
    for lot in &mut out {
        lot.count = read_number(&mut signs)?.checked_add(1)?;
    }
    for lot in &mut out {
        let over = read_number(&mut signs)?;
        let average = lot.ql_sum.checked_add(over)?;
        if over >= POINT || average > u64::from(Ql::MAX.0) {
            return None;
        }
        lot.ql_sum = average.checked_mul(lot.count)?;
    }
    for lot in out.iter_mut().filter(|lot| lot.count > 1) {
        let rest = read_number(&mut signs)?;
        if rest >= lot.count {
            return None;
        }
        lot.ql_sum = lot.ql_sum.checked_add(rest)?;
    }
    let Some(sign) = signs.next() else {
        return Some((out, Ql::ZERO));
    };
    let over = u32::try_from(read_number(&mut signs)?).ok()?;
    let top = Ql(out.last()?.ql().0.checked_add(over)?);
    (sign == b'^' && signs.next().is_none()).then_some((out, top))
}

/// Bundles of one size, saved: the units or the things in them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PileDto {
    /// How many units each has.
    pub size: u64,
    /// The units, of an item that stacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<StackDto>,
    /// The things, of an item that doesn't.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub singles: Vec<InstanceDto>,
    /// The plain copies in them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<CopiesDto>,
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
    /// Its units ([`lots`]); none in a save from before the fine bands.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lots: String,
    /// Of a save from before the fine bands: its units by the six bands, `(band, count,
    /// ql_sum)`, none when all are in the band of the average.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<(u8, u64, u64)>,
    /// Of such a save: the best unit of a band, `(band, quality)`, in ten-thousandths:
    /// only of a thing that helps at home, where it is known to be better than the average.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tops: Vec<(u8, u32)>,
}

impl StackDto {
    /// Its orphan key.
    fn key(&self) -> String {
        format!("stack:{}:{}:{}", self.item, self.rarity, self.tier)
    }

    /// It, as the bank keeps it.
    fn stack(&self) -> Stack {
        // No unit is better than 100%: a damaged sum would be written as nonsense, and
        // the next load would lose the stack.
        let most = |count: u64| count.saturating_mul(Ql::MAX.0.into());
        let whole = Lot {
            count: self.count,
            ql_sum: self.ql_sum.min(most(self.count)),
        };
        let bands = self.bands.iter();
        let bands: Vec<_> = bands.map(|&(b, n, sum)| (b, n, sum.min(most(n)))).collect();
        let mut stack = match read_lots(&self.lots) {
            Some((lots, top)) if !lots.is_empty() => Stack::of_lots(whole, &lots, top),
            _ => Stack::of_bands(whole, &bands, &self.tops),
        };
        stack.locked = self.locked;
        stack
    }
}

/// Gives each of `things` a number of its own. In a damaged save two can have one: the
/// first keeps it, and the other isn't lost.
fn own_numbers(things: &mut [InstanceDto]) {
    let ids = things.iter().map(|i| i.id);
    let last = ids.filter(|&id| id < FIRST_COPY).max();
    let mut spare = last.map_or(0, |last| last.saturating_add(1));
    let mut seen = BTreeSet::new();
    for thing in things {
        if !seen.insert(thing.id) {
            thing.id = spare;
            spare = spare.saturating_add(1);
        }
    }
}

/// Plain copies of one item and rarity, saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopiesDto {
    /// The item's id.
    pub item: String,
    /// Its rarity.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rarity: String,
    /// Their qualities and how many each is ([`qualities`]).
    pub of: String,
}

/// The digits of a number in [`CopiesDto::of`]: 5 bits each, the lowest first, and
/// 32 more on each but the last.
const DIGITS: &[u8; 64] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+-";

/// Writes `n` in the digits.
fn number(out: &mut String, mut n: u64) {
    let digit = |n: u64| {
        let n = usize::try_from(n).unwrap_or(0);
        char::from(DIGITS.get(n).copied().unwrap_or(b'0'))
    };
    while n >= 32 {
        out.push(digit(n % 32 + 32));
        n /= 32;
    }
    out.push(digit(n));
}

/// Reads a [`number`].
fn read_number(signs: &mut impl Iterator<Item = u8>) -> Option<u64> {
    let (mut n, mut shift) = (0_u64, 0_u32);
    loop {
        let sign = signs.next()?;
        let digit = DIGITS.iter().position(|&own| own == sign)? as u64;
        let more = (digit % 32).checked_shl(shift)?;
        n = n
            .checked_add(more)
            .filter(|_| more >> shift == digit % 32)?;
        shift += 5;
        if digit < 32 {
            return Some(n);
        }
    }
}

/// Says each quality in hundredths, the lowest first, as its step from the one before;
/// `*` and a number after it are that many more of it.
#[must_use]
pub fn qualities(copies: impl Iterator<Item = (Ql, u64)>) -> String {
    let (mut out, mut last) = (String::new(), 0);
    for (ql, count) in copies {
        let at = ql.0 / Ql::HUNDREDTH;
        number(&mut out, u64::from(at - last));
        last = at;
        if count > 1 {
            out.push('*');
            number(&mut out, count - 1);
        }
    }
    out
}

/// Reads [`qualities`]; `None` for what it never says.
fn read_qualities(text: &str) -> Option<Vec<(Ql, u64)>> {
    let read = steps_of(text)?;
    // Said otherwise (a quality twice, a number with more digits than it needs or
    // more than there is room for) it is none of ours.
    let rising = read.is_sorted_by(|a, b| a.0 < b.0);
    (rising && qualities(read.iter().copied()) == text).then_some(read)
}

/// The qualities of a text such as [`qualities`] says, or much like it, and how many
/// each is.
fn steps_of(text: &str) -> Option<Vec<(Ql, u64)>> {
    let mut out: Vec<(Ql, u64)> = Vec::new();
    let mut at = 0_u64;
    let mut signs = text.bytes().peekable();
    while let Some(&sign) = signs.peek() {
        let more = sign == b'*';
        if more {
            signs.next();
        }
        let n = read_number(&mut signs)?;
        if more {
            let last = out.last_mut()?;
            last.1 = last.1.checked_add(n)?;
        } else {
            at = at.checked_add(n)?;
            let ql = u32::try_from(at).ok()?.checked_mul(Ql::HUNDREDTH)?;
            out.push((Some(Ql(ql)).filter(|&ql| ql <= Ql::MAX)?, 1));
        }
    }
    Some(out)
}

/// The plain copies of `singles`, saved.
fn copies_of(singles: &Singles, content: &Content) -> Vec<CopiesDto> {
    let kinds = singles.copies().map(|((item, rarity), all)| CopiesDto {
        item: content.items.names.name(item).to_owned(),
        rarity: rarity_said(rarity),
        of: qualities(all.values().map(|copies| (copies.thing.ql, copies.count))),
    });
    kinds.collect()
}

/// Reads plain copies into `into`. Those of an item that is no more are paid for,
/// of one that stacks by now go to its stack.
fn read_copies(saved: Vec<CopiesDto>, into: &mut Singles, bank: &mut Bank, load: &mut Loader<'_>) {
    for own in saved {
        let all = read_qualities(&own.of);
        let (Some(rarity), Some(all)) = (rarity_of(&own.rarity), all) else {
            load.orphan(format!("copies:{}:{}", own.item, own.rarity), &own);
            continue;
        };
        let Some(item) = load.item(&own.item) else {
            let mut left = own.clone();
            let gone = |&(ql, n): &(Ql, u64)| !load.pay_gone(&own.item, rarity, ql, n);
            let kept: Vec<_> = all.into_iter().filter(gone).collect();
            if !kept.is_empty() {
                left.of = qualities(kept.into_iter());
                load.orphan(format!("copies:{}:{}", own.item, own.rarity), &left);
            }
            continue;
        };
        for (ql, n) in all {
            if load.content.items.get(item).stack {
                bank.put(item, rarity, n, ql);
            } else {
                let new = Instance::new(item, ql);
                into.add(&Instance { rarity, ..new }, n);
            }
        }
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
    /// The best quality it has been, in ten-thousandths: `ql` if not
    /// written (a thing at its best, and every one from before ticket 0231,
    /// whose damage is dropped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<u32>,
    /// Its use since it last lost quality, in steps.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub used: u32,
    /// Its rarity; nothing for a common one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rarity: String,
    /// Enchant power in ten-thousandths, by enchant id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub enchants: BTreeMap<String, u32>,
    /// Locked.
    #[serde(default, skip_serializing_if = "is_default")]
    pub locked: bool,
    /// The upgrade pass under way on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<PassDto>,
}

/// An upgrade pass part way, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassDto {
    /// The steps done.
    pub at: u8,
    /// Whether one of them missed.
    pub missed: bool,
    /// The quality its good steps add, in ten-thousandths.
    pub gained: u32,
}

impl PassDto {
    /// Of `pass`.
    pub(crate) const fn of(pass: Pass) -> PassDto {
        PassDto {
            at: pass.at,
            missed: pass.missed,
            gained: pass.gained.0,
        }
    }

    /// The pass it is of.
    pub(crate) fn back(self) -> Pass {
        Pass {
            at: self.at,
            missed: self.missed,
            gained: Ql(self.gained).min(Ql::MAX),
        }
    }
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
    pub(crate) fn of(timer: Countdown) -> TimerDto {
        TimerDto {
            length: timer.length(),
            left: timer.remaining(),
        }
    }

    /// The timer back (what is left at most its length).
    pub(crate) fn countdown(self) -> Countdown {
        let mut timer = Countdown::new(self.length);
        timer.advance(self.length - self.left.min(self.length));
        timer
    }
}

/// What the character is doing, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityDto {
    /// `idle`, `working`, `fighting` or `dead`; `resting` in
    /// saves from before ticket 0212.
    pub kind: String,
    /// Working: the work.
    pub work: Option<WorkDto>,
    /// Dead: the timer.
    pub timer: Option<TimerDto>,
    /// Of an old save's `resting`: what it paused, which goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<Box<ActivityDto>>,
    /// Fighting: the fight. Dead: the one it goes back to.
    #[serde(default)]
    pub fight: Option<FightDto>,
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
    /// An errand: until nothing of it is due.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub due: bool,
    /// Completions since it started.
    pub done: u32,
    /// Improving: what this attempt uses.
    pub step: Option<StepDto>,
    /// The steps at the front of this attempt spent keeping up its tool.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub upkeep: u32,
    /// The rare units picked for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rare: Vec<PickDto>,
    /// It uses none of its inputs, which only speed it up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub without: bool,
}

/// Rare units picked for a job, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PickDto {
    /// The instance's number, for a single thing.
    pub instance: Option<u32>,
    /// The stack's item id.
    pub item: String,
    /// Its rarity.
    pub rarity: String,
    /// Its tier.
    pub tier: u8,
    /// How many units.
    pub count: u32,
}

/// What an improving attempt uses, saved.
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
    /// Whether what is used is left worn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_upkeep: bool,
    /// Which units each action takes first, by action id: `worst`, or the
    /// number of the one quality band. The best where not written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<String, String>,
    /// Whether corpses are left alone between fights.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_butcher: bool,
    /// Whether fights open without the bow.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_bow: bool,
    /// What may be used where any of a kind is taken, where the player said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<AllowDto>,
    /// Which tools are used, where the player picked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolPickDto>,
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
    /// Foes killed.
    #[serde(default)]
    pub kills: u64,
    /// Deaths.
    #[serde(default)]
    pub deaths: u64,
}

impl WorldDto {
    /// Puts `orphans`, rows an earlier load couldn't place, back among the
    /// rows they came from, so the load places them if this content knows
    /// them now (each is orphaned again if not). A row of the save wins
    /// over an orphan of the same key, but an orphaned stack joins it. Says the orphans whose key or text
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
            "lesson" => into(&mut self.lessons),
            "opened" => into(&mut self.records.opened),
            "followed" => into(&mut self.records.trails),
            "learned" => {
                self.kitchen.learned.insert(id.to_owned());
                true
            }
            "split" => into(&mut self.bank.splits),
            "equipped" => into(&mut self.equipped),
            "stack" => ron::from_str::<StackDto>(text).is_ok_and(|s| {
                self.bank.stacks.push(s);
                true
            }),
            "copies" => ron::from_str::<CopiesDto>(text).is_ok_and(|own| {
                self.bank.copies.push(own);
                true
            }),
            "instance" => ron::from_str::<InstanceDto>(text).is_ok_and(|i| {
                if self.bank.instances.iter().any(|have| have.id == i.id) {
                    return false;
                }
                self.bank.instances.push(i);
                true
            }),
            "shop" => id
                .rsplit_once(':')
                .and_then(|(shop, offer)| Some((shop, offer.parse::<u16>().ok()?, number()?)))
                .is_some_and(|(shop, offer, n)| {
                    let offers = self.shops.entry(shop.to_owned()).or_default();
                    offers.entry(offer).or_insert(n);
                    true
                }),
            "pick" => ron::from_str::<String>(text).is_ok_and(|pick| {
                self.settings.picks.entry(id.to_owned()).or_insert(pick);
                true
            }),
            "pin" => ron::from_str::<PinDto>(text).is_ok_and(|p| {
                self.settings.pins.push(p);
                true
            }),
            "thing" => ron::from_str::<HadDto>(text).is_ok_and(|had| {
                self.records.things.entry(id.to_owned()).or_insert(had);
                true
            }),
            "find" => ron::from_str::<Vec<u32>>(text).is_ok_and(|n| {
                self.finds.entry(id.to_owned()).or_insert(n);
                true
            }),
            "kills" => ron::from_str::<u64>(text).is_ok_and(|n| {
                self.records.kills.entry(id.to_owned()).or_insert(n);
                true
            }),
            "plot" | "nursery" => farm::adopt(&mut self.farm, kind, id, text),
            "draught" => draughts::adopt(&mut self.buffs, id, text),
            "road" => roads::adopt(&mut self.roads, id, text),
            "grove" => grove::adopt(&mut self.grove, kind, id, text),
            "pet_worked" | "pet_found" => pets::adopt(&mut self.pets, kind, id, text),
            "medicine_pick" | "medicine_on" => medicine::adopt(&mut self.medicine, kind, id, text),
            _ => {
                veins::adopt(&mut self.veins, kind, id, text)
                    || trail::adopt(&mut self.trails, kind, id, text)
                    || projects::adopt(&mut self.projects, kind, id, text)
                    || hunt::adopt(&mut self.hunt, kind, id, text)
                    || ranch::adopt(&mut self.ranch, kind, id, text)
            }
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
            back: (!self.back.is_idle()).then(|| self.back.to_dto(content)),
            behind: self.behind.iter().map(|a| a.to_dto(content)).collect(),
            gathering: self
                .gathering
                .map(|a| content.actions.names.name(a).to_owned()),
            next_foe: self.next_foe.0,
            body: self.body.to_dto(content),
            buffs: BuffsDto {
                rested: self.buffs.rested,
                keep_rested: self.buffs.keep_rested,
                kept: (self.buffs.kept != self.buffs.keep_rested).then_some(self.buffs.kept),
                draught: self
                    .buffs
                    .draught
                    .as_ref()
                    .map(|d| DraughtDto::of(d, content)),
            },
            kitchen: KitchenDto {
                learned: self
                    .kitchen
                    .learned
                    .iter()
                    .map(|a| content.actions.names.name(*a).to_owned())
                    .collect(),
            },
            rarity: self.rarity.to_dto(content),
            finds: rarity::finds_dto(&self.finds, content),
            settings: self.settings.to_dto(content),
            stats: self.stats.to_dto(content),
            upgrades: self.upgrades.clone(),
            shops: self
                .shops
                .bought
                .iter()
                .map(|(s, o)| (content.shops.names.name(*s).to_owned(), o.clone()))
                .collect(),
            lessons: self.lessons.to_dto(content),
            projects: self.projects.to_dto(content),
            farm: self.farm.to_dto(content),
            ranch: self.ranch.to_dto(content),
            records: self.records.to_dto(content),
            pets: self.pets.to_dto(content),
            tales: self.tales.to_dto(content),
            medicine: self.medicine.to_dto(content),
            hunt: self.hunt.to_dto(content),
            grove: self.grove.to_dto(content),
            veins: self.veins.to_dto(content),
            trails: self.trails.to_dto(content),
            ghosts: self.ghosts.to_dto(content),
            roads: self.roads.to_dto(content),
            shelf: self.shelf.to_dto(content),
            next_instance: self.next_instance,
            away: self.away.as_ref().map(|run| run.to_dto(content)),
            autosell: autosell::save(&self.autosell, content),
        }
    }

    fn from_dto(dto: WorldDto, load: &mut Loader<'_>) -> World {
        let content = load.content;
        // Skills and characteristics the save lacks start at their start.
        let mut world = World::start(content, dto.seed);
        world.rng = dto.rng;
        world.now = Steps(dto.now);
        skills_from(&mut world, dto.skills, load);
        let mut set = BTreeSet::new();
        for (name, raw) in dto.chars {
            match load.char(&name) {
                Some(id) => set_points(&mut world.chars, id.0, raw, set.insert(id)),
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
                    // What goes in no slot any more is taken off: a carving
                    // knife was a weapon once.
                    let held = world.bank.instances.get(&InstanceId(instance));
                    let def = held.map(|i| load.content.items.get(i.item));
                    if def.is_some_and(|def| def.equip.is_some()) {
                        world.equipped.insert(slot, InstanceId(instance));
                    }
                }
                _ => load.orphan(format!("equipped:{name}"), &instance),
            }
        }
        world.coins = Coins(dto.coins);
        let (activity, waiting) = doing(dto.activity, dto.back.into_iter().chain(dto.behind), load);
        world.activity = activity;
        world.gathering = gathering_from(dto.gathering, load);
        world.next_foe = Steps(dto.next_foe);
        world.body = Body::from_dto(dto.body, load);
        world.buffs = Buffs {
            rested: dto.buffs.rested,
            keep_rested: dto.buffs.keep_rested,
            kept: dto.buffs.kept.unwrap_or(dto.buffs.keep_rested),
            draught: dto.buffs.draught.and_then(|d| d.back(load)),
        };
        for name in dto.kitchen.learned {
            match load.action(&name) {
                Some(id) => {
                    world.kitchen.learned.insert(id);
                }
                None => load.orphan(format!("learned:{name}"), &true),
            }
        }
        world.rarity = rarity::RarityClock::from_dto(dto.rarity, load);
        world.finds = rarity::finds_from(dto.finds, load);
        world.settings = PlaySettings::from_dto(dto.settings, load);
        world.stats = Stats::from_dto(dto.stats, load);
        world.upgrades = dto.upgrades;
        for (name, offers) in dto.shops {
            let shop = load
                .content
                .shops
                .find(&name)
                .map(|(id, s)| (id, s.offers.len()));
            for (offer, n) in offers {
                match shop {
                    Some((id, len)) if usize::from(offer) < len => {
                        world.shops.bought.entry(id).or_default().insert(offer, n);
                    }
                    _ => load.orphan(format!("shop:{name}:{offer}"), &n),
                }
            }
        }
        world.lessons = Lessons::from_dto(dto.lessons, load);
        world.projects = Projects::from_dto(dto.projects, load);
        world.farm = farm::Farm::from_dto(dto.farm, load);
        world.ranch = Ranch::from_dto(dto.ranch, load);
        world.records = Records::from_dto(dto.records, load);
        world.pets = pets::Pets::from_dto(dto.pets, load);
        world.tales = tales::Tales::from_dto(dto.tales, load);
        world.medicine = medicine::Medicine::from_dto(dto.medicine, load);
        world.hunt = hunt::Hunt::from_dto(dto.hunt, load);
        // Now that what the player knows is there, and the great beast that is.
        if work::is_waited_for(&world) {
            world.wait(waiting);
        }
        world.grove = grove::Grove::from_dto(dto.grove, load);
        world.veins = veins::Veins::from_dto(dto.veins, load);
        world.trails = trail::Trails::from_dto(dto.trails, load);
        world.ghosts = ghosts::Ghosts::from_dto(dto.ghosts, load);
        world.roads = roads::Roads::from_dto(dto.roads, load);
        world.shelf = shelf::Shelf::from_dto(dto.shelf, load);
        // Never hand out a number an instance has.
        let past_last = load.instances.last().map_or(0, |i| i.0.saturating_add(1));
        world.next_instance = dto.next_instance.max(past_last).min(FIRST_COPY - 1);
        world.away = dto.away.map(|run| AwayRun::from_dto(run, load));
        autosell::load(&dto.autosell, &mut world, load);
        load.pay_out(&mut world);
        world
    }
}

/// The points of the skills of `saved`: of those that are one now, the most. Those of
/// no skill are kept aside, and noted if it was cut.
fn skills_from(world: &mut World, saved: BTreeMap<String, u32>, load: &mut Loader<'_>) {
    let mut set = BTreeSet::new();
    for (name, raw) in saved {
        let Some(id) = load.skill(&name) else {
            load.orphan(format!("skill:{name}"), &raw);
            if load.cut(&name) && Pts(raw) > Pts::points(1) {
                load.notes.cut.push(name);
            }
            continue;
        };
        let now = &load.content.skills.get(id).id;
        if *now != name && Pts(raw) > Pts::points(1) {
            load.notes.joined.push((name, now.clone()));
        }
        set_points(&mut world.skills, id.0, raw, set.insert(id));
    }
}

/// What the character does, and what waits for it to be over. An errand this
/// build lacks is over: what it took the place of goes on.
fn doing(
    activity: ActivityDto,
    waits: impl Iterator<Item = ActivityDto>,
    load: &mut Loader<'_>,
) -> (Activity, Vec<Activity>) {
    let mut activity = Activity::from_dto(activity, load);
    let waits = waits.map(|a| Activity::from_dto(a, load));
    let mut waiting: Vec<Activity> = waits.filter(|a| !a.is_idle()).collect();
    if activity.is_idle() && !waiting.is_empty() {
        activity = waiting.remove(0);
        load.notes.stopped = false;
    }
    (activity, waiting)
}

/// The gathering to go back to, if it still is one.
fn gathering_from(name: Option<String>, load: &mut Loader<'_>) -> Option<ActionId> {
    let action = load.action(&name?)?;
    let gathers = load.content.actions.get(action).gathers();
    gathers.then_some(action)
}

/// Sets point `id` of `values` to `raw`, at most `Pts::MAX`. When it isn't the
/// `first` the save has for it (a rename joined two), the most of them stays.
fn set_points(values: &mut [Pts], id: u16, raw: u32, first: bool) {
    if let Some(p) = values.get_mut(usize::from(id)) {
        let raw = Pts(raw).min(Pts::MAX);
        *p = if first { raw } else { raw.max(*p) };
    }
}

impl SavePart for Bank {
    type Dto = BankDto;

    fn to_dto(&self, content: &Content) -> BankDto {
        let item = |id: ItemId| content.items.names.name(id).to_owned();
        let stack = |(key, s): (&StackKey, &Stack)| StackDto {
            item: item(key.item),
            rarity: rarity_name(key.rarity).to_owned(),
            tier: key.tier,
            count: s.count,
            ql_sum: s.ql_sum,
            locked: s.locked,
            lots: lots(s),
            ..StackDto::default()
        };
        let single = |(id, i): (&InstanceId, &Instance)| InstanceDto {
            id: id.0,
            item: item(i.item),
            ql: i.ql.0,
            best: (i.best > i.ql).then_some(i.best.0),
            used: i.used,
            rarity: rarity_said(i.rarity),
            enchants: i
                .enchants
                .iter()
                .map(|(e, p)| (content.enchants.names.name(*e).to_owned(), p.0))
                .collect(),
            locked: i.locked,
            pass: (!i.pass.is_none()).then_some(PassDto::of(i.pass)),
        };
        let piles = self.bundles.iter();
        let piles = piles.flat_map(|(key, piles)| piles.iter().map(move |pile| (key, pile)));
        let (mut held, mut bundled) = (HeldDto::default(), HeldDto::default());
        for own in &self.stacks {
            held.push(&stack(own));
        }
        let mut waiting = HeldDto::default();
        for (key, units) in &self.hold {
            waiting.push(&stack((key, units)));
        }
        let (stacked, single_things): (Vec<_>, Vec<_>) =
            piles.partition(|(_, pile)| pile.units.count > 0);
        for (key, pile) in stacked {
            bundled.push(&stack((key, &pile.units)));
            bundled.sizes.push(pile.size);
        }
        BankDto {
            held,
            stacks: Vec::new(),
            instances: self.instances.own().iter().map(single).collect(),
            copies: copies_of(&self.instances, content),
            splits: self.splits.iter().map(|(i, q)| (item(*i), q.0)).collect(),
            slots: self.slots,
            bundled,
            bundles: single_things
                .into_iter()
                .map(|(_, pile)| PileDto {
                    size: pile.size,
                    units: None,
                    singles: pile.singles.own().iter().map(single).collect(),
                    copies: copies_of(&pile.singles, content),
                })
                .collect(),
            hold: waiting,
        }
    }

    fn from_dto(mut dto: BankDto, load: &mut Loader<'_>) -> Bank {
        let mut bank = Bank {
            slots: dto.slots,
            best_known: crate::home::best_known(load.content),
            ..Bank::default()
        };
        for (name, below) in std::mem::take(&mut dto.splits) {
            match load.item(&name) {
                Some(item) => {
                    bank.splits.insert(item, Ql(below));
                }
                None if load.content.gone.contains_key(&name) => {}
                None => load.orphan(format!("split:{name}"), &below),
            }
        }
        let bundled = read_piles(&mut dto, &mut bank, load);
        let stacks = dto.held.stacks().chain(dto.stacks).map(|s| (false, s));
        let in_hold = dto.hold.stacks().map(|s| (true, s));
        for (in_hold, s) in stacks.chain(in_hold) {
            if !s.lots.is_empty() && read_lots(&s.lots).is_none() {
                load.orphan(s.key(), &s);
                continue;
            }
            let (Some(item), Some(rarity)) = (load.item(&s.item), rarity_of(&s.rarity)) else {
                let tier = rarity_of(&s.rarity).unwrap_or_default();
                let lot = Lot {
                    count: s.count,
                    ql_sum: s.ql_sum,
                };
                if !load.pay_gone(&s.item, tier, lot.ql(), s.count) {
                    load.orphan(s.key(), &s);
                }
                continue;
            };
            let key = StackKey {
                item,
                rarity,
                tier: s.tier,
            };
            // A renamed id can meet its new one: the two stacks join.
            if in_hold {
                hold::add(&mut bank.hold, key, &s.stack());
            } else {
                bank.join(key, &s.stack());
            }
        }
        let mut copies = Singles::default();
        read_copies(dto.copies, &mut copies, &mut bank, load);
        bank.instances.append(copies);
        own_numbers(&mut dto.instances);
        for mut i in dto.instances {
            if i.id >= FIRST_COPY {
                // Only an edited save has it: the number stands for plain copies.
                load.orphan(format!("instance:{}", i.id), &i);
                continue;
            }
            let (Some(item), Some(rarity)) = (load.item(&i.item), rarity_of(&i.rarity)) else {
                let tier = rarity_of(&i.rarity).unwrap_or_default();
                if load.pay_gone(&i.item, tier, Ql(i.ql), 1) {
                    continue;
                }
                load.orphan(format!("instance:{}", i.id), &i);
                continue;
            };
            if load.content.items.get(item).stack {
                // It stacks since the save was written. One locked locks the stack.
                let key = bank.put(item, rarity, 1, Ql(i.ql).min(Ql::MAX));
                if let Some(stack) = bank.stacks.get_mut(&key) {
                    stack.locked |= i.locked;
                }
                continue;
            }
            let mut enchants = BTreeMap::new();
            for (name, power) in std::mem::take(&mut i.enchants) {
                match load.content.enchants.names.get(&name) {
                    Some(e) => {
                        enchants.insert(e, Power(power));
                    }
                    None => load.orphan(format!("enchant:{}:{name}", i.id), &power),
                }
            }
            // A pass past its profile's last step starts over.
            let steps = load.content.items.get(item).improve;
            let steps = steps.map_or(0, |(p, _)| load.content.improve.get(p).steps.len());
            let pass = i.pass.filter(|p| usize::from(p.at) < steps);
            let id = InstanceId(i.id);
            let ql = Ql(i.ql).min(Ql::MAX);
            bank.instances.insert(
                id,
                Instance {
                    item,
                    ql,
                    best: i.best.map_or(ql, |best| Ql(best).clamp(ql, Ql::MAX)),
                    used: i.used,
                    rarity,
                    enchants,
                    locked: i.locked,
                    pass: pass.map_or(Pass::default(), PassDto::back),
                },
            );
            load.instances.insert(id);
        }
        tie(&mut bank, bundled);
        bank
    }
}

/// Sets the single things of the bundles [`read_piles`] told of aside: those of one with
/// a thing that wasn't read stay loose.
fn tie(bank: &mut Bank, bundled: Vec<Tied>) {
    for (key, size, ids, copies) in bundled {
        let mut pile = Pile {
            size,
            singles: copies,
            ..Pile::default()
        };
        for id in ids {
            if let Some(single) = bank.instances.remove(&id) {
                pile.singles.insert(id, single);
            }
        }
        if (pile.singles.len() as u64).checked_rem(size) == Some(0) {
            bank.set_aside(key, pile);
        } else {
            bank.instances.append(pile.singles);
        }
    }
}

/// Bundles of single things: their stack key, size, numbers and plain copies.
type Tied = (StackKey, u64, Vec<InstanceId>, Singles);

/// Reads the bundles of `dto`: those of stacked units into `bank`, and of single things
/// their stack key, size and numbers, for when the things themselves are read. What is in a
/// bundle of what is no more, or stacks now, goes to the loose ones of `dto`.
fn read_piles(dto: &mut BankDto, bank: &mut Bank, load: &mut Loader<'_>) -> Vec<Tied> {
    let mut tied = Vec::new();
    let mut stacked = std::mem::take(&mut dto.bundled);
    let sizes = std::mem::take(&mut stacked.sizes);
    let stacked = sizes.into_iter().zip(stacked.stacks());
    let stacked = stacked.map(|(size, units)| PileDto {
        size,
        units: Some(units),
        ..PileDto::default()
    });
    for pile in stacked.chain(std::mem::take(&mut dto.bundles)) {
        let mut whole = |item: &str, rarity: &str, stacks: bool| {
            let item = load.item(item)?;
            let rarity = rarity_of(rarity)?;
            (load.content.items.get(item).stack == stacks).then_some((item, rarity))
        };
        if let Some(s) = pile.units {
            let kind = whole(&s.item, &s.rarity, true);
            let whole = s.count > 0 && s.count.checked_rem(pile.size) == Some(0);
            let kind = kind.filter(|_| whole);
            let Some((item, rarity)) = kind else {
                dto.stacks.push(s);
                continue;
            };
            let key = StackKey {
                item,
                rarity,
                tier: s.tier,
            };
            let units = s.stack();
            let pile = Pile {
                size: pile.size,
                units,
                ..Pile::default()
            };
            bank.set_aside(key, pile);
            continue;
        }
        let first = pile.singles.first().map(|i| (&i.item, &i.rarity));
        let first = first.or_else(|| pile.copies.first().map(|c| (&c.item, &c.rarity)));
        let kind = first.and_then(|(item, rarity)| whole(item, rarity, false));
        let mut copies = Singles::default();
        if kind.is_some() {
            read_copies(pile.copies, &mut copies, bank, load);
        } else {
            dto.copies.extend(pile.copies);
        }
        let count = pile.singles.len() as u64 + copies.len() as u64;
        if let Some((item, rarity)) = kind
            && count.checked_rem(pile.size) == Some(0)
        {
            let ids: Vec<_> = pile.singles.iter().map(|i| InstanceId(i.id)).collect();
            let key = StackKey {
                item,
                rarity,
                tier: 0,
            };
            tied.push((key, pile.size, ids, copies));
        } else {
            bank.instances.append(copies);
        }
        dto.instances.extend(pile.singles);
    }
    tied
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
            Activity::Fighting(f) => ActivityDto {
                fight: Some(f.to_dto(content)),
                ..kind("fighting")
            },
            Activity::Dead { timer, fight } => ActivityDto {
                timer: Some(TimerDto::of(*timer)),
                fight: fight.as_ref().map(|f| f.to_dto(content)),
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
            "fighting" => dto
                .fight
                .and_then(|f| Fight::from_dto(f, load))
                .map(|f| Activity::Fighting(Box::new(f))),
            "resting" => Some(
                dto.then
                    .map_or(Activity::Idle, |t| Activity::from_dto(*t, load)),
            ),
            "dead" => {
                let fight = dto.fight.and_then(|f| Fight::from_dto(f, load));
                Some(Activity::Dead {
                    timer,
                    fight: fight.map(Box::new),
                })
            }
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
        Until::Forever | Until::Due => (None, None),
        Until::Count(n) => (Some(n), None),
        Until::QlAtLeast(q) => (None, Some(q.0)),
    };
    WorkDto {
        due: w.until == Until::Due,
        action: content.actions.names.name(w.action).to_owned(),
        target: w.target.map(|t| t.0),
        timer: TimerDto::of(w.timer),
        count,
        ql_at_least,
        done: w.done,
        upkeep: w.upkeep,
        without: w.without,
        rare: w.rare.iter().map(|pick| pick_dto(pick, content)).collect(),
        step: w.step.map(|s| match s {
            ImproveStep::Tool(k) => StepDto {
                kind: "tool".to_owned(),
                id: content.tool_kinds.name(k).to_owned(),
            },
            ImproveStep::Material(t) => StepDto {
                kind: "material".to_owned(),
                id: content.tags.name(t).to_owned(),
            },
            ImproveStep::Inputs => StepDto {
                kind: "inputs".to_owned(),
                id: String::new(),
            },
        }),
    }
}

/// Rare units picked, saved.
fn pick_dto((what, count): &(Holding, u32), content: &Content) -> PickDto {
    let count = *count;
    match what {
        Holding::Instance(id) => PickDto {
            instance: Some(id.0),
            count,
            ..PickDto::default()
        },
        Holding::Stack(key) => PickDto {
            instance: None,
            item: content.items.names.name(key.item).to_owned(),
            rarity: rarity_name(key.rarity).to_owned(),
            tier: key.tier,
            count,
        },
    }
}

/// The units of `p`, or `None` when what they were of is gone.
fn pick_from(p: &PickDto, load: &mut Loader<'_>) -> Option<(Holding, u32)> {
    let what = match p.instance {
        Some(id) => {
            let id = InstanceId(id);
            Holding::Instance(load.instances.contains(&id).then_some(id)?)
        }
        None => Holding::Stack(StackKey {
            item: load.item(&p.item)?,
            rarity: rarity_of(&p.rarity)?,
            tier: p.tier,
        }),
    };
    Some((what, p.count))
}

/// The work of `w`, or `None` when it can't resume: its action, target,
/// step or a rare thing picked for it is gone, or its timer has no length (§4.4, invariant 4).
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
            "inputs" => ImproveStep::Inputs,
            _ => return None,
        }),
    };
    if w.timer.length == 0 {
        return None;
    }
    let until = match (w.count, w.ql_at_least) {
        (Some(n), _) => Until::Count(n),
        (None, Some(q)) => Until::QlAtLeast(Ql(q)),
        (None, None) if w.due => Until::Due,
        (None, None) => Until::Forever,
    };
    let rare = w.rare.iter().map(|p| pick_from(p, load));
    let rare = rare.collect::<Option<Vec<_>>>()?;
    Some(Work {
        rare,
        without: w.without && load.content.actions.get(action).without.is_some(),
        action,
        target,
        timer: w.timer.countdown(),
        until,
        done: w.done,
        step,
        // Never the whole attempt: what is left is the work's own.
        upkeep: w.upkeep.min(w.timer.length - 1),
    })
}

/// The quality band and the id of `band:id`.
fn banded(text: &str) -> Option<(Band, &str)> {
    let (band, id) = text.split_once(':')?;
    Some((Band(band.parse().ok()?), id))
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
        let picks = self.picks.iter().filter_map(|(action, pick)| {
            let how = match pick {
                Pick::Best => return None,
                Pick::Worst => "worst".to_owned(),
                Pick::Only(band) => band.0.to_string(),
            };
            Some((content.actions.names.name(*action).to_owned(), how))
        });
        SettingsDto {
            picks: picks.collect(),
            pins,
            no_upkeep: self.no_upkeep,
            no_butcher: self.no_butcher,
            no_bow: self.no_bow,
            allow: allow::save(&self.allow, content),
            tools: pick::save(&self.tools, content),
        }
    }

    fn from_dto(dto: SettingsDto, load: &mut Loader<'_>) -> PlaySettings {
        let mut settings = PlaySettings {
            no_upkeep: dto.no_upkeep,
            no_butcher: dto.no_butcher,
            no_bow: dto.no_bow,
            allow: allow::load(dto.allow, load),
            tools: pick::load(&dto.tools, load),
            ..PlaySettings::default()
        };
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
            // The save's own come before the orphans, and win.
            let pins = settings.pins.entry(action).or_default();
            pins.entry(tag).or_insert(key);
        }
        for (name, how) in dto.picks {
            let band = || how.parse::<u8>().ok().filter(|b| usize::from(*b) < BANDS);
            let pick = if how == "worst" {
                Some(Pick::Worst)
            } else {
                band().map(|band| Pick::Only(Band(band)))
            };
            match (load.action(&name), pick) {
                (Some(action), Some(pick)) => {
                    settings.picks.insert(action, pick);
                }
                _ => load.orphan(format!("pick:{name}"), &how),
            }
        }
        settings
    }
}

impl SavePart for Body {
    type Dto = BodyDto;

    fn to_dto(&self, content: &Content) -> BodyDto {
        let id = |item: ItemId| content.items.get(item).id.clone();
        BodyDto {
            wounds: self.wounds.0,
            heal: TimerDto::of(self.heal),
            meal: self.meal.as_ref().map(|meal| MealDto {
                item: id(meal.item),
                ql: meal.ql.0,
                left: TimerDto::of(meal.left),
                rarity: (meal.rarity != Rarity::Common)
                    .then(|| rarity_name(meal.rarity).to_owned()),
            }),
            auto_eat: self.auto_eat.iter().map(|&item| id(item)).collect(),
        }
    }

    /// A meal of a food this content lacks is over.
    fn from_dto(dto: BodyDto, load: &mut Loader<'_>) -> Body {
        let meal = dto.meal.and_then(|meal| {
            Some(Meal {
                item: load.item(&meal.item)?,
                ql: Ql(meal.ql).min(Ql::MAX),
                left: meal.left.countdown(),
                rarity: meal.rarity.and_then(|r| rarity_of(&r)).unwrap_or_default(),
            })
        });
        let auto_eat = dto.auto_eat.iter().filter_map(|id| load.item(id));
        Body {
            auto_eat: auto_eat.collect(),
            meal,
            wounds: Ql(dto.wounds).min(Ql::MAX),
            heal: dto.heal.countdown(),
        }
    }
}

impl SavePart for AwayRun {
    type Dto = AwayDto;

    fn to_dto(&self, content: &Content) -> AwayDto {
        AwayDto {
            total: self.total.0,
            left: self.left.0,
            beyond_cap: self.beyond_cap.0,
            report: self.report.to_dto(content),
        }
    }

    fn from_dto(dto: AwayDto, load: &mut Loader<'_>) -> AwayRun {
        AwayRun {
            total: Steps(dto.total),
            left: Steps(dto.left),
            beyond_cap: Steps(dto.beyond_cap),
            report: AwayReport::from_dto(dto.report, load),
        }
    }
}

/// Why a run stopped and when, saved.
fn stop_dto(why: &StopReason, at: Steps, content: &Content) -> StopDto {
    let item = |id: ItemId| content.items.names.name(id).to_owned();
    let (kind, id) = match why {
        StopReason::OutOfInputs(i) => ("out_of_inputs", item(*i)),
        StopReason::OutOfAny(t) => ("out_of_any", content.tags.name(*t).to_owned()),
        StopReason::OutOfInputsIn(i, band) => {
            ("out_of_inputs_in", format!("{}:{}", band.0, item(*i)))
        }
        StopReason::OutOfAnyIn(t, band) => {
            let tag = content.tags.name(*t);
            ("out_of_any_in", format!("{}:{tag}", band.0))
        }
        StopReason::NoneAllowed(taker, tag, off) => {
            let words = allow::stop_save(content, (*taker, *tag), *off);
            ("none_allowed", words)
        }
        StopReason::OutOfFuel(tag, off) => ("out_of_fuel", fires::stop_save(content, *tag, *off)),
        StopReason::NoTool(k) => ("no_tool", content.tool_kinds.name(*k).to_owned()),
        StopReason::UntilMet => ("until_met", String::new()),
        StopReason::BankFull => ("bank_full", String::new()),
        StopReason::Died => ("died", String::new()),
        StopReason::Rule(key) => ("rule", key.to_string()),
    };
    StopDto {
        kind: kind.to_owned(),
        id,
        at: at.0,
    }
}

/// What ended while away and what went on, saved.
fn went_back_dto(all: &[WentBack], content: &Content) -> Vec<WentBackDto> {
    let one = |b: &WentBack| WentBackDto {
        stopped: stop_dto(&b.why, b.at, content),
        to: content.actions.names.name(b.to).to_owned(),
    };
    all.iter().map(one).collect()
}

/// Why a run stopped, and what went on before that, back.
fn ended_from(
    (stopped, went_back): (Option<StopDto>, Vec<WentBackDto>),
    load: &mut Loader<'_>,
) -> (Option<(StopReason, Steps)>, Vec<WentBack>) {
    let stopped = stopped.and_then(|s| stop_back(s, load));
    let went_back = went_back.into_iter().filter_map(|b| {
        let (why, at) = stop_back(b.stopped, load)?;
        let to = load.action(&b.to)?;
        Some(WentBack { why, to, at })
    });
    (stopped, went_back.collect())
}

/// Why a run stopped and when, back; none for a reason this build lacks.
fn stop_back(s: StopDto, load: &mut Loader<'_>) -> Option<(StopReason, Steps)> {
    let why = match s.kind.as_str() {
        "out_of_inputs" => StopReason::OutOfInputs(load.item(&s.id)?),
        "out_of_any" => StopReason::OutOfAny(load.content.tags.get(&s.id)?),
        "out_of_inputs_in" => {
            let (band, id) = banded(&s.id)?;
            StopReason::OutOfInputsIn(load.item(id)?, band)
        }
        "out_of_any_in" => {
            let (band, id) = banded(&s.id)?;
            StopReason::OutOfAnyIn(load.content.tags.get(id)?, band)
        }
        "none_allowed" => {
            let (taker, tag, off) = allow::stop_load(&s.id, load)?;
            StopReason::NoneAllowed(taker, tag, off)
        }
        "out_of_fuel" => fires::stop_load(&s.id, load)?,
        "no_tool" => StopReason::NoTool(load.content.tool_kinds.get(&s.id)?),
        "until_met" => StopReason::UntilMet,
        "bank_full" => StopReason::BankFull,
        "died" => StopReason::Died,
        "rule" => StopReason::Rule(Cow::Owned(s.id)),
        _ => return None,
    };
    Some((why, Steps(s.at)))
}

/// The rows of `saved` whose name `find` knows.
fn known<K: Ord, V>(
    saved: impl IntoIterator<Item = (String, V)>,
    mut find: impl FnMut(&str) -> Option<K>,
) -> BTreeMap<K, V> {
    let rows = saved.into_iter();
    rows.filter_map(|(name, row)| Some((find(&name)?, row)))
        .collect()
}

/// The stack a saved count is of.
fn counted(c: &CountDto, load: &mut Loader<'_>) -> Option<StackKey> {
    Some(StackKey {
        item: load.item(&c.item)?,
        rarity: rarity_of(&c.rarity)?,
        tier: c.tier,
    })
}

/// Rows by dense id, saved by the name of each.
fn named<K: Copy, V: Copy>(
    rows: &BTreeMap<K, V>,
    name: impl Fn(K) -> String,
) -> BTreeMap<String, V> {
    rows.iter().map(|(&id, &row)| (name(id), row)).collect()
}

/// A thing found rare or better, saved.
fn find_dto(f: &Find, content: &Content) -> FindDto {
    FindDto {
        item: content.items.names.name(f.item).to_owned(),
        rarity: rarity_name(f.tier).to_owned(),
        instance: f.instance.map(|i| i.0),
        passed: f.passed,
        at: f.at.0,
    }
}

/// `f`, loaded, if its item is still known.
fn find_from(f: &FindDto, load: &mut Loader<'_>) -> Option<Find> {
    Some(Find {
        tier: rarity_of(&f.rarity)?,
        item: load.item(&f.item)?,
        instance: f.instance.map(InstanceId),
        passed: f.passed,
        at: Steps(f.at),
    })
}

/// The corpses `all` cut, saved.
fn cuts_dto(
    all: &BTreeMap<ActionId, Butchered>,
    content: &Content,
) -> BTreeMap<String, ButcheredDto> {
    let one = |(&action, all): (&ActionId, &Butchered)| {
        let got = named(&all.got, |i| content.items.names.name(i).to_owned());
        let (cut, missed) = (all.cut, all.missed);
        let name = content.actions.names.name(action).to_owned();
        (name, ButcheredDto { cut, missed, got })
    };
    all.iter().map(one).collect()
}

/// The corpses `all` cut, loaded.
fn cuts_from(
    all: BTreeMap<String, ButcheredDto>,
    load: &mut Loader<'_>,
) -> BTreeMap<ActionId, Butchered> {
    let one = |(name, all): (String, ButcheredDto)| {
        let ButcheredDto { cut, missed, got } = all;
        let action = load.action(&name)?;
        let got = known(got, |name| load.item(name));
        Some((action, Butchered { cut, missed, got }))
    };
    all.into_iter().filter_map(one).collect()
}

/// A thing a notice named, saved.
fn thing_dto(t: &Thing, content: &Content) -> ThingDto {
    let (tier, instance) = match t.what {
        Holding::Stack(key) => (key.tier, None),
        Holding::Instance(id) => (0, Some(id.0)),
    };
    ThingDto {
        item: content.items.names.name(t.item).to_owned(),
        rarity: rarity_name(t.rarity).to_owned(),
        tier,
        instance,
        ql: t.ql.0,
    }
}

/// `t`, loaded, if its item is still known.
fn thing_from(t: &ThingDto, load: &mut Loader<'_>) -> Option<Thing> {
    let (item, rarity) = (load.item(&t.item)?, rarity_of(&t.rarity)?);
    let tier = t.tier;
    let stack = StackKey { item, rarity, tier };
    let instance = t.instance.map(|id| Holding::Instance(InstanceId(id)));
    Some(Thing {
        what: instance.unwrap_or(Holding::Stack(stack)),
        item,
        rarity,
        ql: Ql(t.ql),
    })
}

/// What took the place of what, saved.
fn took_over_dto(
    all: &BTreeMap<Role, (Thing, Thing)>,
    content: &Content,
) -> Vec<(String, ThingDto, ThingDto)> {
    let of = |t| thing_dto(t, content);
    let rows = all.iter();
    rows.map(|(role, (from, to))| (role.id(content), of(from), of(to)))
        .collect()
}

/// `all`, loaded: the rows whose role and things are still known.
fn took_over_from(
    all: &[(String, ThingDto, ThingDto)],
    load: &mut Loader<'_>,
) -> BTreeMap<Role, (Thing, Thing)> {
    let one = |(role, from, to): &(String, ThingDto, ThingDto)| {
        let role = Role::from_id(load.content, role)?;
        Some((role, (thing_from(from, load)?, thing_from(to, load)?)))
    };
    all.iter().filter_map(one).collect()
}

impl SavePart for AwayReport {
    type Dto = ReportDto;

    fn to_dto(&self, content: &Content) -> ReportDto {
        let item = |id: ItemId| content.items.names.name(id).to_owned();
        let count = |key: &StackKey, count: u64, ql_sum: u64| CountDto {
            item: item(key.item),
            rarity: rarity_name(key.rarity).to_owned(),
            tier: key.tier,
            count,
            ql_sum,
        };
        let moved = |(before, after): &(Pts, Pts)| MovedDto {
            before: before.0,
            after: after.0,
        };
        let project = |p: &ProjectId| content.projects.names.name(*p).to_owned();
        let action = |a: ActionId| content.actions.names.name(a).to_owned();
        let foe = |c: CreatureId| content.creatures.names.name(c).to_owned();
        let stopped = self.stopped.as_ref();
        ReportDto {
            credited: self.credited.0,
            beyond_cap: self.beyond_cap.0,
            rested_gained: self.rested_gained.0,
            activity_at_start: self.activity_at_start.map(action),
            fighting_at_start: self.fighting_at_start,
            foe_at_start: self.foe_at_start.map(foe),
            learned: self.learned.map(action),
            stopped: stopped.map(|(why, at)| stop_dto(why, *at, content)),
            went_back: went_back_dto(&self.went_back, content),
            completions: self.completions,
            skills: self
                .skills
                .iter()
                .map(|(s, m)| (content.skills.names.name(*s).to_owned(), moved(m)))
                .collect(),
            chars: self
                .chars
                .iter()
                .map(|(c, m)| (content.chars.names.name(*c).to_owned(), moved(m)))
                .collect(),
            got: self
                .got
                .iter()
                .map(|(key, (n, sum))| count(key, *n, *sum))
                .collect(),
            used: self.used.iter().map(|(key, n)| count(key, *n, 0)).collect(),
            made: self.made,
            raised: moved_dto(&self.raised, |p| content.projects.names.name(p).to_owned()),
            upgraded: moved_dto(&self.upgraded, |id| id.0),
            restored: self.restored.iter().map(|(id, ql)| (id.0, ql.0)).collect(),
            things: self.things.iter().map(|(id, i)| (id.0, item(*i))).collect(),
            cant_restore: self
                .cant_restore
                .iter()
                .map(|(i, tag)| (item(*i), content.tags.name(*tag).to_owned()))
                .collect(),
            ran_out: self
                .ran_out
                .iter()
                .map(|(&i, at)| (item(i), at.0))
                .collect(),
            eaten: self.eaten.iter().map(|(i, n)| (item(*i), *n)).collect(),
            animals: self.animals.iter().map(|id| id.0).collect(),
            coats: named(&self.coats, |s| content.species.names.name(s).to_owned()),
            meal_over: self.meal_over.map(|at| at.0),
            kills: self.kills.iter().map(|(&c, n)| (foe(c), *n)).collect(),
            butchered: cuts_dto(&self.butchered, content),
            deaths: self.deaths,
            rests: self.rests,
            held: named(&self.held, item),
            thrown_away: named(&self.thrown_away, item),
            sold: named(&self.sold, item),
            wares_used: self.wares_used.iter().map(|i| item(*i)).collect(),
            rarities: self.rarities.to_vec(),
            pets: pets::came_dto(&self.pets, content),
            finds: self.finds.iter().map(|f| find_dto(f, content)).collect(),
            took_over: took_over_dto(&self.took_over, content),
            coins: self.coins,
            paid: self.paid.iter().map(|(a, n)| (action(*a), *n)).collect(),
            veins: self.veins.iter().map(|(a, v)| (action(*a), *v)).collect(),
            no_room: self.no_room.iter().map(|a| action(*a)).collect(),
            caskets: named(&self.caskets, |c| content.caskets.names.name(c).to_owned()),
            trail_steps: self.trail_steps,
            built: self.built.iter().map(project).collect(),
            loads: self.loads.iter().map(|(p, n)| (project(p), *n)).collect(),
            went_out: self.went_out.iter().map(project).collect(),
            waits: self.waits.iter().map(project).collect(),
            ran_dry: self.ran_dry.iter().map(project).collect(),
            settled: self.settled.map(|(from, to)| (foe(from), foe(to))),
            from: self.from.0,
            at: self.at.0,
            roads: named(&self.roads, |r| content.roads.names.name(r).to_owned()),
            hunt: self.hunt.to_dto(content),
            season: self.season.map(|season| season.id().to_owned()),
        }
    }

    fn from_dto(dto: ReportDto, load: &mut Loader<'_>) -> AwayReport {
        let mut report = AwayReport {
            credited: Steps(dto.credited),
            beyond_cap: Steps(dto.beyond_cap),
            rested_gained: Steps(dto.rested_gained),
            activity_at_start: dto.activity_at_start.and_then(|a| load.action(&a)),
            fighting_at_start: dto.fighting_at_start,
            foe_at_start: dto.foe_at_start.and_then(|c| load.creature(&c)),
            learned: dto.learned.and_then(|a| load.action(&a)),
            meal_over: dto.meal_over.map(Steps),
            completions: dto.completions,
            made: dto.made,
            deaths: dto.deaths,
            rests: dto.rests,
            coins: dto.coins,
            trail_steps: dto.trail_steps,
            from: Steps(dto.from),
            at: Steps(dto.at),
            ..AwayReport::default()
        };
        (report.stopped, report.went_back) = ended_from((dto.stopped, dto.went_back), load);
        for (name, m) in dto.skills {
            if let Some(id) = load.skill(&name) {
                // Of two skills that are one now, the higher.
                let row = report.skills.entry(id).or_default();
                *row = (*row).max((Pts(m.before), Pts(m.after)));
            }
        }
        let chars = dto.chars.into_iter();
        let chars = chars.map(|(name, m)| (name, (Pts(m.before), Pts(m.after))));
        report.chars = known(chars, |name| load.char(name));
        for c in dto.got {
            if let Some(k) = counted(&c, load) {
                let have = report.got.entry(k).or_default();
                have.0 = have.0.saturating_add(c.count);
                have.1 = have.1.saturating_add(c.ql_sum);
            }
        }
        for c in dto.used {
            if let Some(k) = counted(&c, load) {
                let have = report.used.entry(k).or_default();
                *have = have.saturating_add(c.count);
            }
        }
        let upgraded = dto.upgraded.into_iter();
        report.upgraded = upgraded.map(|(id, m)| (InstanceId(id), m.back())).collect();
        report.raised = known(moved_back(dto.raised), |name| load.project(name));
        let ran_out = dto.ran_out.into_iter().map(|(name, at)| (name, Steps(at)));
        report.ran_out = known(ran_out, |name| load.item(name));
        let restored = dto.restored.into_iter();
        report.restored = restored.map(|(id, ql)| (InstanceId(id), Ql(ql))).collect();
        let things = dto.things.into_iter();
        let things = things.filter_map(|(id, name)| Some((InstanceId(id), load.item(&name)?)));
        report.things = things.collect();
        for (name, tag) in dto.cant_restore {
            if let (Some(i), Some(tag)) = (load.item(&name), load.tag(&tag)) {
                report.cant_restore.insert(i, tag);
            }
        }
        for (name, n) in dto.eaten {
            if let Some(i) = load.item(&name) {
                let have = report.eaten.entry(i).or_default();
                *have = have.saturating_add(n);
            }
        }
        report.animals = dto.animals.into_iter().map(AnimalId).collect();
        report.coats = known(dto.coats, |name| load.content.species.names.get(name));
        let season = dto.season;
        report.season = season.and_then(|name| Season::ALL.into_iter().find(|s| s.id() == name));
        report.veins = known(dto.veins, |name| load.action(name));
        report.paid = known(dto.paid, |name| load.action(name));
        report.held = known(dto.held, |name| load.item(name));
        report.thrown_away = known(dto.thrown_away, |name| load.item(name));
        report.sold = known(dto.sold, |name| load.item(name));
        report.wares_used = dto.wares_used.iter().filter_map(|i| load.item(i)).collect();
        report.no_room = dto.no_room.iter().filter_map(|a| load.action(a)).collect();
        report.caskets = known(dto.caskets, |name| load.content.caskets.names.get(name));
        for (name, n) in dto.kills {
            if let Some(c) = load.creature(&name) {
                let have = report.kills.entry(c).or_default();
                *have = have.saturating_add(n);
            }
        }
        report.butchered = cuts_from(dto.butchered, load);
        report.pets = pets::came_from(dto.pets, load);
        report.roads = known(dto.roads, |name| load.road(name));
        report.hunt = hunt::Told::from_dto(dto.hunt, load);
        report.built = dto.built.iter().filter_map(|p| load.project(p)).collect();
        report.loads = known(dto.loads, |name| load.project(name));
        let went_out = dto.went_out.iter().filter_map(|p| load.project(p));
        report.went_out = went_out.collect();
        let waits = dto.waits.iter().filter_map(|p| load.project(p));
        report.waits = waits.collect();
        report.ran_dry = dto.ran_dry.iter().filter_map(|p| load.project(p)).collect();
        let both = |(a, b): (String, String)| Some((load.creature(&a)?, load.creature(&b)?));
        report.settled = dto.settled.and_then(both);
        let finds = dto.finds.iter();
        report.finds = finds.filter_map(|f| find_from(f, load)).collect();
        report.took_over = took_over_from(&dto.took_over, load);
        let rarities = report.rarities.iter_mut().zip(dto.rarities);
        rarities.for_each(|(have, n)| *have = n);
        report
    }
}

impl SavePart for Stats {
    type Dto = StatsDto;

    fn to_dto(&self, _content: &Content) -> StatsDto {
        StatsDto {
            completions: self.completions,
            got: self.got,
            made: self.made,
            kills: self.kills,
            deaths: self.deaths,
        }
    }

    fn from_dto(dto: StatsDto, _load: &mut Loader<'_>) -> Stats {
        Stats {
            completions: dto.completions,
            got: dto.got,
            made: dto.made,
            kills: dto.kills,
            deaths: dto.deaths,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::fixtures;

    #[test]
    fn qualities_come_back_and_nonsense_is_refused() {
        let ql = |at: u32| Ql(at * Ql::HUNDREDTH);
        let all: [&[(Ql, u64)]; 6] = [
            &[],
            &[(Ql(0), 1)],
            &[(ql(1), 1), (ql(2), 2), (ql(33), 33), (ql(34), 1)],
            &[(ql(2_000), 53)],
            &[(ql(10_000), u64::MAX)],
            &[(ql(31), 32), (ql(32), 34), (ql(9_999), 1_025)],
        ];
        for some in all {
            let text = qualities(some.iter().copied());
            assert_eq!(read_qualities(&text).as_deref(), Some(some), "{text}");
        }
        let every: Vec<_> = (0..=10_000).map(|at| (ql(at), at.into())).collect();
        let text = qualities(every[1..].iter().copied());
        assert_eq!(read_qualities(&text).as_deref(), Some(&every[1..]));
        // No such sign; a count of nothing, none, or said twice; a number cut short;
        // a quality twice, or past 100; more digits than it needs, or than there is
        // room for.
        for text in [
            "5 5",
            "é",
            "*3",
            "5*",
            "5*0",
            "5*1*1",
            "A",
            "50",
            "++++1",
            "W0",
            "5*----------------",
            "5*------------v",
        ] {
            assert_eq!(read_qualities(text), None, "{text}");
        }
    }

    #[test]
    fn units_come_back_and_nonsense_is_refused() {
        let stack = |puts: &[(u64, u32)]| {
            let mut stack = Stack::default();
            for &(n, ql) in puts {
                stack.put(n, Ql(ql));
            }
            stack
        };
        let all = [
            stack(&[]),
            stack(&[(1, 0)]),
            stack(&[(1, 500_000)]),
            stack(&[(3, 499_999), (1, 500_000), (70, 1_000_000)]),
            stack(&[(1_000_000_000, 123_456), (1, 123_457), (31, 987_654)]),
            Stack::of_lots(Lot::of(4, Ql(4_000)), &[], Ql(4_900)),
        ];
        assert_eq!(all[5].top(), Some(Ql(4_900)));
        for one in all {
            let text = lots(&one);
            let (read, top) = read_lots(&text).expect("it is ours");
            assert_eq!(Stack::of_lots(one.all(), &read, top), one, "{text}");
            // Cut anywhere it is refused, but where only the best is cut off.
            for at in 1..text.len() {
                let whole = text.get(at..=at) == Some("^");
                assert_eq!(read_lots(&text[..at]).is_some(), whole, "{text} to {at}");
            }
        }
        let one = |count, ql_sum| Some((vec![Lot { count, ql_sum }], Ql::ZERO));
        assert_eq!(read_lots("1500"), one(1, 50_000));
        assert_eq!(read_lots("15101"), one(2, 100_001));
        assert_eq!(read_lots("1A300"), one(1, 1_000_000));
        // No such sign; no lots, or more than there are; a number cut short, or that
        // isn't there; the best of none; something after it; more over a point than a
        // point, or over the average than there are units; a quality past 100; more
        // than there is room for.
        for text in [
            "1500 ",
            "é",
            "0",
            "25000",
            "----------v000",
            "15",
            "150W",
            "^5",
            "1500^",
            "1500^500",
            "15000",
            "150MU9",
            "15102",
            "1A301",
            "15------------v00",
            "15-----------v00",
        ] {
            assert_eq!(read_lots(text), None, "{text}");
        }
    }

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
            upkeep: 40,
            without: false,
            rare: vec![(Holding::Stack(StackKey::common(ItemId(0))), 2)],
        };
        let resting = Fight {
            between: timer,
            resting: true,
            beaten: 2,
            ..Fight::new(AreaId(0), None)
        };
        let all = [
            Activity::Idle,
            Activity::Working(work.clone()),
            Activity::Fighting(Box::new(Fight {
                swing: timer,
                foe: Some(crate::combat::Foe {
                    creature: CreatureId(0),
                    prefix: Some(crate::ids::PrefixId(0)),
                    wounds: Ql(12_345).into(),
                    swing: timer,
                }),
                between: Countdown::new(180),
                ..Fight::new(AreaId(0), Some(CreatureId(0)))
            })),
            Activity::Fighting(Box::new(resting.clone())),
            Activity::Dead { timer, fight: None },
            Activity::Dead {
                timer,
                fight: Some(Box::new(resting)),
            },
            Activity::Working(Work {
                until: Until::Count(4),
                step: None,
                ..work
            }),
        ];
        for a in all {
            let mut load = Loader::new(&content);
            let back = Activity::from_dto(a.to_dto(&content), &mut load);
            assert_eq!(back, a);
            assert!(!load.notes.stopped);
        }
    }

    #[test]
    fn every_stop_reason_round_trips_in_a_report() {
        let content = fixtures::tiny();
        let (Some((log, _)), Some(kind)) = (
            content.items.find("log_birch"),
            content
                .tool_kinds
                .get(content.tool_kinds.name(crate::ids::ToolKind(0))),
        ) else {
            panic!("no log_birch or tool kind");
        };
        let all = [
            StopReason::OutOfInputs(log),
            StopReason::NoTool(kind),
            StopReason::UntilMet,
            StopReason::BankFull,
            StopReason::Died,
            StopReason::Rule(Cow::Borrowed("stopped.requirement_lost")),
        ];
        for why in all {
            let report = AwayReport {
                stopped: Some((why, Steps(42))),
                rarities: [1, 2, 3],
                ..AwayReport::default()
            };
            let mut load = Loader::new(&content);
            assert_eq!(
                AwayReport::from_dto(report.to_dto(&content), &mut load),
                report
            );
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
                "(id:50,item:\"axe\",ql:1,rarity:\"common\",enchants:{},locked:false)",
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
