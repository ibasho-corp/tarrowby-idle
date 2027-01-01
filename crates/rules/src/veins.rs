//! Veins: ore found at the rock face, and what is left of it (ticket 0385).
//!
//! Work at a rock face (an action with a `face`) gives its stone, and each
//! success may uncover a vein of one of the ores looked for there: those whose
//! action names the face in its `vein`, whose requirements are met, that the
//! player looks for, and that have no vein open already ([`odds`]):
//!
//! ```text
//! the first find of all:    first + first_creep x turns
//! an ore never found yet:   x 3, and no other until then
//! one of n found before:    (chance x (1 + Mining/100 + Prospecting/50 + pickaxe/200) x ease
//!                            + creep x turns) / n
//! ```
//!
//! `turns` counts the attempts at the rock since the last find, misses too, so
//! nobody waits for ever. Only the rock uncovers veins: mining one never does,
//! and doesn't count (ticket 0670). A search by an action that `seeks` an ore finds a vein of it with
//! every success, and a richer one.
//!
//! ```text
//! size = a roll in the vein's `size` x (1 + 20% for each found before, 20 at most) x (1 + Prospecting/100)
//!        x 1.25 if searched for
//! cap  = the ore's cap + Prospecting / 2 (+ 5 if searched for)        at most 95
//! ```
//!
//! An ore is mined only from its vein: each success takes one from it, or two
//! ([`second`]). Unless the player says no, a vein found is mined at once, as an
//! errand (`Until::Due`) that goes back to the rock when the vein is empty. Of
//! several open, the hardest ore the bank has room for goes first; one passed
//! over for want of room is told once ([`VeinEvent::NoRoom`]). A vein left open
//! from before waits while an ore never found yet is still to come ([`seeks_new`]).
//! Ore mined by hand goes on at the rock too: the work never stops for it.
//!
//! A searched vein of metal may be a **pure seam** (ticket 0782), from a level of Prospecting
//! on ([`SeamTuning`]). It is mined as any other, and its last ore brings a pure lump too:
//!
//! ```text
//! chance = its size x the work of one ore / (the wait, falling evenly from `from` to 99)
//! ```
//!
//! So a vein that takes longer to mine is likelier to be one, and small veins are no shortcut.
//!
//! A find draws from `rng.world`; whether there is one is the attempt's own
//! `d[4]`, which a face, whose stone is certain, does not read otherwise.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::caskets::{Caskets, CasketsDto};
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::material::MaterialClass;
use crate::event::{Event, Sink};
use crate::ids::{ActionId, CasketId, ItemId, SkillId};
use crate::luck::{ppb_hit, span};
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::World;
use crate::units::{Chance, Dec, Pts, Ql, Steps};

/// The text key of ore refused because none of its veins is open.
pub const REFUSED_NO_VEIN: &str = "refused.no_vein";
/// The text key of a search refused because the vein it looks for is open.
pub const REFUSED_OPEN: &str = "refused.vein_open";
/// How many times as easily as the first find of all another ore's first one comes.
pub const NEW: u64 = 3;
/// The best cap a vein has.
pub const CAP_MOST: Ql = Ql(95 * Ql::SCALE);
/// The most ore in a vein.
pub const MOST: u32 = 9_999;

/// A vein found: how much ore it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vein {
    /// The best quality it gives.
    pub cap: Ql,
    /// The ore left (1 or more).
    pub left: u32,
    /// The ore it had.
    pub size: u32,
    /// Whether it is a pure seam: its last ore brings a pure lump.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pure: bool,
}

/// The level at which pure seams come most often.
const SEAM_BEST: u32 = 99;

/// The numbers of pure seams, as content writes them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSeams {
    /// What the last ore of one brings.
    pub item: String,
    /// The level of Prospecting from which they come.
    pub from: u32,
    /// The work in veins for one, at that level and at 99.
    pub wait: (Dec<Steps>, Dec<Steps>),
    /// The best chance a vein has.
    pub most: Dec<Chance>,
}

/// The numbers of pure seams; without an `item` there are none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeamTuning {
    /// What the last ore of one brings.
    pub item: Option<ItemId>,
    /// The level of Prospecting from which they come.
    pub from: u32,
    /// The work in veins for one, at that level and at 99.
    pub wait: (Steps, Steps),
    /// The best chance a vein has.
    pub most: Chance,
}

