//! The combat page (architecture §10.5, §13.9; `docs/design/combat.md`):
//! the path of places ([`super::hunt`]), one of them with its creatures and
//! its great beast, and our own fight
//! panel: the character's wounds, weapon and way of fighting, what it eats,
//! the foe with its prefix and
//! wounds, both swings as bars, the wait for the next foe or the rest, the
//! time left while dead, the fight's loot, and Flee.
//!
//! A click on a place shows it; on its Any foe engages any of its creatures;
//! on a creature under it that one (`FightCmd::Engage`); on a style fights
//! that way; Flee stops the fight (`FightCmd::Flee`). Every one is a hit the
//! painter records (`PLACE`, `CREATURE`, `BUTTON`). What the pointer is over
//! in the list is told of in the foe's place ([`CombatView::preview`]), but not
//! while a fight runs: that place is the fight's then, whatever the pointer does.
//!
//! The world keeps no history of a fight, so the shell hands each frame's
//! events to [`note`], which keeps in [`LootLine`] the last kill's drops,
//! all the fight's, and its latest blows. Every number of a side (how
//! often it hits, how hard) is the rules' own [`swing::Swing`], and
//! [`threat_view`] turns what a kill costs (`combat::cost`) into a word on
//! each creature.

use std::collections::VecDeque;

use rules::combat::pace::Met;
use rules::combat::swing::{self, Swing};
pub use rules::combat::threat::Threat;
use rules::combat::threat::{standing, threat, trapped};
use rules::combat::{self, CombatEvent, FightCmd, FightMode, Foe, volley};
use rules::content::kinds::action::{ActionKind, Req};
use rules::content::kinds::creature::{CreatureDef, DmgKind};
use rules::content::kinds::item::TrapDef;
use rules::content::kinds::page::PageLayout;
use rules::hunt;
use rules::ids::{ActionId, AreaId, CreatureId, InstanceId, ItemId, PrefixId};
use rules::medicine::MedicineEvent;
use rules::mods::{Op, Target};
use rules::ranch::RanchEvent;
use rules::state::Activity;
use rules::units::{Mult, Ql, Wounds, apply_mults};
use rules::{AnimalId, Command, Event, Refusal, Sim};
use serde::Serialize;
use shuyi::assets::message::ToArg;
use shuyi::core::timer::Countdown;
use shuyi::ui::input::PointerInput;

use super::camps::{self, CampView};
use super::cards::item_of;
use super::gear_facts;
use super::hunt::{self as places, PlaceView};
use super::need::{self, NeedView, Want};
use super::ranch::{self, RanchUi};
use super::step_back::{self, StepBackView};
use super::traps::{self, CaughtView, TrapsView};
use super::{BarView, Place, action_name, item_name};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::{Intent, PageRef};
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::header::work_words;
use crate::view::{ButtonView, HoverRef, IconRef, TabView};

/// The `BUTTON` item of Flee.
pub const FLEE: u32 = 0;
/// The `BUTTON` item of what the character eats.
pub const FOOD: u32 = 1;
/// The `BUTTON` item of the first fighting style.
pub const STYLE: u32 = 2;
/// The `BUTTON` item of the character's picture: its Gear page.
pub const GEAR: u32 = 20;
/// The `BUTTON` item of the beast beside the character.
pub const BESIDE: u32 = 21;
/// The `BUTTON` item of the way to a creature that brings more skill.
pub const BETTER: u32 = 22;
/// The `BUTTON` item of the way to the tab that shows the fight.
pub const SHOW: u32 = 23;
/// The `BUTTON` item of the character's wounds, which only tells how fast they heal.
pub const HEALING: u32 = 27;
/// The `BUTTON` item of the word of the foe's condition, which only tells of
/// itself: no page has another so high.
pub const CONDITION: u32 = u32::MAX;
/// The same of the word for how the foe measures up, where a trap makes it that.
pub const THREAT: u32 = u32::MAX - 1;

/// The `CREATURE` item of the place at `row` of the path, slot `slot`: 0 for
/// any of its creatures, `n` for its `n`th creature (at most 255), its great
/// beast last.
pub fn target(row: usize, slot: usize) -> u32 {
    let row = u32::try_from(row).unwrap_or(u32::MAX >> 8);
    let slot = u32::try_from(slot.min(0xff)).unwrap_or(0xff);
    (row << 8) | slot
}

/// The place's row and slot of a `CREATURE` item ([`target`]).
pub fn untarget(item: u32) -> (usize, usize) {
    let part = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
    (part(item >> 8), part(item & 0xff))
}

/// The text key of a threat's word.
// check-text: not player text, text keys
const fn threat_key(threat: Threat) -> &'static str {
    match threat {
        Threat::Easy => "combat.threat.easy",
        Threat::Fair => "combat.threat.fair",
        Threat::Hard => "combat.threat.hard",
        Threat::Deadly => "combat.threat.deadly",
    }
}

/// A creature's threat and its word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ThreatView {
    /// The threat.
    pub level: Threat,
    /// Its word.
    pub word: String,
    /// The trap that makes it so, where the word is another without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trap: Option<LessView>,
}

/// A trap that makes a creature less of a threat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LessView {
    /// Its icon.
    pub icon: IconRef,
    /// How the creature measures up without it.
    pub without: String,
}

/// The Fighting an hour of play spent on a creature brings, told as every other
/// work tells its skill.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HourView {
    /// What it is (`Skill / hr`).
    pub label: String,
    /// It (`+0.41`).
    pub gain: String,
    /// It, in raw points.
    pub raw: u32,
    /// That it is low, for a creature the character has outgrown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low: Option<String>,
    /// That it is the best of its place, of those that aren't Deadly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best: Option<String>,
}

/// Where a fight brings more: a creature in words, and the row of its place on
/// the path, which a click shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BetterView {
    /// The creature and its place, with what they are.
    pub words: String,
    /// The place's row.
    pub row: u32,
}

/// The share of all there is to learn from a creature under which its gain is
/// called low, in ten-thousandths.
const LOW: Mult = Mult(4_000);

/// Whether the character has outgrown `creature` so far that its gain is low.
fn outgrown(sim: &Sim, creature: CreatureId) -> bool {
    swing::teaches(&sim.content, &sim.world, creature).0 < LOW
}

/// The skill an hour spent on `foes` brings, one after another; none with no
/// weapon.
pub fn hour_view(sim: &Sim, foes: &[Met], text: &Text<'_>, fmt: &Fmt) -> Option<HourView> {
    let hour = combat::pace::an_hour(sim, foes)?;
    let low = !foes.is_empty() && foes.iter().all(|&(c, ..)| outgrown(sim, c));
    Some(HourView {
        label: text.get("pages.label_gain"),
        gain: fmt.gain_short(i64::from(hour.0)),
        raw: hour.0,
        low: low.then(|| text.get("combat.low_gain")),
        best: None,
    })
}

/// The creature of the open places that brings the most skill an hour, of those
/// that aren't Deadly, with its row on the path. A great beast is left out: it is
/// there for a while only.
pub fn best_foe(sim: &Sim) -> Option<(usize, CreatureId)> {
    let content = &sim.content;
    let rows = places::path(sim).into_iter().enumerate();
    let open = rows.filter(|(_, area)| {
        let def = content.areas.get(*area);
        sim.first_unmet(&def.requires).is_none()
    });
    let foes = open.flat_map(|(row, area)| {
        let foes = content.areas.get(area).foes.iter();
        foes.filter(|&&(_, w)| w > 0).map(move |&(c, _)| (row, c))
    });
    let mut all: Vec<_> = foes
        .filter_map(|(row, c)| {
            let hour = combat::pace::an_hour(sim, &[(c, None, 1)])?;
            Some((hour, row, c))
        })
        .collect();
    all.sort_by_key(|&(hour, row, _)| std::cmp::Reverse((hour, row)));
    let fits = |c| trapped(sim, c, None).is_some_and(|t| t != Threat::Deadly);
    let best = all.into_iter().find(|&(.., c)| fits(c));
    best.map(|(_, row, c)| (row, c))
}

/// The way to [`best_foe`], told with the text `key`; none if it is `than`.
fn better(sim: &Sim, than: Option<CreatureId>, key: &str, text: &Text<'_>) -> Option<BetterView> {
    let (row, creature) = best_foe(sim).filter(|&(_, c)| Some(c) != than)?;
    let area = *places::path(sim).get(row)?;
    // check-text: not a data name, text keys
    let place = text.get(&format!("area.{}", sim.content.areas.get(area).id));
    let words = [
        ("name", &foe_name(sim, creature, text) as _),
        ("place", &place as _),
    ];
    Some(BetterView {
        words: text.ctx().text_with(key, &words),
        row: u32::try_from(row).ok()?,
    })
}

/// A number of a side of the fight and what it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FactView {
    /// What it is.
    pub label: String,
    /// It.
    pub value: String,
    /// What it counts, where that is something to get: a click goes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub need: Option<NeedView>,
    /// Whether it is good or bad for the player, where it is marked as such.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helps: Option<bool>,
}

/// A creature of an area.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FoeRow {
    /// Its id.
    pub id: String,
    /// Its dense id in the content, for the command.
    pub creature: u16,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// How often it comes, as a share of the area's (`45%`).
    pub share: String,
    /// What it leaves, in words (`Leaves Raw meat, Bone`).
    pub drops: String,
    /// How it measures up; none with no weapon to measure by.
    pub threat: Option<ThreatView>,
    /// The skill an hour of it brings.
    pub hour: Option<HourView>,
    /// The fight is for this creature alone.
    pub active: bool,
    /// It is a great beast, which is here now.
    pub beast: bool,
}