/// The seams' numbers from what content writes at `at`.
pub fn resolve_tuning(raw: &RawSeams, at: &Origin, cx: &mut Cx) -> SeamTuning {
    SeamTuning {
        item: Some(cx.item(at, &raw.item)),
        from: raw.from,
        wait: (raw.wait.0.0, raw.wait.1.0),
        most: raw.most.0,
    }
}

impl SeamTuning {
    /// The chance that a vein whose ore takes `work` to mine is a pure seam, at `level`.
    fn chance(&self, level: u32, work: u64) -> Chance {
        if self.item.is_none() || level < self.from {
            return Chance::ZERO;
        }
        let (first, last) = (self.wait.0.0, self.wait.1.0);
        let of = u64::from(SEAM_BEST.saturating_sub(self.from)).max(1);
        let past = u64::from(level - self.from).min(of);
        let wait = (first * (of - past) + last * past) / of;
        let chance = work.saturating_mul(Chance::ONE.0.into()) / wait.max(1);
        Chance(u32::try_from(chance).unwrap_or(u32::MAX)).min(self.most)
    }
}

/// This system's part of the world. Left out of the hash and the save while
/// it is the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Veins {
    /// The veins open now, by the action that mines each.
    pub open: BTreeMap<ActionId, Vein>,
    /// How many veins of each were ever found.
    pub found: BTreeMap<ActionId, u32>,
    /// Attempts at the rock since the last find.
    pub turns: u32,
    /// Whether veins are left for the player to mine.
    pub leave: bool,
    /// The ores the player doesn't look for.
    pub skip: BTreeSet<ActionId>,
    /// The ores with an open vein passed over for want of room, told already.
    pub full: BTreeSet<ActionId>,
    /// What digging turned up, and the trail followed.
    pub caskets: Caskets,
}

/// What happened in this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum VeinEvent {
    /// A vein was uncovered.
    Found {
        /// The action that mines it.
        action: ActionId,
        /// The vein.
        vein: Vein,
        /// Whether it is the first of its kind.
        first: bool,
    },
    /// Ore was taken from a vein.
    Taken {
        /// The action that mines it.
        action: ActionId,
        /// How much.
        count: u32,
    },
    /// A vein is mined out.
    Dry {
        /// The action that mined it.
        action: ActionId,
    },
    /// Digging turned up a casket, or a trail ended at one.
    Casket {
        /// Which.
        casket: CasketId,
        /// Whether a trail ended at it.
        trail: bool,
    },
    /// A casket held a piece of a map.
    Map {
        /// The casket.
        casket: CasketId,
        /// Whether it is followed now (else it waits for the one before it).
        now: bool,
    },
    /// A step of the trail is done.
    Step {
        /// How many are done.
        done: u32,
        /// Of how many.
        of: u32,
    },
    /// A vein is left alone: the bank has no room for its ore.
    NoRoom {
        /// The action that mines it.
        action: ActionId,
    },
}

/// The chance the next success at a face uncovers a vein, and each ore's part
/// of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Odds {
    /// All of it.
    pub chance: Chance,
    /// Each ore looked for: the action that mines it and its part.
    pub rows: Vec<(ActionId, Chance)>,
}

/// The vein `action` mines now, if one is open.
#[must_use]
pub fn at(world: &World, action: ActionId) -> Option<Vein> {
    world.veins.open.get(&action).copied()
}

/// The ores that `face` may uncover, the easiest first.
#[must_use]
pub fn ores(content: &Content, face: ActionId) -> Vec<ActionId> {
    let of = |def: &ActionDef| def.vein.as_ref().is_some_and(|v| v.of == face);
    let all = content.actions.iter().filter(|(_, def)| of(def));
    let mut all: Vec<(Pts, ActionId)> = all.map(|(id, def)| (def.difficulty, id)).collect();
    all.sort_unstable();
    all.into_iter().map(|(_, id)| id).collect()
}

/// The action that looks for a vein of what `mine` mines, if one does.
#[must_use]
pub fn search_for(content: &Content, mine: ActionId) -> Option<ActionId> {
    let mut all = content.actions.iter();
    all.find(|(_, def)| def.seeks == Some(mine))
        .map(|(id, _)| id)
}

/// The level of the skill that finds veins (Prospecting), in whole points.
fn prospecting(content: &Content, world: &World) -> u32 {
    let mut all = content.actions.iter();
    let skill: Option<SkillId> = all.find_map(|(_, def)| def.seeks.map(|_| def.skill));
    skill.map_or(0, |s| world.skill(s).whole().into())
}

/// Whether searched veins of what `mine` mines may be pure seams, at a level high enough:
/// those of metal.
#[must_use]
pub fn has_seams(content: &Content, mine: ActionId) -> bool {
    let def = content.actions.get(mine);
    let of = def.outputs.first().map(|out| content.items.get(out.item));
    let metal = of.and_then(|item| item.material).is_some_and(|m| {
        let class = content.materials.get(m).class;
        class == MaterialClass::Metal
    });
    content.tuning.seams.item.is_some() && def.vein.is_some() && metal
}

/// The chance that the next vein of what `mine` mines is a pure seam if it is searched
/// for, over all the sizes it may have; none while the level is too low for any.
#[must_use]
pub fn seam_odds(content: &Content, world: &World, mine: ActionId) -> Option<Chance> {
    let level = prospecting(content, world);
    if !has_seams(content, mine) || level < content.tuning.seams.from {
        return None;
    }
    let before = world.veins.found.get(&mine).copied().unwrap_or(0);
    Some(mean_seam(content, mine, level, before))
}

/// The same for the first vein of what `mine` mines, at the level from which they come.
#[must_use]
pub fn first_seam(content: &Content, mine: ActionId) -> Chance {
    if has_seams(content, mine) {
        mean_seam(content, mine, content.tuning.seams.from, 0)
    } else {
        Chance::ZERO
    }
}

/// The mean chance of a pure seam at `level`, over all the sizes a searched vein has with
/// `before` found already.
fn mean_seam(content: &Content, mine: ActionId, level: u32, before: u32) -> Chance {
    let def = content.actions.get(mine);
    let Some(v) = &def.vein else {
        return Chance::ZERO;
    };
    let (least, most) = (v.size.0.min(v.size.1), v.size.0.max(v.size.1));
    let of = |rolled: u32| {
        let size = sized(rolled.into(), before, level, true);
        let chance = content.tuning.seams.chance(level, work_in(def, size));
        u64::from(chance.0)
    };
    let all: u64 = (least..=most).map(of).sum();
    let mean = all / (u64::from(most - least) + 1);
    Chance(u32::try_from(mean).unwrap_or(Chance::ONE.0))
}

/// The time it takes to mine `size` ore by `def`, without any help.
fn work_in(def: &ActionDef, size: u32) -> u64 {
    u64::from(size) * u64::from(def.time)
}

/// The ore in a vein whose own roll is `rolled`, the `before`th after the first.
fn sized(rolled: u64, before: u32, level: u32, sought: bool) -> u32 {
    let grown = u64::from(before.min(20) * 20 + 100) * u64::from(100 + level);
    let more = if sought { 125 } else { 100 };
    let size = rolled * grown * more / 1_000_000;
    u32::try_from(size).unwrap_or(MOST).clamp(1, MOST)
}

/// The chance a success on a vein brings a second ore: 10%, and a tenth of a
/// point for each level of Prospecting.
#[must_use]
pub fn second(content: &Content, world: &World) -> Chance {
    Chance((100 + prospecting(content, world)) * (Chance::ONE.0 / 1_000))
}

/// Whether the player looks for the ore that `action` mines.
#[must_use]
pub fn looked_for(world: &World, action: ActionId) -> bool {
    !world.veins.skip.contains(&action)
}

/// Whether `face` may uncover a vein of `ore` now: it is open to the character
/// and looked for, and none of its veins is open.
fn may_come(sim: &Sim, ore: ActionId) -> bool {
    looked_for(&sim.world, ore) && at(&sim.world, ore).is_none() && sim.unlocked(ore)
}

/// The easiest ore `face` may uncover that was never found yet: it comes before
/// all others. None for what is no rock face.
fn new_at(sim: &Sim, face: ActionId) -> Option<ActionId> {
    let mut ores = ores(&sim.content, face).into_iter();
    ores.find(|&ore| may_come(sim, ore) && !sim.world.veins.found.contains_key(&ore))
}

/// Whether work of `action` goes on at the rock though a vein is open there: the
/// last try found none, and an ore never found yet is still to come. It turns up
/// within a few tries.
pub(crate) fn seeks_new(sim: &Sim, action: ActionId) -> bool {
    sim.world.veins.turns > 0 && new_at(sim, action).is_some()
}