/// An area to fight in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AreaRow {
    /// Its id.
    pub id: String,
    /// Its dense id in the content, for the command.
    pub area: u16,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Why it can't be entered yet, if it can't.
    pub locked: Option<String>,
    /// The fight is in it.
    pub active: bool,
    /// The fight is in it, for any of its creatures.
    pub any: bool,
    /// Its creatures.
    pub foes: Vec<FoeRow>,
}

/// The weapon swung, or the shield held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WeaponView {
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its quality, as text.
    pub ql: String,
    /// Its quality's band ([`ql_band`]).
    pub band: u8,
    /// Its rarity: 0 common to 3 fabled.
    pub rarity: u8,
}

/// The character's side of the panel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct YouView {
    /// Its heading.
    pub title: String,
    /// The wounds, in ten-thousandths of a point.
    pub wounds: u32,
    /// The wounds that kill.
    pub of: u32,
    /// The wounds at which the character flees.
    pub flee_at: u32,
    /// The wounds up to which they heal at one pace, the fastest first.
    pub bands: Vec<u32>,
    /// That in words.
    pub healing: String,
    /// The choice of those.
    pub step_back: StepBackView,
    /// The wounds as text.
    pub wounds_text: String,
    /// The weapon swung, if there is one.
    pub weapon: Option<WeaponView>,
    /// Why there is none.
    pub no_weapon: String,
    /// One, and where it is had, while there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arms: Option<NeedView>,
    /// The shield it blocks with, if there is one.
    pub shield: Option<WeaponView>,
    /// Its picture's id, by what it holds ([`figure`]).
    pub figure: String,
    /// The Gear page, once it shows: a click on the picture goes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gear: Option<String>,
    /// How often it hits the foe standing and how hard, its swing's
    /// length, and how often it blocks.
    pub facts: Vec<FactView>,
    /// The character's swing, while a foe stands.
    pub swing: Option<BarView>,
    /// The ways to fight, the one it fights lit; none where there is one.
    pub styles: Vec<ButtonView>,
    /// What it eats.
    pub food: FoodView,
    /// The trap set for the foes that come.
    pub traps: Option<TrapsView>,
    /// The beast that fights beside it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<BesideView>,
}

/// The beast beside the character, as the fight shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BesideView {
    /// Its name.
    pub name: String,
    /// Its kind's icon.
    pub icon: IconRef,
    /// Who it is and how it strikes, in words.
    pub words: String,
    /// Which it is, for a click.
    #[serde(skip)]
    pub id: AnimalId,
}

/// What the character eats in a fight.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FoodView {
    /// The food's icon, if there is one.
    pub icon: Option<IconRef>,
    /// What it is on, or eats next, or that nothing is picked.
    pub words: String,
    /// How many of the next one are left.
    pub left: Option<String>,
    /// Where food is had, while there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
}

/// The foe standing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FoeView {
    /// Its creature's id.
    pub id: String,
    /// Its prefix's id, if it came with one.
    pub prefix: Option<String>,
    /// The prefix's word.
    pub prefix_word: Option<String>,
    /// What the prefix changes, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix_about: Option<String>,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its wounds, in ten-thousandths of a point.
    pub wounds: u32,
    /// The wounds that kill it.
    pub of: u32,
    /// Its wounds as text.
    pub wounds_text: String,
    /// Its swing; none for one that isn't there.
    pub swing: Option<BarView>,
    /// How its creature measures up.
    pub threat: Option<ThreatView>,
    /// The skill an hour of it brings.
    pub hour: Option<HourView>,
    /// Where a fight brings more, if its gain is low.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub better: Option<BetterView>,
    /// How often it hits the character and how hard, its swing's
    /// length, and what it hits with, is weak to and resists.
    pub facts: Vec<FactView>,
    /// What the weapon held does to it, if its kind is one it is weak to or resists.
    pub yours: Option<FactView>,
    /// The trap it is in.
    pub caught: Option<CaughtView>,
    /// What it leaves, for one that isn't there.
    pub drops: Option<String>,
}

/// The foe that fell last, while the next one comes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FallenView {
    /// Its creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
}

/// The great beast fought, while the character rests or it is on its way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AwaitedView {
    /// Its creature's id.
    pub id: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its wounds, in ten-thousandths of a point.
    pub wounds: u32,
    /// The wounds that kill it.
    pub of: u32,
    /// Its wounds as text.
    pub wounds_text: String,
}

/// The one place a fight is shown in, told where it isn't.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ElsewhereView {
    /// The creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// That it is fought, and on which tab.
    pub words: String,
    /// Goes there.
    pub button: ButtonView,
}

/// The fight, while there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FightView {
    /// The area's name.
    pub area: String,
    /// The foe standing.
    pub foe: Option<FoeView>,
    /// The foe that fell last, while none stands.
    pub fallen: Option<FallenView>,
    /// The wait for the next foe, while none stands.
    pub next: Option<BarView>,
    /// The wait's words.
    pub next_text: String,
    /// The great beast it is with, while it doesn't stand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awaited: Option<AwaitedView>,
    /// The character rests, while it does.
    pub rest: Option<RestView>,
    /// What was butchered in this fight and what waits, in words; none before
    /// the first corpse.
    pub butchered: Option<String>,
    /// The corpse it is cutting, in words.
    pub cutting: Option<String>,
}

/// The character's rest from a fight.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RestView {
    /// Its heading.
    pub title: String,
    /// How it goes on.
    pub words: String,
    /// The wounds healed of those to heal, and the time left.
    pub bar: BarView,
}

/// What a line of the combat log tells of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum BlowKind {
    /// A blow, or one that missed.
    #[default]
    Blow,
    /// Something from the medicine bag, used by the character.
    Cure,
    /// A strike of the beast beside the character.
    Beast,
    /// What a trap did to the foe that walked into it.
    Trap,
}

/// One of the fight's latest blows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BlowView {
    /// What it is.
    pub kind: BlowKind,
    /// The character's, not the foe's.
    pub mine: bool,
    /// It hit.
    pub hit: bool,
    /// It hit hard.
    pub crit: bool,
    /// The wounds it dealt, in ten-thousandths of a point.
    pub wounds: u32,
    /// Its short words, over who it was swung at (`4.18`, `miss`).
    pub mark: String,
    /// What happened, in a sentence.
    pub words: String,
    /// The ticks since.
    pub age: u32,
}

/// An item the fight brought in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SpoilView {
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// How many, over the whole fight.
    pub count: String,
    /// How many the last kill added (`+2`), if it did.
    pub gained: Option<String>,
    /// The ticks since it last grew.
    pub age: u32,
}

/// What the fight brought in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SpoilsView {
    /// Its heading.
    pub title: String,
    /// Everything since the fight began, in the order it first came.
    pub items: Vec<SpoilView>,
    /// Nothing has yet: what will be here.
    pub empty: String,
}

/// The combat page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CombatView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// Every place, from the first to the last.
    pub path: Vec<PlaceView>,
    /// The place in the path of the one shown.
    pub row: usize,
    /// The place shown.
    pub place: AreaRow,
    /// The goblin camp there is, and the chests held.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camp: Option<CampView>,
    /// The fight there is, where another tab has it: this one shows no part of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<ElsewhereView>,
    /// Where the great beasts are, for a click on the one in the place shown.
    #[serde(skip)]
    pub beasts: Option<Place>,
    /// What a click on a place's button fights: any of its creatures.
    pub any: String,
    /// What the creatures' shares are.
    pub share_label: String,
    /// What the character goes back to if it has to give the fight up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// How a fight goes, a line each with its icon: shown until the first.
    pub tips: Vec<(IconRef, String)>,
    /// What the wounds' bars measure.
    pub wounds_label: String,
    /// What the swings' bars measure.
    pub swing_label: String,
    /// What a fallen foe is.
    pub slain: String,
    /// The character.
    pub you: YouView,
    /// The fight.
    pub fight: Option<FightView>,
    /// The creature of the list the pointer is over, while no fight runs.
    pub preview: Option<FoeView>,
    /// While dead: the time until the character is back.
    pub dead: Option<BarView>,
    /// Dead's words.
    pub dead_text: String,
    /// Whether a fight can begin: not dead, and armed.
    pub able: bool,
    /// Nothing is fought: what to do.
    pub idle: String,
    /// The creature that brings the most skill an hour, while nothing is fought.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most: Option<BetterView>,
    /// Flee: pressable while fighting, and while dead to stay out of it.
    pub flee: ButtonView,
    /// What the whole fight brought in.
    pub spoils: SpoilsView,
    /// The latest blows, newest first.
    pub blows: Vec<BlowView>,
    /// The blows' heading.
    pub blows_title: String,
    /// The kills so far, as text.
    pub kills: String,
}

/// The blows [`LootLine`] keeps.
pub const BLOWS: usize = 8;

/// A blow, as [`LootLine`] keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    /// The character's, not the foe's.
    pub mine: bool,
    /// Whether it was an arrow.
    pub shot: bool,
    /// What it did.
    pub blow: swing::Blow,
    /// The world's time when it was seen, in steps.
    pub at: u64,
    /// The dressing, salve or tonic the character used, where it is no blow
    /// at all: `blow.damage` is then the wounds it took away.
    pub cure: Option<ItemId>,
    /// The trap the foe walked into, and what it does: no blow of anybody's.
    pub trap: Option<(ItemId, TrapDef)>,
    /// The beast that struck, if it was the one beside the character: another
    /// may go along by the time this is read.
    pub beast: Option<AnimalId>,
    /// What the foe's role did beside it.
    pub role: RoleDid,
}