/// The chance the next success at `face` uncovers a vein, with a pickaxe of
/// quality `tool`. Nothing while no ore is looked for or every vein is open.
#[must_use]
pub fn odds(sim: &Sim, face: ActionId, tool: Ql) -> Odds {
    let (content, world) = (&*sim.content, &sim.world);
    let def = content.actions.get(face);
    let Some(f) = &def.face else {
        return Odds::default();
    };
    let turns = u64::from(world.veins.turns);
    let one = u64::from(Chance::ONE.0);
    let part = |x: u64| Chance(u32::try_from(x.min(one)).unwrap_or(Chance::ONE.0));
    // A new ore doesn't wait behind another vein of an old one.
    if let Some(new) = new_at(sim, face) {
        let first = u64::from(f.first.0) + u64::from(f.first_creep.0) * turns;
        let times = if world.veins.found.is_empty() { 1 } else { NEW };
        let chance = part(first * times);
        return Odds {
            chance,
            rows: vec![(new, chance)],
        };
    }
    let mut looked = ores(content, face);
    looked.retain(|&ore| may_come(sim, ore));
    let n = u64::try_from(looked.len()).unwrap_or(1).max(1);
    let help = 200
        + 2 * u64::from(world.skill(def.skill).whole())
        + 4 * u64::from(prospecting(content, world))
        + u64::from(tool.0 / Ql::SCALE);
    let row = |id: ActionId| {
        let ease = content.actions.get(id).vein.as_ref().map_or(0, |v| v.ease);
        let own = u64::from(f.chance.0) * help * u64::from(ease) / 20_000;
        let all = (own + u64::from(f.creep.0) * turns).min(one);
        (id, part(all / n))
    };
    let rows: Vec<(ActionId, Chance)> = looked.into_iter().map(row).collect();
    Odds {
        chance: part(rows.iter().map(|(_, c)| u64::from(c.0)).sum()),
        rows,
    }
}

/// An attempt at a face or a search, `success` or not, with the attempt's draw
/// `d` and the pickaxe's quality `tool`: a vein may be uncovered. One at a vein
/// does nothing.
pub(crate) fn turned(
    sim: &mut Sim,
    action: ActionId,
    (success, d, tool): (bool, u32, Ql),
    sink: &mut dyn Sink,
) {
    let content = std::sync::Arc::clone(&sim.content);
    let def = content.actions.get(action);
    if let Some(mine) = def.seeks {
        if success {
            open(&content, &mut sim.world, mine, true, sink);
        }
        return;
    }
    if def.face.is_none() {
        return;
    }
    let odds = odds(sim, action, tool);
    if odds.rows.is_empty() {
        return;
    }
    // The draw walks the ores' parts, one after the other.
    let mut upto = 0u32;
    let hit = odds.rows.iter().find(|(_, part)| {
        upto = upto.saturating_add(part.0);
        crate::luck::ppb_hit(d, Chance(upto))
    });
    match hit.filter(|_| success) {
        Some(&(mine, _)) => {
            open(&content, &mut sim.world, mine, false, sink);
            taught(sim, mine, sink);
        }
        None => sim.world.veins.turns = sim.world.veins.turns.saturating_add(1),
    }
}

/// What a find at the rock teaches: as much as one search for that ore, at even
/// odds, or at better ones when the skill is far above it.
fn taught(sim: &mut Sim, mine: ActionId, sink: &mut dyn Sink) {
    use crate::work::{check, gain};
    let content = std::sync::Arc::clone(&sim.content);
    let Some(search) = search_for(&content, mine) else {
        return;
    };
    let def = content.actions.get(search);
    let skill = sim.world.skill(def.skill);
    let basis = gain::Basis {
        base_gain: def.base_gain,
        steps: def.time,
        skill,
        fail_gain: content.skills.get(def.skill).fail_gain,
        lesson: gain::Lesson::Work(def.difficulty),
    };
    let fed = crate::body::gain_mults(&content, &sim.world);
    let core = &content.tuning.core;
    let margin = check::margin(skill, def.difficulty);
    let odds = check::chance(core, margin, false).max(Chance(Chance::ONE.0 / 2));
    let gain = gain::per_attempt(core, &basis, odds, true, &fed);
    let gains = gain::Gains {
        skill: gain,
        pre_tool: gain,
        lesson: basis.lesson,
    };
    gain::award(&content, &mut sim.world, def.skill, None, gains, sink);
}

/// Opens a vein of what `mine` mines; `sought` for one searched for.
fn open(content: &Content, world: &mut World, mine: ActionId, sought: bool, sink: &mut dyn Sink) {
    let def = content.actions.get(mine);
    let Some(v) = &def.vein else {
        return;
    };
    let level = prospecting(content, world);
    let before = world.veins.found.get(&mine).copied().unwrap_or(0);
    let roll = world.rng.world.next_u32();
    let rolled = span(roll, u64::from(v.size.0), u64::from(v.size.1));
    let size = sized(rolled, before, level, sought);
    // Drawn only where there may be one, so that no other draw moves.
    let seams = &content.tuning.seams;
    let may = sought && level >= seams.from && has_seams(content, mine);
    let pure = may && {
        let chance = seams.chance(level, work_in(def, size));
        ppb_hit(world.rng.world.next_u32(), chance)
    };
    let wild = def.source_cap.unwrap_or(CAP_MOST);
    let better = level * Ql::SCALE / 2 + if sought { 5 * Ql::SCALE } else { 0 };
    let cap = Ql(wild.0.saturating_add(better)).min(CAP_MOST).max(wild);
    let vein = Vein {
        cap,
        left: size,
        size,
        pure,
    };
    world.veins.open.insert(mine, vein);
    world.veins.found.insert(mine, before.saturating_add(1));
    world.veins.turns = 0;
    sink.push(Event::Vein(VeinEvent::Found {
        action: mine,
        vein,
        first: before == 0,
    }));
}

/// The veins that work of `action` may turn to now: those open that the player
/// looks for, the hardest ore first; the one it seeks, for a search.
pub(crate) fn turn_to(sim: &Sim, action: ActionId) -> Vec<ActionId> {
    let (content, veins) = (&sim.content, &sim.world.veins);
    if veins.leave || veins.open.is_empty() {
        return Vec::new();
    }
    let def = content.actions.get(action);
    if let Some(mine) = def.seeks {
        return veins
            .open
            .contains_key(&mine)
            .then_some(mine)
            .into_iter()
            .collect();
    }
    if def.face.is_none() {
        return Vec::new();
    }
    let mut ores = ores(content, action);
    ores.retain(|id| veins.open.contains_key(id) && looked_for(&sim.world, *id));
    ores.reverse();
    ores
}

/// The vein of `action` is mined now, or passed over for want of `room`, which
/// is told the first time.
pub(crate) fn passed(world: &mut World, action: ActionId, room: bool, sink: &mut dyn Sink) {
    if room {
        world.veins.full.remove(&action);
    } else if world.veins.full.insert(action) {
        sink.push(Event::Vein(VeinEvent::NoRoom { action }));
    }
}

/// The rock face that work of `action` is at: its own, that of the vein it
/// mines, or that of the vein it looks for.
pub(crate) fn face(content: &Content, action: ActionId) -> Option<ActionId> {
    let def = content.actions.get(action);
    if def.face.is_some() {
        return Some(action);
    }
    let mine = def.seeks.unwrap_or(action);
    content.actions.get(mine).vein.as_ref().map(|v| v.of)
}

/// Whether `action` mines a vein, and none is open.
pub(crate) fn is_dry(sim: &Sim, action: ActionId) -> bool {
    let def = sim.content.actions.get(action);
    def.vein.is_some() && at(&sim.world, action).is_none()
}

/// Mining took `n` from the vein of `action`. Whether that was the last of a pure seam.
pub(crate) fn taken(world: &mut World, action: ActionId, n: u32, sink: &mut dyn Sink) -> bool {
    let Some(vein) = world.veins.open.get_mut(&action) else {
        return false;
    };
    let count = n.min(vein.left);
    vein.left -= count;
    let dry = vein.left == 0;
    let pure = dry && vein.pure;
    sink.push(Event::Vein(VeinEvent::Taken { action, count }));
    if dry {
        world.veins.open.remove(&action);
        world.veins.full.remove(&action);
        sink.push(Event::Vein(VeinEvent::Dry { action }));
    }
    pure
}

/// Looks for the ore that `action` mines, or not. `false` if it has no veins.
pub(crate) fn look(content: &Content, world: &mut World, action: ActionId, on: bool) -> bool {
    let known = action.0 < content.actions.len();
    if !known || content.actions.get(action).vein.is_none() {
        return false;
    }
    if on {
        world.veins.skip.remove(&action);
    } else {
        world.veins.skip.insert(action);
    }
    true
}