/// What a foe's role did as it swung.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoleDid {
    /// The wounds a healer behind it took off it.
    pub mended: Ql,
    /// Whether it stunned the character.
    pub stuns: bool,
}

/// An item of the fight's spoils, as [`LootLine`] keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spoil {
    /// The item.
    pub item: ItemId,
    /// How many, over the fight.
    pub count: u64,
    /// How many its last kill added.
    pub gained: u64,
    /// When that was, in steps.
    pub at: u64,
}

/// What the page remembers of the fight, kept by the shell from the
/// events: the last kill and what it dropped, everything dropped since the
/// fight began, and the latest blows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootLine {
    /// The creature killed.
    pub creature: Option<CreatureId>,
    /// Its prefix.
    pub prefix: Option<PrefixId>,
    /// What came into the bank: the item, how many and their quality.
    pub items: Vec<(ItemId, u64, Ql)>,
    /// Everything since the fight began, in the order it first came.
    pub spoils: Vec<Spoil>,
    /// The latest blows, newest first, [`BLOWS`] at most.
    pub blows: VecDeque<Blow>,
    /// The last corpse cut in the fight, and when that was seen, in steps.
    pub cut: Option<(ActionId, u64)>,
    /// Drops after the kill are still coming.
    open: bool,
    /// The fight is over: the next foe begins another.
    over: bool,
}

impl LootLine {
    /// Adds a drop of the last kill, seen at `now`.
    fn drop(&mut self, item: ItemId, count: u64, ql: Ql, now: u64) {
        // Two stacks of one item in one kill are one gain.
        let again = self.items.iter().any(|&(i, ..)| i == item);
        self.items.push((item, count, ql));
        match self.spoils.iter_mut().find(|s| s.item == item) {
            Some(s) => {
                s.count = s.count.saturating_add(count);
                s.gained = if again {
                    s.gained.saturating_add(count)
                } else {
                    count
                };
                s.at = now;
            }
            None => self.spoils.push(Spoil {
                item,
                count,
                gained: count,
                at: now,
            }),
        }
    }

    /// Takes `count` corpses out again: they were cut up for what follows.
    fn cut(&mut self, corpse: ItemId, count: u64) {
        self.items.retain(|&(item, ..)| item != corpse);
        if let Some(s) = self.spoils.iter_mut().find(|s| s.item == corpse) {
            s.count = s.count.saturating_sub(count);
        }
        self.spoils.retain(|s| s.count > 0);
    }

    /// Adds a blow seen at `now`.
    fn blow(&mut self, mine: bool, blow: swing::Blow, now: u64) {
        // cut: the latest blows; the log has the fight.
        self.blows.truncate(BLOWS - 1);
        self.blows.push_front(Blow {
            mine,
            shot: false,
            blow,
            at: now,
            cure: None,
            trap: None,
            beast: None,
            role: RoleDid::default(),
        });
    }

    /// Notes what a foe's role did as it swung, with the blow just seen.
    fn role(&mut self, event: &CombatEvent) {
        match (self.blows.front_mut(), event) {
            (Some(blow), CombatEvent::Mended { by }) => blow.role.mended = *by,
            (Some(blow), CombatEvent::Stunned { .. }) => blow.role.stuns = true,
            _ => {}
        }
    }

    /// Adds what the trap `item` did to the foe that walked into it, seen at `now`.
    fn trap(&mut self, item: ItemId, does: TrapDef, now: u64) {
        let wounds = match does {
            TrapDef::Wounds(by) => by,
            _ => Ql::ZERO,
        };
        let blow = (wounds > Ql::ZERO, false, false, wounds);
        self.blow(true, blow_of(blow), now);
        if let Some(line) = self.blows.front_mut() {
            line.trap = Some((item, does));
        }
    }

    /// Adds a cure the character used, seen at `now`, which took `heals`
    /// away.
    fn cure(&mut self, item: ItemId, heals: Ql, now: u64) {
        let blow = swing::Blow {
            hit: false,
            crit: false,
            blocked: false,
            damage: heals,
        };
        self.blow(true, blow, now);
        if let Some(line) = self.blows.front_mut() {
            line.cure = Some(item);
        }
    }
}

/// A side's blow, of whether it hit, was critical and was blocked, and its
/// wounds.
const fn blow_of((hit, crit, blocked, damage): (bool, bool, bool, Ql)) -> swing::Blow {
    swing::Blow {
        hit,
        crit,
        blocked,
        damage,
    }
}

/// Notes `events` in `line`: a kill starts a new line, the drops right
/// after it join it, and anything else in a fight closes it. A corpse cut in
/// the fight gives its place to what came of it. A kill's
/// drops come in the same `events` as the kill, so the end of them closes
/// it too: what is bought or gathered later never reads as loot. The first
/// foe after a fight ended starts the spoils and the blows afresh.
pub fn note(line: &mut LootLine, sim: &Sim, events: &[Event]) {
    let now = sim.world.now.0;
    let corpse = sim.content.tags.get(rules::content::pantry::CORPSE);
    let is_corpse = |item: ItemId| {
        let tags = &sim.content.items.get(item).tags;
        corpse.is_some_and(|tag| tags.contains(&tag))
    };
    let fights = fight_of(&sim.world.activity).is_some();
    for event in events {
        match event {
            Event::Used { key, count } if fights && is_corpse(key.item) => {
                line.cut(key.item, *count);
                line.open = true;
            }
            Event::Completed { action, .. }
                if fights && sim.content.actions.get(*action).kind == ActionKind::Butcher =>
            {
                line.cut = Some((*action, now));
            }
            Event::Combat(CombatEvent::Killed { creature, prefix }) => {
                line.creature = Some(*creature);
                line.prefix = *prefix;
                line.items.clear();
                line.open = true;
            }
            Event::Got { key, count, ql } if line.open => line.drop(key.item, *count, *ql, now),
            Event::Made { item, ql, .. } if line.open => {
                if sim.content.items.get(*item).stack {
                    continue;
                }
                line.drop(*item, 1, *ql, now);
            }
            // They come between a kill's drops.
            Event::Combat(CombatEvent::BeastBeaten { .. }) => {}
            Event::Medicine(MedicineEvent::Used { item, heals, .. }) => {
                // One used out of a fight is no part of it.
                if fight_of(&sim.world.activity).is_some() {
                    line.cure(*item, *heals, now);
                }
            }
            Event::Ranch(RanchEvent::Struck { hit, damage }) => {
                line.open = false;
                let blow = swing::Blow {
                    hit: *hit,
                    crit: false,
                    blocked: false,
                    damage: *damage,
                };
                line.blow(true, blow, now);
                if let Some(b) = line.blows.front_mut() {
                    b.beast = sim.world.ranch.beside;
                }
            }
            Event::Combat(other) => {
                line.open = false;
                match *other {
                    CombatEvent::Swung {
                        hit,
                        crit,
                        blocked,
                        damage,
                    } => {
                        let blow = (hit, crit, blocked, damage);
                        line.blow(true, blow_of(blow), now);
                    }
                    CombatEvent::Shot { hit, crit, damage } => {
                        let blow = swing::Blow {
                            hit,
                            crit,
                            blocked: false,
                            damage,
                        };
                        line.blow(true, blow, now);
                        if let Some(b) = line.blows.front_mut() {
                            b.shot = true;
                        }
                    }
                    CombatEvent::Struck {
                        hit,
                        crit,
                        blocked,
                        damage,
                    } => {
                        let blow = (hit, crit, blocked, damage);
                        line.blow(false, blow_of(blow), now);
                    }
                    CombatEvent::Trapped { item, does } => line.trap(item, does, now),
                    CombatEvent::Spawned { .. } if line.over => *line = LootLine::default(),
                    _ => line.role(other),
                }
            }
            _ => {}
        }
    }
    line.open = false;
    line.over |= fight_of(&sim.world.activity).is_none();
}

/// The name of creature `creature`.
pub fn foe_name(sim: &Sim, creature: CreatureId, text: &Text<'_>) -> String {
    let id = &sim.content.creatures.get(creature).id;
    text.get(&format!("creature.{id}"))
}

/// The word of prefix `prefix`, if there is one.
fn prefix_word(sim: &Sim, prefix: Option<PrefixId>, text: &Text<'_>) -> Option<String> {
    let id = &sim.content.prefixes.get(prefix?).id;
    Some(text.get(&format!("prefix.{id}")))
}

/// What prefix `prefix` changes on a creature, in words, by its own numbers:
/// `Frenzied: attacks 20% faster, 10% less defense`.
fn prefix_about(sim: &Sim, prefix: Option<PrefixId>, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let name = prefix_word(sim, prefix, text)?;
    let def = sim.content.prefixes.get(prefix?);
    let health = i64::from(def.health.0) - i64::from(Mult::SCALE);
    // check-text: not player text, text keys
    let mut all = vec![(
        health,
        ["combat.prefix.less_health", "combat.prefix.more_health"],
    )];
    for (target, op) in super::gear_facts::sum(def.mods.iter().map(|m| (m, 1))) {
        // check-text: not player text, text keys
        let keys = match target {
            Target::Damage => ["combat.prefix.less_damage", "combat.prefix.more_damage"],
            Target::Defense => ["combat.prefix.less_defense", "combat.prefix.more_defense"],
            Target::Accuracy => ["combat.prefix.less_aim", "combat.prefix.more_aim"],
            Target::SwingSpeed => ["combat.prefix.faster", "combat.prefix.slower"],
            _ => continue,
        };
        if let Op::Pct(by) = op {
            all.push((by.into(), keys));
        }
    }
    let word = |(by, [less, more]): (i64, [&str; 2])| {
        let percent = gear_facts::percent(by, fmt);
        let key = if by < 0 { less } else { more };
        text.ctx().text_with(key, &[("by", &percent)])
    };
    let mut words: Vec<String> = all
        .into_iter()
        .filter(|(by, _)| *by != 0)
        .map(word)
        .collect();
    if def.rolls > 1 {
        words.push(text.get("combat.prefix.rolls"));
    }
    let what = words.join(&text.get("combat.drop_sep"));
    let words = [("name", &name as _), ("what", &what as _)];
    Some(text.ctx().text_with("combat.prefix.about", &words))
}

/// Why `req` isn't met, as text.
pub fn req_text(sim: &Sim, req: &Req, text: &Text<'_>, fmt: &Fmt) -> String {
    let content = &sim.content;
    let ctx = text.ctx();
    match req {
        Req::Skill(skill, level) => {
            let name = text.get(&format!("skill.{}", content.skills.get(*skill).id));
            let level = fmt.skill_parts(i64::from(level.0)).0;
            ctx.text_with("locked.skill", &[("skill", &name), ("level", &level)])
        }
        Req::Item(item) => {
            let name = super::item_in_line(content, *item, text);
            ctx.text_with("locked.item", &[("item", &name)])
        }
        Req::Station(_) | Req::Track(..) | Req::Upgrade(_) => text.get("locked.other"),
    }
}

/// The words of a refused `Engage`.
fn why_text(sim: &Sim, refusal: &Refusal, text: &Text<'_>, fmt: &Fmt) -> String {
    match refusal {
        Refusal::Locked(req) => req_text(sim, req, text, fmt),
        Refusal::Rule(key) => text.get(key),
        _ => text.get("locked.other"),
    }
}

/// The fight `activity` is, if it is one.
pub fn fight_of(activity: &Activity) -> Option<&combat::Fight> {
    match activity {
        Activity::Fighting(fight) => Some(fight),
        _ => None,
    }
}

/// Wounds of `of` as text (`12.50 / 100.00`).
fn wounds_text(wounds: Wounds, of: Wounds, text: &Text<'_>, fmt: &Fmt) -> String {
    text.ctx().text_with(
        "combat.wounds",
        &[("wounds", &fmt.ql(wounds.0)), ("of", &fmt.ql(of.0))],
    )
}

/// The least and most wounds a hit of `swing` deals, crits aside.
fn damage(swing: &Swing) -> (u64, u64) {
    let of = |ql: Ql| apply_mults(u64::from(ql.0), &swing.mults);
    (of(swing.damage.0), of(swing.damage.1))
}

/// How `creature` with `prefix` measures up to the character as it is now, and
/// its word: the wounds it is expected to deal while it is being killed,
/// against the flee line, in the trap that is set for it. None with no weapon.
pub fn threat_view(
    sim: &Sim,
    creature: CreatureId,
    prefix: Option<PrefixId>,
    text: &Text<'_>,
) -> Option<ThreatView> {
    let trap = sim.world.hunt.traps.item;
    let level = trapped(sim, creature, prefix)?;
    Some(rated(sim, (creature, prefix), (level, trap), text))
}

/// `level` in words, and what the creature is without `trap` where that is another.
fn rated(
    sim: &Sim,
    (creature, prefix): (CreatureId, Option<PrefixId>),
    (level, trap): (Threat, Option<ItemId>),
    text: &Text<'_>,
) -> ThreatView {
    let word = |level| text.get(threat_key(level));
    let less = |trap| {
        let bare = threat(sim, creature, prefix).filter(|&bare| bare != level)?;
        let words = [("threat", &word(bare) as _)];
        Some(LessView {
            icon: IconRef::new(sim.content.items.get(trap).icon.clone()),
            without: text.ctx().text_with("trap.without", &words),
        })
    };
    ThreatView {
        level,
        word: word(level),
        trap: trap.and_then(less),
    }
}

/// The fact labelled by the text key `key`.
pub fn fact(key: &str, value: String, text: &Text<'_>) -> FactView {
    FactView {
        label: text.get(key),
        value,
        ..FactView::default()
    }
}

/// The wounds from `least` to `most`, in words.
pub fn range((least, most): (u64, u64), text: &Text<'_>, fmt: &Fmt) -> String {
    // To a tenth, and whole from ten on: a range is read at a glance.
    let whole = most >= u64::from(10 * Ql::SCALE);
    let tenth = |n: u64| {
        if whole {
            let n = (n + u64::from(Ql::SCALE / 2)) / u64::from(Ql::SCALE);
            return fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
        }
        let mut text = fmt.ql(u32::try_from(n).unwrap_or(u32::MAX));
        text.pop();
        text
    };
    let (least, most) = (tenth(least), tenth(most));
    text.ctx()
        .text_with("combat.range", &[("least", &least), ("most", &most)])
}

/// How often `swing` hits, how hard, and how long it takes.
fn swing_facts(swing: &Swing, text: &Text<'_>, fmt: &Fmt) -> Vec<FactView> {
    let range = range(damage(swing), text, fmt);
    vec![
        fact("combat.fact.hits", fmt.chance(swing.hit.0), text),
        fact("combat.fact.deals", range, text),
        fact(
            "combat.fact.speed",
            fmt.duration_steps(u64::from(swing.steps)),
            text,
        ),
    ]
}

/// The kinds of damage a weapon does: what a creature takes less or more of
/// is told for these alone.
const DEALT: [DmgKind; 3] = [DmgKind::Crush, DmgKind::Slash, DmgKind::Pierce];