/// Opens the first two ores' veins, partly mined, some found before; the second is a pure
/// seam.
#[cfg(feature = "cheats")]
pub(crate) fn cheat(sim: &mut Sim) {
    let content = std::sync::Arc::clone(&sim.content);
    let faces = content.actions.iter().filter(|(_, def)| def.face.is_some());
    for (n, mine) in (1u32..).zip(faces.flat_map(|(face, _)| ores(&content, face)).take(2)) {
        let size = 40 + 12 * n;
        let vein = Vein {
            cap: Ql(45 * Ql::SCALE),
            left: size * 2 / 3,
            size,
            pure: n == 2 && has_seams(&content, mine),
        };
        sim.world.veins.open.insert(mine, vein);
        sim.world.veins.found.insert(mine, 3 * n);
    }
}

/// A vein, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeinDto {
    /// Its cap, in ten-thousandths.
    pub cap: u32,
    /// The ore left.
    pub left: u32,
    /// The ore it had.
    pub size: u32,
    /// Whether it is a pure seam; no vein of an older save is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pure: bool,
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VeinsDto {
    /// The veins open, by the id of the action that mines each.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub open: BTreeMap<String, VeinDto>,
    /// How many were ever found, by the same ids.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub found: BTreeMap<String, u32>,
    /// Attempts since the last find.
    pub turns: u32,
    /// Whether veins are left for the player.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub leave: bool,
    /// The ores not looked for.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub skip: BTreeSet<String>,
    /// The ores passed over for want of room, told already.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub full: BTreeSet<String>,
    /// Caskets and the trail.
    #[serde(skip_serializing_if = "CasketsDto::is_none")]
    pub caskets: CasketsDto,
}

impl SavePart for Veins {
    type Dto = VeinsDto;

    fn to_dto(&self, content: &Content) -> VeinsDto {
        let name = |a: &ActionId| content.actions.names.name(*a).to_owned();
        let open = self.open.iter().map(|(a, v)| {
            let row = VeinDto {
                cap: v.cap.0,
                left: v.left,
                size: v.size,
                pure: v.pure,
            };
            (name(a), row)
        });
        VeinsDto {
            open: open.collect(),
            found: self.found.iter().map(|(a, n)| (name(a), *n)).collect(),
            turns: self.turns,
            leave: self.leave,
            skip: self.skip.iter().map(name).collect(),
            full: self.full.iter().map(name).collect(),
            caskets: self.caskets.to_dto(content),
        }
    }

    fn from_dto(dto: VeinsDto, load: &mut Loader<'_>) -> Veins {
        let mut veins = Veins {
            turns: dto.turns,
            leave: dto.leave,
            ..Veins::default()
        };
        for (name, row) in dto.open {
            match load.action(&name) {
                Some(action) if row.left > 0 => {
                    let size = row.size.clamp(1, MOST);
                    let vein = Vein {
                        cap: Ql(row.cap).min(CAP_MOST),
                        left: row.left.min(size),
                        size,
                        pure: row.pure,
                    };
                    veins.open.insert(action, vein);
                }
                Some(_) => {}
                None => load.orphan(format!("vein:{name}"), &row),
            }
        }
        for (name, n) in dto.found {
            match load.action(&name) {
                Some(action) => {
                    veins.found.insert(action, n);
                }
                None => load.orphan(format!("veins_found:{name}"), &n),
            }
        }
        // An ore that is gone is not looked for in any case.
        veins.skip = dto.skip.iter().filter_map(|n| load.action(n)).collect();
        veins.full = dto.full.iter().filter_map(|n| load.action(n)).collect();
        veins.caskets = Caskets::from_dto(dto.caskets, load);
        veins
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read.
pub(crate) fn adopt(dto: &mut VeinsDto, kind: &str, id: &str, text: &str) -> bool {
    match kind {
        "vein" => ron::from_str(text).is_ok_and(|row| {
            dto.open.entry(id.to_owned()).or_insert(row);
            true
        }),
        "veins_found" => ron::from_str(text).is_ok_and(|n| {
            dto.found.entry(id.to_owned()).or_insert(n);
            true
        }),
        _ => crate::caskets::adopt(&mut dto.caskets, kind, id, text),
    }
}