/// The kind of damage `def` deals, how much more or less it takes of each kind a
/// weapon deals, and under the kind of the weapon held what that one does.
/// `short` is for a fighter's narrow column: its own kind is left to the caller, the
/// kinds stand under a heading each sort, and the weapon held comes last. Else each line
/// says whose damage it is of and against what. The words and the shares are the same in
/// both.
// check-text: not a data name, text keys
pub fn kind_facts(
    sim: &Sim,
    def: &CreatureDef,
    short: bool,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<FactView> {
    let kind = text.get(gear_facts::kind_key(def.kind));
    let mut facts = Vec::new();
    if !short {
        facts.push(fact("combat.fact.its_kind", kind, text));
    }
    let changed = |by: i64| {
        let share = gear_facts::share(by, fmt);
        let share = format!("{}{share}", if by < 0 { '-' } else { '+' });
        if short {
            return share;
        }
        let words = [("share", &share as _)];
        text.ctx().text_with("combat.fact.damage_by", &words)
    };
    let of_kind = |key: &str, kind| {
        let word = text.get(gear_facts::kind_key(kind));
        text.ctx().text_with(key, &[("kind", &word)])
    };
    let held = held_kind(sim);
    let (mut under, mut yours) = (0, None);
    // What it is weak to comes first.
    let weak = DEALT.iter().map(|&kind| (kind, &def.more, 1));
    let resists = DEALT.iter().map(|&kind| (kind, &def.armour, -1));
    for (kind, shares, sign) in weak.chain(resists) {
        let Some(by) = shares.get(&kind).filter(|by| by.0 > 0) else {
            continue;
        };
        if short && std::mem::replace(&mut under, sign) != sign {
            let heading = if sign > 0 {
                "combat.fact.weakness"
            } else {
                "combat.fact.resistance"
            };
            facts.push(fact(heading, String::new(), text));
        }
        let label = if short {
            text.get(gear_facts::kind_key(kind))
        } else {
            let key = if sign > 0 {
                "combat.fact.weak"
            } else {
                "combat.fact.resists"
            };
            of_kind(key, kind)
        };
        facts.push(FactView {
            label,
            value: changed(sign * i64::from(by.0)),
            ..FactView::default()
        });
        if held != Some(kind) {
            continue;
        }
        let lands = swing::lands(&sim.content, &sim.world, def, kind);
        let by = i64::from(lands.0) - i64::from(Mult::SCALE);
        if by == 0 {
            continue;
        }
        let own = |label| FactView {
            label,
            value: changed(by),
            helps: Some(by > 0),
            ..FactView::default()
        };
        if short {
            yours = Some(own(text.get("combat.fact.yours")));
        } else {
            facts.push(own(of_kind("combat.fact.your_weapon", kind)));
        }
    }
    facts.extend(yours);
    facts
}

/// The kind of damage the weapon held deals.
fn held_kind(sim: &Sim) -> Option<DmgKind> {
    let (held, _) = combat::weapon(&sim.content, &sim.world)?;
    let item = sim.world.bank.instances.get(&held)?.item;
    let item = sim.content.items.get(item);
    let weapon = item.equip.as_ref()?.weapon.as_ref()?;
    Some(weapon.kind)
}

/// The place `area`, the creature or the whole of it that is fought marked.
fn area_row(sim: &Sim, area: AreaId, text: &Text<'_>, fmt: &Fmt) -> AreaRow {
    let content = &sim.content;
    let def = content.areas.get(area);
    let in_area = fight_of(&sim.world.activity).filter(|f| f.area == area);
    let weight: u64 = def.foes.iter().map(|&(_, w)| u64::from(w)).sum();
    let row = |creature: CreatureId, share: String, beast: bool| {
        let c = content.creatures.get(creature);
        FoeRow {
            id: c.id.clone(),
            creature: creature.0,
            name: foe_name(sim, creature, text),
            icon: IconRef::new(c.icon.clone()).with_book(Some(Entry::Creature(creature))),
            share,
            drops: drops_text(sim, creature, text),
            threat: threat_view(sim, creature, None, text),
            hour: hour_view(sim, &[(creature, None, 1)], text, fmt),
            active: in_area.is_some_and(|f| f.pick == Some(creature)),
            beast,
        }
    };
    let foes = def.foes.iter().filter(|&&(_, w)| w > 0);
    let foes = foes.map(|&(c, w)| row(c, share_text(w, weight, fmt), false));
    let mut foes: Vec<FoeRow> = foes.collect();
    mark_best(&mut foes, text);
    let here = sim.world.hunt.uniques.here.filter(|h| h.area == area);
    let beast = here.map(|h| row(h.creature, text.get("combat.beast.word"), true));
    AreaRow {
        id: def.id.clone(),
        area: area.0,
        name: text.get(&format!("area.{}", def.id)),
        icon: IconRef::new(def.icon.clone()).with_book(Some(Entry::Area(area))),
        locked: sim
            .first_unmet(&def.requires)
            .map(|req| req_text(sim, req, text, fmt)),
        active: in_area.is_some(),
        any: in_area.is_some_and(|f| f.pick.is_none()),
        foes: foes.into_iter().chain(beast).collect(),
    }
}

/// Marks the one of `foes` that brings the most skill an hour, of those that
/// aren't Deadly; one alone needs no mark, nor does a low gain.
fn mark_best(foes: &mut [FoeRow], text: &Text<'_>) {
    if foes.len() < 2 {
        return;
    }
    let fits = |foe: &&mut FoeRow| {
        let threat = foe.threat.as_ref();
        threat.is_some_and(|t| t.level != Threat::Deadly)
    };
    let hours = foes.iter_mut().filter(fits).filter_map(|f| f.hour.as_mut());
    let best = hours.max_by_key(|hour| hour.raw);
    if let Some(best) = best.filter(|hour| hour.low.is_none()) {
        best.best = Some(text.get("combat.best_gain"));
    }
}

/// Whether the fight a dead character goes back to is the answer to a click on
/// `creature` in `area`: its foe, or one that may come.
fn goes_back_to(sim: &Sim, area: AreaId, creature: CreatureId) -> bool {
    let Activity::Dead {
        fight: Some(fight), ..
    } = &sim.world.activity
    else {
        return false;
    };
    let foe = fight.foe.as_ref().map(|foe| foe.creature);
    foe == Some(creature) || (fight.area == area && fight.pick.is_none_or(|pick| pick == creature))
}

/// The creature of `place`, at `row` of the path, the pointer is `over`. None while a
/// fight runs, its rests and waits among it: the panel shows that fight alone, with the
/// foe's own wounds, wherever the pointer rests.
fn preview(
    sim: &Sim,
    (row, place): (usize, &AreaRow),
    over: Option<HoverRef>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<FoeView> {
    if matches!(sim.world.activity, Activity::Fighting(_)) {
        return None;
    }
    let over = over.filter(|h| h.widget == widget::CREATURE.0)?;
    let (at, slot) = untarget(over.item);
    let foe = place.foes.get(slot.checked_sub(1)?);
    let creature = CreatureId(foe.filter(|_| at == row)?.creature);
    // The one fought is shown whole on its own tab.
    if places::bout(sim).is_some_and(|here| here.creature == creature)
        || goes_back_to(sim, AreaId(place.area), creature)
    {
        return None;
    }
    let foe = Foe {
        creature,
        prefix: None,
        wounds: if hunt::is_beast(&sim.content, AreaId(place.area), creature) {
            hunt::wounds(&sim.content, &sim.world, creature)
        } else {
            Wounds::ZERO
        },
        swing: Countdown::new(1),
    };
    Some(FoeView {
        swing: None,
        drops: Some(drops_text(sim, creature, text)),
        ..foe_view(sim, &foe, text, fmt)
    })
}

/// How often and how hard `foe` hits, and what it does and takes.
fn foe_facts(sim: &Sim, foe: &Foe, text: &Text<'_>, fmt: &Fmt) -> Vec<FactView> {
    let content = &sim.content;
    let def = content.creatures.get(foe.creature);
    let own = swing::foe(content, &sim.world, foe);
    // Its bar says how long a swing takes.
    let mut facts = vec![fact("combat.fact.hits", fmt.chance(own.hit.0), text)];
    if def.block > rules::Chance::ZERO {
        let blocks = fmt.chance(def.block.0);
        facts.push(fact("combat.fact.blocks", blocks, text));
    }
    facts.push(fact("combat.fact.its_damage", String::new(), text));
    facts.push(FactView {
        label: text.get(gear_facts::kind_key(def.kind)),
        value: range(damage(&own), text, fmt),
        ..FactView::default()
    });
    facts.extend(kind_facts(sim, def, true, text, fmt));
    facts
}

/// The same of an unhurt `creature`, for its page of the Almanac, where the
/// player's own numbers aren't beside its: what it is weak to first.
pub fn creature_facts(
    sim: &Sim,
    creature: CreatureId,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<FactView> {
    let foe = Foe {
        creature,
        prefix: None,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let def = sim.content.creatures.get(creature);
    let own = swing::foe(&sim.content, &sim.world, &foe);
    let mut facts = kind_facts(sim, def, false, text, fmt);
    // Its own kind goes after what it takes.
    facts.rotate_left(1);
    let harm = range(damage(&own), text, fmt);
    let at = facts.len() - 1;
    facts.insert(at, fact("combat.fact.its_damage", harm, text));
    facts.push(fact("combat.fact.its_hits", fmt.chance(own.hit.0), text));
    if def.block > rules::Chance::ZERO {
        let blocks = fmt.chance(def.block.0);
        facts.push(fact("combat.fact.its_blocks", blocks, text));
    }
    facts
}

/// The view of `foe`.
fn foe_view(sim: &Sim, foe: &Foe, text: &Text<'_>, fmt: &Fmt) -> FoeView {
    let content = &sim.content;
    let def = content.creatures.get(foe.creature);
    let health = combat::health(content, foe);
    let mut facts = foe_facts(sim, foe, text, fmt);
    let yours = facts.pop_if(|fact| fact.helps.is_some());
    FoeView {
        id: def.id.clone(),
        prefix: foe.prefix.map(|p| content.prefixes.get(p).id.clone()),
        prefix_word: prefix_word(sim, foe.prefix, text),
        prefix_about: prefix_about(sim, foe.prefix, text, fmt),
        name: foe_name(sim, foe.creature, text),
        icon: IconRef::new(def.icon.clone()).with_book(Some(Entry::Creature(foe.creature))),
        wounds: foe.wounds.0,
        of: health.0,
        wounds_text: wounds_text(foe.wounds, health, text, fmt),
        swing: Some(BarView::of(foe.swing, fmt)),
        threat: threat_view(sim, foe.creature, foe.prefix, text),
        // A great beast is fought for more than its skill.
        better: (outgrown(sim, foe.creature)
            && hunt::uniques::home(content, foe.creature).is_none())
        .then(|| better(sim, Some(foe.creature), "combat.better", text))
        .flatten(),
        hour: hour_view(sim, &[(foe.creature, foe.prefix, 1)], text, fmt),
        facts,
        yours,
        caught: None,
        drops: None,
    }
}

/// What `creature` may leave, in words: what it always does first.
fn drops_text(sim: &Sim, creature: CreatureId, text: &Text<'_>) -> String {
    let content = &sim.content;
    let loot = content.loot.get(content.creatures.get(creature).loot);
    let mut items: Vec<ItemId> = Vec::new();
    for row in loot.always.iter().chain(&loot.entries) {
        if !items.contains(&row.item) {
            items.push(row.item);
        }
    }
    let names: Vec<String> = items
        .iter()
        .map(|&i| {
            text.get(&format!("item.{}", content.items.get(i).id))
                .to_lowercase()
        })
        .collect();
    let names = names.join(&text.get("combat.drop_sep"));
    text.ctx().text_with("combat.leaves", &[("drops", &names)])
}

/// How a fight goes, for who has fought none: the icon and the words of
/// each line.
// check-text: not player text, icon ids and text keys
fn tips(sim: &Sim, text: &Text<'_>) -> Vec<(IconRef, String)> {
    let at = combat::flee_at(&sim.content, &sim.world).0 / Ql::SCALE;
    [
        ("skill.fighting", "combat.tip.swings"),
        ("char.endurance", "combat.tip.flees"),
        ("item.pelt", "combat.tip.spoils"),
    ]
    .map(|(icon, key)| {
        let words = text.ctx().text_with(key, &[("n", &at)]);
        (IconRef::new(icon.to_owned()), words)
    })
    .into()
}

/// The weapon the character of `sim` swings.
pub fn weapon_view(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<WeaponView> {
    let held = combat::weapon(&sim.content, &sim.world)?;
    in_hand(sim, held, text, fmt)
}

/// The shield the character of `sim` blocks with.
pub fn shield_view(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<WeaponView> {
    let held = combat::shield(&sim.content, &sim.world)?;
    in_hand(sim, held, text, fmt)
}

/// The id of the picture of the character of `sim`: `you`, then the group
/// of its weapon's skill, then whether it holds a shield
/// (`you.swords.shield`). The skin shows an empty hand for what it has no
/// picture of.
// check-text: not player text, a portrait's id
pub fn figure(sim: &Sim) -> String {
    let content = &sim.content;
    let mut id = "you".to_owned();
    let weapon = combat::weapon(content, &sim.world).and_then(|(id, _)| {
        let item = sim.world.bank.instances.get(&id)?.item;
        let weapon = content.items.get(item).equip.as_ref()?.weapon.as_ref()?;
        Some(rules::gear::group(content, weapon.skill))
    });
    if let Some(group) = weapon {
        id = format!("{id}.{}", content.skills.get(group).id);
    }
    if combat::shield(content, &sim.world).is_some() {
        id += ".shield";
    }
    id
}

/// The owned `instance` of quality `ql`, in a hand.
fn in_hand(
    sim: &Sim,
    (instance, ql): (InstanceId, Ql),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<WeaponView> {
    let instance = sim.world.bank.instances.get(&instance)?;
    let item = sim.content.items.get(instance.item);
    Some(WeaponView {
        name: text.get(&format!("item.{}", item.id)),
        icon: IconRef::new(item.icon.clone()),
        ql: fmt.ql(ql.0),
        band: ql_band(ql.0),
        rarity: crate::shell::toasts::tier_of(instance.rarity),
    })
}

/// The id of the page of what the character wears.
fn gear_page(sim: &Sim) -> Option<String> {
    let mut pages = sim.content.pages.iter();
    let (_, page) = pages.find(|(_, p)| p.layout == PageLayout::Gear)?;
    Some(page.id.clone())
}

/// The character's side of `sim`'s fight.
fn you(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> YouView {
    let content = &sim.content;
    let world = &sim.world;
    let standing = fight_of(&world.activity).filter(|f| f.foe.is_some());
    let swing = standing.and_then(|f| {
        let foe = f.foe.as_ref()?;
        let shot = || volley::shot(content, world, foe, volley::arrow(content, world)?);
        let shot = f.volley.and_then(|_| shot());
        shot.or_else(|| swing::character(content, world, foe).map(|(swing, ..)| swing))
    });
    let mut facts = if let Some(swing) = &swing {
        swing_facts(swing, text, fmt)
    } else {
        // How often it hits depends on the foe; how hard and how fast it
        // swings are read against the first there is.
        let first = content.creatures.iter().next().map(|(creature, _)| Foe {
            creature,
            prefix: None,
            wounds: Wounds::ZERO,
            swing: Countdown::new(1),
        });
        let swing = first.and_then(|foe| swing::character(content, world, &foe));
        let mut known = swing.map_or_else(Vec::new, |(s, ..)| swing_facts(&s, text, fmt));
        known.drain(..known.len().min(1));
        known
    };
    if let Some((_, chance)) = swing::block(content, world) {
        facts.push(fact("combat.fact.blocks", fmt.chance(chance.0), text));
    }
    if volley::bow(content, world).is_some() && !world.settings.no_bow {
        let left = i64::try_from(volley::arrows(content, world)).unwrap_or(i64::MAX);
        let arrows = Want::arrows(content);
        facts.push(FactView {
            need: arrows.map(|want| need::plain(sim, want, left == 0, text)),
            ..fact("combat.fact.quiver", fmt.count(left), text)
        });
    }
    let foe = standing.and_then(|f| f.foe.as_ref());
    let taken = foe.map(|f| content.creatures.get(f.creature).kind);
    let taken = taken.map(|kind| rules::gear::armour(content, world, kind));
    // There is room for five.
    if let Some(taken) = taken.filter(|t| t.0 > 0 && facts.len() < 5) {
        let by = gear_facts::percent(taken.0.into(), fmt);
        facts.push(fact("combat.fact.armour", by, text));
    }
    let bands = &content.tuning.body.heal_bands;
    YouView {
        title: text.get("combat.you"),
        wounds: world.body.wounds.0,
        of: Ql::MAX.0,
        flee_at: combat::flees_from(content, world, against(sim)).0,
        bands: bands.iter().map(|band| band.0.0).collect(),
        healing: healing(bands, text, fmt),
        step_back: StepBackView::default(),
        wounds_text: wounds_text(world.body.wounds.into(), Ql::MAX.into(), text, fmt),
        weapon: weapon_view(sim, text, fmt),
        no_weapon: text.get(combat::REFUSED_NO_WEAPON),
        arms: combat::weapon(content, world)
            .is_none()
            .then(|| need::plain(sim, Want::Weapon, true, text)),
        shield: shield_view(sim, text, fmt),
        figure: figure(sim),
        gear: gear_page(sim),
        facts,
        // The bow's draw, while the foe is on its way.
        swing: standing.map(|f| BarView::of(f.volley.map_or(f.swing, |v| v.draw), fmt)),
        styles: styles(sim, text),
        food: food(sim, text, fmt),
        traps: None,
        beside: ranch::beside(sim, text, fmt),
    }
}

/// The panel of `fight` in `sim`'s world, `line` what is remembered of it.
fn fight_view(
    sim: &Sim,
    fight: &combat::Fight,
    line: &LootLine,
    text: &Text<'_>,
    fmt: &Fmt,
) -> FightView {
    let content = &sim.content;
    let bout = places::bout(sim);
    let fallen = || {
        let creature = line.creature.filter(|_| bout.is_none())?;
        let def = content.creatures.get(creature);
        Some(FallenView {
            id: def.id.clone(),
            name: foe_name(sim, creature, text),
            icon: IconRef::new(def.icon.clone()),
        })
    };
    FightView {
        area: text.get(&format!("area.{}", content.areas.get(fight.area).id)),
        foe: fight.foe.as_ref().map(|foe| {
            let mut view = foe_view(sim, foe, text, fmt);
            // Until it is here, while it is on its way.
            if let (Some(swing), Some(volley)) = (&mut view.swing, &fight.volley) {
                *swing = BarView::of(volley.reach, fmt);
            }
            view.caught = (fight.trap).and_then(|trap| traps::caught(trap, text, fmt));
            // It is in a trap already, or in none.
            let (met, trap) = ((foe.creature, foe.prefix), fight.trap.map(|trap| trap.item));
            view.threat = standing(sim, fight).map(|is| rated(sim, met, (is, trap), text));
            if fight.camp {
                // The list of the defenders says how strong the camp is.
                view.prefix_word = None;
            }
            view
        }),
        fallen: (fight.foe.is_none() && !fight.resting)
            .then(fallen)
            .flatten(),
        next: fight.foe.is_none().then(|| BarView::of(fight.between, fmt)),
        next_text: match bout {
            Some(here) => places::round_text(sim, &here, "combat.beast.next", text),
            None => text.get("combat.next"),
        },
        awaited: bout.filter(|_| fight.foe.is_none()).map(|here| {
            let def = content.creatures.get(here.creature);
            let wounds = hunt::wounds(content, &sim.world, here.creature);
            AwaitedView {
                id: def.id.clone(),
                icon: IconRef::new(def.icon.clone()),
                wounds: wounds.0,
                of: def.wounds_max.0,
                wounds_text: wounds_text(wounds, def.wounds_max, text, fmt),
            }
        }),
        rest: fight.resting.then(|| RestView {
            title: text.get("combat.resting"),
            words: match bout {
                Some(here) => places::round_text(sim, &here, "combat.beast.resting_how", text),
                None => text.get("combat.resting_how"),
            },
            bar: rest_bar(sim, fmt),
        }),
        butchered: butchered(sim, fight, text, fmt),
        cutting: cutting(sim, fight, line).map(|action| {
            let name = action_name(content.actions.get(action), text);
            let words = [("corpse", &name as _)];
            text.ctx().text_with("combat.cutting", &words)
        }),
    }
}

/// The corpses cut between the foes of `fight` and those that wait, in words.
/// The rules count them, so a time away is in it.
fn butchered(sim: &Sim, fight: &combat::Fight, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let waits = rules::butchery::waiting(sim);
    if fight.cut == 0 && waits == 0 {
        return None;
    }
    let key = if sim.world.settings.no_butcher {
        "combat.butchered_off"
    } else {
        "combat.butchered"
    };
    let words = [
        ("n", &count(fight.cut.into()) as _),
        ("waits", &count(waits) as _),
    ];
    Some(text.ctx().text_with(key, &words))
}

/// The corpse the wait of `fight` goes to, as `line` remembers it.
fn cutting(sim: &Sim, fight: &combat::Fight, line: &LootLine) -> Option<ActionId> {
    let (action, at) = line.cut.filter(|_| fight.foe.is_none())?;
    let began = sim
        .world
        .now
        .0
        .saturating_sub(fight.between.elapsed().into());
    (at >= began).then_some(action)
}

/// The creature the character fights now, or goes on with after a rest.
fn against(sim: &Sim) -> Option<CreatureId> {
    let fight = fight_of(&sim.world.activity)?;
    let foe = fight.foe.as_ref().map(|foe| foe.creature);
    foe.or(fight.pick)
}

/// How fast wounds heal in each of `bands`, against the usual pace; nothing where all heal
/// alike.
// check-text: not player text, text keys
fn healing(bands: &[(Ql, Mult)], text: &Text<'_>, fmt: &Fmt) -> String {
    let mut low = 0;
    let each = bands.iter().map(|&(most, pace)| {
        let (from, most) = (std::mem::replace(&mut low, most.0), most.0 / Ql::SCALE);
        let key = match (from, pace >= Mult::ONE) {
            (0, true) => "combat.heals.first",
            (_, true) => "combat.heals.faster",
            (_, false) => "combat.heals.slower",
        };
        let by = gear_facts::percent(pace.0.abs_diff(Mult::SCALE).into(), fmt);
        let from = from / Ql::SCALE;
        let args = [("from", &from as &dyn ToArg), ("to", &most), ("by", &by)];
        text.ctx().text_with(key, &args)
    });
    each.collect::<Vec<_>>().join(" ")
}

/// The wounds a rest has healed of those it heals, and its time left.
fn rest_bar(sim: &Sim, fmt: &Fmt) -> BarView {
    let (body, tuning) = (&sim.world.body, &sim.content.tuning);
    let flee_at = combat::flees_from(&sim.content, &sim.world, against(sim));
    let (from, to) = (flee_at.0, tuning.combat.return_at.0);
    let left = body.wounds.0.saturating_sub(to);
    let heals = left.div_ceil(tuning.body.heal_by.0.max(1));
    let after = heals.saturating_sub(1) * tuning.body.heal_by.0 + to;
    let resting = fight_of(&sim.world.activity).is_some_and(|fight| fight.resting);
    let after = (Ql(after), tuning.combat.return_at);
    let steps = rules::body::heals_in(&sim.content, &sim.world, resting, after);
    let steps = steps + u64::from(body.heal.remaining());
    let whole = from.saturating_sub(to).max(left).max(1);
    BarView {
        done: whole - left,
        total: whole,
        left: fmt.duration_steps(if heals == 0 { 0 } else { steps }),
    }
}

/// The ways to fight, the one the character fights lit; none where there is
/// only one.
fn styles(sim: &Sim, text: &Text<'_>) -> Vec<ButtonView> {
    let (content, world) = (&sim.content, &sim.world);
    if content.tuning.combat.styles.is_empty() {
        return Vec::new();
    }
    let view = |mode: FightMode| ButtonView {
        label: text.get(match mode {
            FightMode::Normal => "combat.style.footwork",
            FightMode::Onslaught => "combat.style.onslaught",
            FightMode::Guard => "combat.style.guard",
        }),
        enabled: combat::can_fight_as(content, world, mode),
        lit: world.hunt.style == mode,
    };
    FightMode::ALL.map(view).into()
}

/// What the character eats: the meal it is on, else the one it eats next.
fn food(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> FoodView {
    let content = &sim.content;
    let ctx = text.ctx();
    let next = rules::body::next_food(sim);
    let left = next.map(|key| {
        let left = sim.world.bank.stacks_of(key.item).map(|(_, s)| s.count);
        fmt.count(i64::try_from(left.sum::<u64>()).unwrap_or(i64::MAX))
    });
    let icon = |item: ItemId| IconRef::new(content.items.get(item).icon.clone());
    if let Some(meal) = &sim.world.body.meal {
        let name = item_name(content, meal.item, text);
        let left_of = fmt.duration_steps(u64::from(meal.left.remaining()));
        let words = [("food", &name as _), ("time", &left_of as _)];
        return FoodView {
            icon: Some(icon(meal.item)),
            words: ctx.text_with("combat.food.on", &words),
            left: next.filter(|key| key.item == meal.item).and(left),
            lack: None,
        };
    }
    match next {
        Some(key) => {
            let name = item_name(content, key.item, text);
            FoodView {
                icon: Some(icon(key.item)),
                words: ctx.text_with("combat.food.next", &[("food", &name)]),
                left,
                lack: None,
            }
        }
        // None at all: to where some is had, not to an empty pantry.
        None if Want::Food.held(sim, rules::state::Pick::Best) == 0 => FoodView {
            words: text.get("combat.food.out"),
            lack: Some(need::plain(sim, Want::Food, true, text)),
            ..FoodView::default()
        },
        None => FoodView {
            icon: None,
            words: text.get("combat.food.none"),
            left: None,
            lack: None,
        },
    }
}

/// What the character goes back to once the fight it was sent to is over, in words;
/// none if nothing waits.
pub fn waits_text(sim: &Sim, text: &Text<'_>) -> Option<String> {
    doing_words(sim, sim.world.waiting().next()?, text)
}

/// What the character does at `activity`, in words; none if it is nothing.
pub fn doing_words(sim: &Sim, activity: &Activity, text: &Text<'_>) -> Option<String> {
    match activity {
        Activity::Working(work) => Some(work_words(sim, work, text)),
        Activity::Fighting(fight) => {
            let area = &sim.content.areas.get(fight.area).id;
            let place = text.get(&format!("area.{area}"));
            let words = [("place", &place as _)];
            Some(text.ctx().text_with("combat.hunting", &words))
        }
        _ => None,
    }
}

/// The ticks from `at` to `now`.
fn age(now: u64, at: u64) -> u32 {
    u32::try_from(now.saturating_sub(at)).unwrap_or(u32::MAX)
}

/// The latest blows of `line`, in words.
fn blows(sim: &Sim, line: &LootLine, text: &Text<'_>, fmt: &Fmt) -> Vec<BlowView> {
    let now = sim.world.now.0;
    let view = |b: &Blow| {
        let swing::Blow {
            hit,
            crit,
            blocked,
            damage,
        } = b.blow;
        // check-text: not player text, text keys
        let key = match (b.mine, hit, crit) {
            (true, ..) if blocked => "combat.blow.shielded",
            (false, ..) if blocked => "combat.blow.blocked",
            (true, true, false) if b.shot => "combat.blow.shot",
            (true, true, true) if b.shot => "combat.blow.shot_crit",
            (true, false, _) if b.shot => "combat.blow.shot_missed",
            (true, true, false) => "combat.blow.hit",
            (true, true, true) => "combat.blow.crit",
            (true, false, _) => "combat.blow.missed",
            (false, true, false) => "combat.blow.struck",
            (false, true, true) => "combat.blow.struck_hard",
            (false, false, _) => "combat.blow.dodged",
        };
        let wounds = fmt.ql(damage.0);
        if let Some(trap) = b.trap {
            return BlowView {
                kind: BlowKind::Trap,
                mine: true,
                hit,
                wounds: damage.0,
                words: traps::logged(&sim.content, trap, text, fmt),
                mark: wounds,
                age: age(now, b.at),
                ..BlowView::default()
            };
        }
        if let Some(item) = b.cure {
            let name = super::item_name(&sim.content, item, text);
            // check-text: not player text, text keys
            let key = if damage > Ql::ZERO {
                "combat.cure.healed"
            } else {
                "combat.cure.used"
            };
            return BlowView {
                kind: BlowKind::Cure,
                mine: true,
                words: text
                    .ctx()
                    .text_with(key, &[("item", &name), ("wounds", &wounds)]),
                age: age(now, b.at),
                ..BlowView::default()
            };
        }
        let beast = b.beast.and_then(|id| ranch::called(sim, id, text));
        let words = if let Some((name, ..)) = beast {
            // check-text: not player text, text keys
            let key = if hit {
                "combat.blow.beast"
            } else {
                "combat.blow.beast_missed"
            };
            text.ctx()
                .text_with(key, &[("name", &name), ("wounds", &wounds)])
        } else {
            text.ctx().text_with(key, &[("wounds", &wounds)])
        };
        let words = role_words(b, words, text, fmt);
        BlowView {
            kind: if b.beast.is_some() {
                BlowKind::Beast
            } else {
                BlowKind::Blow
            },
            mine: b.mine,
            hit,
            crit,
            wounds: damage.0,
            words,
            mark: match (hit, blocked) {
                (true, _) => wounds,
                (false, true) => text.get("combat.block"),
                (false, false) => text.get("combat.miss"),
            },
            age: age(now, b.at),
        }
    };
    line.blows.iter().map(view).collect()
}

/// The `words` of blow `b` with what the foe's role did beside it.
fn role_words(b: &Blow, mut words: String, text: &Text<'_>, fmt: &Fmt) -> String {
    if b.role.stuns {
        words = text
            .ctx()
            .text_with("combat.blow.stunned", &[("blow", &words)]);
    }
    if b.role.mended > Ql::ZERO {
        let wounds = fmt.ql(b.role.mended.0);
        let said = [("blow", &words as _), ("wounds", &wounds as _)];
        words = text.ctx().text_with("combat.blow.mended", &said);
    }
    words
}

/// What the fight of `line` brought in.
fn spoils(sim: &Sim, line: &LootLine, text: &Text<'_>, fmt: &Fmt) -> SpoilsView {
    let now = sim.world.now.0;
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let last = |item: ItemId| line.items.iter().any(|&(i, ..)| i == item);
    let view = |s: &Spoil| {
        let item = sim.content.items.get(s.item);
        SpoilView {
            name: text.get(&format!("item.{}", item.id)),
            icon: IconRef::new(item.icon.clone()),
            count: count(s.count),
            gained: last(s.item).then(|| {
                let more = count(s.gained);
                text.ctx().text_with("combat.gained", &[("count", &more)])
            }),
            age: age(now, s.at),
        }
    };
    SpoilsView {
        title: text.get("combat.spoils"),
        items: line.spoils.iter().map(view).collect(),
        empty: text.get("combat.spoils_empty"),
    }
}

/// The fight and all it is steered by, for a page that has it in `area`: the two
/// fighters, the ways to fight, the food, the spoils and the blows. The list
/// beside them is the page's own.
pub fn panels(
    sim: &Sim,
    ui: &UiState,
    area: Option<AreaId>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> CombatView {
    let world = &sim.world;
    let loot = &ui.loot;
    let fight = fight_of(&world.activity);
    let (dead, returns) = match &world.activity {
        Activity::Dead { timer, fight } => (Some(BarView::of(*timer, fmt)), fight.is_some()),
        _ => (None, false),
    };
    let (able, locked) = match area.map(|area| combat::engageable(sim, area, None)) {
        Some(Err(Refusal::Locked(_))) => (Ok(()), true),
        None | Some(Ok(())) => (Ok(()), false),
        Some(Err(why)) => (Err(why), false),
    };
    CombatView {
        tips: if fight.is_none() && loot.blows.is_empty() && loot.creature.is_none() {
            tips(sim, text)
        } else {
            Vec::new()
        },
        slain: text.get("combat.slain"),
        you: YouView {
            traps: {
                let foe = fight.and_then(|fight| fight.foe.as_ref());
                let foe = foe.map(|foe| (foe.creature, foe.prefix));
                traps::build(sim, ui, foe, text, fmt)
            },
            step_back: step_back::build(sim, ui, against(sim), text),
            ..you(sim, text, fmt)
        },
        fight: fight.map(|f| fight_view(sim, f, loot, text, fmt)),
        // One it was sent to says so itself.
        then: fight
            .filter(|_| sim.world.waiting().next().is_none())
            .and_then(|_| super::ends::then(sim, None, text)),
        dead_text: text.get(if returns {
            "combat.dead"
        } else {
            "combat.dead_home"
        }),
        able: fight.is_some() || able.is_ok(),
        idle: match able {
            Err(why) if dead.is_none() && fight.is_none() => why_text(sim, &why, text, fmt),
            _ if locked => text.get("combat.idle_locked"),
            _ => text.get("combat.idle"),
        },
        most: (fight.is_none() && dead.is_none())
            .then(|| better(sim, None, "combat.most", text))
            .flatten(),
        flee: ButtonView {
            label: text.get(if returns {
                "combat.stay_out"
            } else {
                "combat.flee"
            }),
            enabled: fight.is_some() || returns,
            lit: false,
        },
        dead,
        spoils: spoils(sim, loot, text, fmt),
        blows: blows(sim, loot, text, fmt),
        blows_title: text.get("combat.blows"),
        kills: text
            .ctx()
            .text_with("combat.kills", &[("kills", &world.stats.kills)]),
        ..labels(text)
    }
}

/// A view with no more than what its bars measure.
fn labels(text: &Text<'_>) -> CombatView {
    CombatView {
        wounds_label: text.get("combat.wounds_label"),
        swing_label: text.get("combat.swing_label"),
        ..CombatView::default()
    }
}

/// The Places tab of `sim`'s world as `ui` looks at it. A fight with a great
/// beast is on the beasts' tab ([`places::build`]): here is the way there.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> CombatView {
    let row = places::shown(sim, ui.place);
    let area = places::path(sim).get(row).copied();
    let place = area.map_or_default(|area| area_row(sim, area, text, fmt));
    let view = match places::bout(sim) {
        Some(here) => {
            let beast = sim.content.creatures.get(here.creature);
            let name = foe_name(sim, here.creature, text);
            let ends = [("name", &name as _)];
            CombatView {
                able: !matches!(sim.world.activity, Activity::Dead { .. }),
                idle: if place.locked.is_some() {
                    text.get("combat.idle_locked")
                } else {
                    text.ctx().text_with("combat.beast.ends", &ends)
                },
                elsewhere: Some(ElsewhereView {
                    id: beast.id.clone(),
                    icon: IconRef::new(beast.icon.clone()),
                    words: text.get("combat.beast.elsewhere"),
                    button: show_fight(text),
                    name,
                }),
                ..labels(text)
            }
        }
        None => panels(sim, ui, area, text, fmt),
    };
    CombatView {
        tabs: places::page_tabs(sim, ui, text),
        path: places::places(sim, row, text, fmt),
        preview: preview(sim, (row, &place), ui.hover, text, fmt),
        row,
        any: text.get("combat.any"),
        share_label: text.get("combat.share"),
        camp: area.and_then(|area| camps::build(sim, area, text, fmt)),
        beasts: places::page(&sim.content),
        place,
        ..view
    }
}

/// The button that goes to where the fight is shown.
pub fn show_fight(text: &Text<'_>) -> ButtonView {
    ButtonView {
        label: text.get("combat.show_fight"),
        enabled: true,
        lit: true,
    }
}

/// `weight` of `of` in whole percent, and its sign.
pub fn share_text(weight: u32, of: u64, fmt: &Fmt) -> String {
    // At least ten percent's words: whole ones alone.
    let ppb = share_ppb(weight, of);
    let whole = (ppb + 5_000_000) / 10_000_000;
    let sign = fmt.chance(0);
    format!("{whole}{}", sign.trim_start_matches('0'))
}

/// `weight` of `of` in parts per billion.
fn share_ppb(weight: u32, of: u64) -> u32 {
    if of == 0 {
        return 0;
    }
    u32::try_from(u64::from(weight) * 1_000_000_000 / of).unwrap_or(u32::MAX)
}

/// What a click on the Places tab asks for: show a place or a tab, engage
/// what the place shown has, or what the fight's panels do ([`press`]).
pub fn input(view: &CombatView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    if let Some(row) = item_of(pointer.clicked, widget::PLACE) {
        ui.place = u16::try_from(row).ok();
        return Vec::new();
    }
    let asked = step_back::input(Some(&view.you.step_back), ui, pointer);
    if let Some(asked) = asked.or_else(|| traps::input(view.you.traps.as_ref(), ui, pointer)) {
        return asked;
    }
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    if let Some(asked) = view.camp.as_ref().and_then(|c| camps::input(c, hit)) {
        return vec![asked];
    }
    let to_beasts = || view.beasts.clone().map(Intent::Go).into_iter().collect();
    if hit.widget == widget::BUTTON {
        return if hit.item == SHOW && view.elsewhere.is_some() {
            to_beasts()
        } else {
            press(view, ui, hit.item)
        };
    }
    if hit.widget != widget::CREATURE {
        return Vec::new();
    }
    let (row, slot) = untarget(hit.item);
    if row != view.row {
        return Vec::new();
    }
    let creature = match slot {
        0 => None,
        n => match view.place.foes.get(n - 1) {
            // Its own tab has all there is to know, and Fight.
            Some(foe) if foe.beast => return to_beasts(),
            Some(foe) => Some(CreatureId(foe.creature)),
            _ => return Vec::new(),
        },
    };
    vec![Intent::Run(Command::Fight(FightCmd::Engage {
        area: AreaId(view.place.area),
        creature,
    }))]
}

/// What a click on the `BUTTON` hit `item` of the fight's panels asks for: fight
/// another way, see the food, the gear or the beast beside the character, or flee.
pub fn press(view: &CombatView, ui: &mut UiState, item: u32) -> Vec<Intent> {
    let run = |command: FightCmd| vec![Intent::Run(Command::Fight(command))];
    let style = item
        .checked_sub(STYLE)
        .and_then(|n| usize::try_from(n).ok());
    match item {
        FLEE if view.flee.enabled => run(FightCmd::Flee),
        FOOD => vec![Intent::Open(PageRef::Pantry)],
        BETTER => {
            let foe = view.fight.as_ref().and_then(|f| f.foe.as_ref());
            if let Some(better) = foe.and_then(|foe| foe.better.as_ref()) {
                ui.place = u16::try_from(better.row).ok();
            }
            Vec::new()
        }
        GEAR => {
            let page = view.you.gear.clone().map(PageRef::Page);
            page.map(Intent::Open).into_iter().collect()
        }
        BESIDE => {
            let Some(beast) = &view.you.beside else {
                return Vec::new();
            };
            ui.ranch = RanchUi::of(beast.id);
            // check-text: not player text, a page's id
            let page = PageRef::Page("ranch".to_owned());
            // Its sheet is on the first tab, the pens'.
            ui.tabs.remove(&page);
            vec![Intent::Open(page)]
        }
        _ => match style.and_then(|n| FightMode::ALL.get(n).zip(view.you.styles.get(n))) {
            Some((&mode, style)) if style.enabled && !style.lit => run(FightCmd::Style(mode)),
            _ => Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_round_trips_its_row_and_slot() {
        for (row, slot) in [(0, 0), (0, 3), (7, 0), (2, 255)] {
            assert_eq!(untarget(target(row, slot)), (row, slot));
        }
    }

    #[test]
    fn a_threat_is_the_share_of_the_flee_line_a_kill_costs() {
        use Threat::{Deadly, Easy, Fair, Hard};
        let at = [0, 9, 10, 34, 35, 99, 100, u64::MAX].map(Threat::of);
        assert_eq!(at, [Easy, Easy, Fair, Fair, Hard, Hard, Deadly, Deadly]);
    }

    #[test]
    fn a_share_is_parts_per_billion() {
        assert_eq!(share_ppb(5, 11), 454_545_454);
        assert_eq!(share_ppb(1, 1), 1_000_000_000);
        assert_eq!(share_ppb(3, 0), 0);
    }
}
