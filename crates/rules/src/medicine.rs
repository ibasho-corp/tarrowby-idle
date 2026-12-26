//! The medicine bag (ticket 0342, `docs/design/combat.md` §7): dressings,
//! salves and tonics used by themselves in a fight and after one.
//!
//! An item with a `cure` part is one of three kinds ([`CureKind`]). A
//! **dressing** takes wounds away at once when a blow brings them to the
//! player's line, and keeps the hands busy a while: no other goes on until
//! they are free. A **salve** goes on after a kill and makes wounds heal
//! faster while there are any. A **tonic** is drunk as a foe comes, and helps
//! while the character fights.
//!
//! ```text
//! heals = the cure's x (0.6 + 0.8 x quality / 100) x (0.8 + 0.5 x skill / 100)     one floor
//!         half as much when d[0] misses success(skill - the cure's level)
//! gives = the cure's mods x (50 + quality), so a half to one and a half of
//!         what they do at quality 50
//! ```
//!
//! Each dressing and salve draws exactly [`CURE_DRAWS`] from `rng.world`.
//! Nothing here is asked on a clock: [`tend`] is called where something
//! changed (a blow, a kill, a foe, a rest, the hands free again).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::body;
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::item::{CureDef, CureKind};
use crate::event::{Event, Sink};
use crate::ids::{ItemId, SkillId};
use crate::luck::{CURE_DRAWS, draws, ppb_hit};
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart, TimerDto};
use crate::sim::Sim;
use crate::state::{Activity, Pick as Take, Rarity, StackKey, World};
use crate::time::Hooks;
use crate::units::{Chance, Dec, Mult, Pts, Ql, Steps, apply_mults};
use crate::work::check::{chance, margin};
use crate::work::gain::{self, Basis, Gains, Lesson};

/// The kinds, as the bag lists them.
pub const KINDS: [CureKind; 3] = [CureKind::Dressing, CureKind::Salve, CureKind::Tonic];
/// The wounds the player may have a dressing used at.
pub const LINES: [u8; 3] = [30, 50, 65];
/// The one it is until the player says.
pub const LINE: u8 = 50;
/// The text key of a cure refused because the hands are busy with the last.
pub const REFUSED_HANDS_BUSY: &str = "refused.hands_busy";
/// The text key of a salve refused because one is at work.
pub const REFUSED_SALVE_ON: &str = "refused.salve_on";
/// The text key of a tonic refused because the same one is at work.
pub const REFUSED_TONIC_ON: &str = "refused.tonic_on";
/// The text key of a cure refused because there is nothing to heal.
pub const REFUSED_UNHURT: &str = "refused.unhurt";

/// Which cure of a kind is used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    /// The one that does most.
    #[default]
    Best,
    /// None.
    None,
    /// This one alone.
    Item(ItemId),
}

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MedicineCmd {
    /// Which cure of a kind to use by itself.
    Pick {
        /// The kind.
        kind: CureKind,
        /// Which.
        pick: Pick,
    },
    /// The wounds from which a dressing is used: one of [`LINES`].
    Line(u8),
    /// Uses one now, in a fight or out of it.
    Use(ItemId),
}

/// A salve or a tonic at work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dose {
    /// The item.
    pub item: ItemId,
    /// Its quality.
    pub ql: Ql,
    /// Until it is over: a salve's runs while there are wounds, a tonic's
    /// while the character fights.
    pub left: Countdown,
}

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Medicine {
    /// What the player said of each kind; [`Medicine::pick`] for one not here.
    pub picks: BTreeMap<CureKind, Pick>,
    /// The wounds the player said a dressing is used at.
    pub line: Option<u8>,
    /// Until the hands are free for the next dressing.
    pub hands: Option<Countdown>,
    /// The salve and the tonic at work.
    pub on: BTreeMap<CureKind, Dose>,
}

impl Medicine {
    /// Which cure of `kind` is used: the best, but no tonic, until the player
    /// says.
    #[must_use]
    pub fn pick(&self, kind: CureKind) -> Pick {
        let said = self.picks.get(&kind).copied();
        said.unwrap_or(match kind {
            CureKind::Tonic => Pick::None,
            _ => Pick::Best,
        })
    }

    /// The wounds from which a dressing is used.
    #[must_use]
    pub fn line(&self) -> Ql {
        Ql(u32::from(self.line.unwrap_or(LINE)) * Ql::SCALE)
    }
}

/// What happened in this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum MedicineEvent {
    /// A cure was used.
    Used {
        /// Its kind.
        kind: CureKind,
        /// The item.
        item: ItemId,
        /// The wounds a dressing took away.
        heals: Ql,
        /// Whether it went on well: a dressing that didn't heals half.
        well: bool,
    },
    /// The last of what the player has used by itself is gone.
    Out {
        /// Its kind.
        kind: CureKind,
        /// The item that was the last.
        item: ItemId,
    },
}

/// The bag's tuning as content writes it (`tuning/medicine.ron`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawMedicine {
    /// The skill dressings use and raise.
    #[serde(default)]
    pub dressing: Option<String>,
    /// The skill salves use and raise.
    #[serde(default)]
    pub salve: Option<String>,
    /// How long a dressing keeps the hands busy.
    #[serde(default)]
    pub busy: Option<Dec<Steps>>,
    /// The wounds from which a salve is worth it, and a rest's dressing.
    #[serde(default)]
    pub from: Option<Dec<Ql>>,
    /// What a dressing teaches.
    #[serde(default)]
    pub dressing_gain: Option<Dec<Pts>>,
    /// What a salve teaches.
    #[serde(default)]
    pub salve_gain: Option<Dec<Pts>>,
}

/// The bag's tuning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MedicineTuning {
    /// The skill dressings use and raise.
    pub dressing: Option<SkillId>,
    /// The skill salves use and raise.
    pub salve: Option<SkillId>,
    /// How long a dressing keeps the hands busy, in steps (at least 1).
    pub busy: u32,
    /// The wounds from which a salve is worth it, and a rest's dressing.
    pub from: Ql,
    /// What a dressing teaches.
    pub dressing_gain: Pts,
    /// What a salve teaches.
    pub salve_gain: Pts,
}

impl Default for MedicineTuning {
    fn default() -> MedicineTuning {
        MedicineTuning {
            dressing: None,
            salve: None,
            busy: 90 * 60,
            from: Ql(20 * Ql::SCALE),
            dressing_gain: Pts(100_000),
            salve_gain: Pts(300_000),
        }
    }
}

/// Builds `raw`.
pub fn resolve_tuning(raw: &RawMedicine, at: &Origin, cx: &mut Cx) -> MedicineTuning {
    let d = MedicineTuning::default();
    let skill = |cx: &mut Cx, s: &Option<String>| s.as_ref().map(|s| cx.skill(at, s));
    MedicineTuning {
        dressing: skill(cx, &raw.dressing),
        salve: skill(cx, &raw.salve),
        busy: raw.busy.map_or(d.busy, |s| s.0.clamp_u32().max(1)),
        from: Cx::or(raw.from.as_ref(), d.from),
        dressing_gain: Cx::or(raw.dressing_gain.as_ref(), d.dressing_gain),
        salve_gain: Cx::or(raw.salve_gain.as_ref(), d.salve_gain),
    }
}

/// When [`tend`] is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// A blow landed, or the hands are free again in a fight.
    Blow,
    /// A foe died.
    Kill,
    /// A foe came.
    Foe,
    /// The character steps back to rest, or got up again after a fall.
    Rest,
}

/// The skill cures of `kind` use, and what one teaches.
fn trade(tuning: &MedicineTuning, kind: CureKind) -> Option<(SkillId, Pts)> {
    match kind {
        CureKind::Dressing => Some((tuning.dressing?, tuning.dressing_gain)),
        CureKind::Salve => Some((tuning.salve?, tuning.salve_gain)),
        CureKind::Tonic => None,
    }
}

/// How well the character uses cures of `kind`: the skill, with its parent's
/// and its first characteristic's help.
fn eff(content: &Content, world: &World, kind: CureKind) -> Pts {
    let Some((skill, _)) = trade(&content.tuning.medicine, kind) else {
        return Pts::ZERO;
    };
    let core = &content.tuning.core;
    let def = content.skills.get(skill);
    let parent = def.parent.map_or(0, |p| {
        let by = core.parent_divisor;
        world.skill(p).0.checked_div(by).unwrap_or(0)
    });
    let help = def.chars.first().map_or(Pts::ZERO, |&(ch, _)| {
        let points = world.char(ch);
        core.char_bonus.at(i64::from(points.0))
    });
    let parts = [parent, help.0];
    Pts(parts
        .iter()
        .fold(world.skill(skill).0, |a, p| a.saturating_add(*p)))
}

/// The chance a cure is used well.
#[must_use]
pub fn odds(content: &Content, world: &World, cure: &CureDef) -> Chance {
    let by = margin(eff(content, world, cure.kind), cure.level);
    chance(&content.tuning.core, by, false)
}

/// The wounds the dressing `cure` of quality `ql` takes away when it goes on
/// well.
#[must_use]
pub fn heals(content: &Content, world: &World, cure: &CureDef, ql: Ql) -> Ql {
    let part = |of: u32, whole: u32, most: u32| {
        u32::try_from(u64::from(of) * u64::from(most) / u64::from(whole)).unwrap_or(u32::MAX)
    };
    let skill = eff(content, world, cure.kind).0.min(Pts::MAX.0);
    let by_ql = Mult(6_000 + part(ql.0, Ql::MAX.0, 8_000));
    let by_skill = Mult(8_000 + part(skill, Pts::MAX.0, 5_000));
    let heals = apply_mults(u64::from(cure.heals.0), &[by_ql, by_skill]);
    Ql(u32::try_from(heals).unwrap_or(u32::MAX)).min(Ql::MAX)
}

/// How many times the mods of a cure of quality `ql` count: 100 at quality
/// 50, 50 at 0 and 150 at 100.
#[must_use]
pub fn times(ql: Ql) -> i64 {
    50 + i64::from(ql.0 / Ql::SCALE)
}

/// What a cure of quality `ql` comes to, to tell the best: a dressing's
/// wounds by its odds, else how hard it is to make and its quality.
fn worth(content: &Content, world: &World, cure: &CureDef, ql: Ql) -> (u64, Ql) {
    let much = match cure.kind {
        CureKind::Dressing => {
            // Half of it is sure.
            let sure = u64::from(Chance::ONE.0) + u64::from(odds(content, world, cure).0);
            u64::from(heals(content, world, cure, ql).0) * sure
        }
        _ => u64::from(cure.level.0),
    };
    (much, ql)
}

/// The stack the next cure of `kind` comes from: of what the player picked,
/// the best not locked, then the lowest key.
#[must_use]
pub fn next(content: &Content, world: &World, kind: CureKind) -> Option<(StackKey, Ql)> {
    let pick = world.medicine.pick(kind);
    let fits = |key: &StackKey| match pick {
        Pick::Best => true,
        Pick::None => false,
        Pick::Item(item) => key.item == item,
    };
    let mut best: Option<((u64, Ql), StackKey, Ql)> = None;
    for (key, stack) in world.bank.stacks_of_all(&content.uses.cures) {
        let cure = content.items.get(key.item).cure.as_ref();
        let Some(cure) = cure.filter(|c| c.kind == kind && fits(&key)) else {
            continue;
        };
        // A rare one is only used when the player asks.
        let free = !stack.locked && key.rarity == Rarity::Common;
        let Some(ql) = stack.peek(1, Take::Best).filter(|_| free) else {
            continue;
        };
        let worth = worth(content, world, cure, ql);
        if best.as_ref().is_none_or(|(most, ..)| worth > *most) {
            best = Some((worth, key, ql));
        }
    }
    best.map(|(_, key, ql)| (key, ql))
}

/// How many of `kind` are left to use by themselves.
#[must_use]
pub fn left(content: &Content, world: &World, kind: CureKind) -> u64 {
    let pick = world.medicine.pick(kind);
    let fits = |item: ItemId| match pick {
        Pick::Best => true,
        Pick::None => false,
        Pick::Item(own) => item == own,
    };
    let held = world
        .bank
        .stacks_of_all(&content.uses.cures)
        .filter(|(key, s)| {
            let cure = content.items.get(key.item).cure.as_ref();
            let free = !s.locked && key.rarity == Rarity::Common;
            free && cure.is_some_and(|c| c.kind == kind) && fits(key.item)
        });
    held.map(|(_, s)| s.count).sum()
}

/// The dressings used by themselves in a fight: the wounds one of the best takes
/// away on average, the steps it keeps the hands busy, and how many are left.
#[must_use]
pub fn dressings(content: &Content, world: &World) -> (Ql, u32, u64) {
    let kind = CureKind::Dressing;
    let best = next(content, world, kind);
    let cure = best.and_then(|(key, ql)| Some((content.items.get(key.item).cure.as_ref()?, ql)));
    let busy = content.tuning.medicine.busy;
    let Some((cure, ql)) = cure else {
        return (Ql::ZERO, busy, 0);
    };
    // Half of it is sure.
    let one = u64::from(Chance::ONE.0);
    let sure = one + u64::from(odds(content, world, cure).0).min(one);
    let heals = u64::from(heals(content, world, cure, ql).0) * sure / (2 * one);
    let heals = Ql(u32::try_from(heals).unwrap_or(u32::MAX));
    (heals, busy, left(content, world, kind))
}

/// What the salve and the tonic at work give, each modifier with its times.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    world.medicine.on.values().flat_map(|dose| {
        let cure = content.items.get(dose.item).cure.iter();
        let times = times(dose.ql);
        cure.flat_map(move |c| c.mods.iter().map(move |m| (m, times)))
    })
}

/// Uses what is due by itself at `moment`: a dressing at the player's line, a
/// salve while it is worth it and none is on, a tonic with none at work.
pub(crate) fn tend(content: &Content, world: &mut World, moment: Moment, sink: &mut dyn Sink) {
    let wounds = world.body.wounds;
    let from = content.tuning.medicine.from;
    let free = world.medicine.hands.is_none();
    let on = |world: &World, kind| world.medicine.on.contains_key(&kind);
    // A fight begun with a rest or a wait: its first foe comes later.
    let waits = matches!(&world.activity, Activity::Fighting(f) if f.foe.is_none());
    let kind = match moment {
        _ if wounds >= Ql::MAX => return,
        Moment::Blow if free && wounds >= world.medicine.line() => CureKind::Dressing,
        Moment::Foe if !waits && !on(world, CureKind::Tonic) => CureKind::Tonic,
        Moment::Kill | Moment::Rest if wounds >= from && !on(world, CureKind::Salve) => {
            CureKind::Salve
        }
        _ => return,
    };
    if let Some((key, _)) = next(content, world, kind) {
        apply_one(content, world, key, sink);
        if next(content, world, kind).is_none() {
            let item = key.item;
            sink.push(Event::Medicine(MedicineEvent::Out { kind, item }));
        }
    }
}

/// Uses one of the stack of `key`, which holds a cure.
fn apply_one(content: &Content, world: &mut World, key: StackKey, sink: &mut dyn Sink) {
    let Some(cure) = &content.items.get(key.item).cure else {
        return;
    };
    let odds = odds(content, world, cure);
    let level = cure.level;
    let ql = world.bank.take(key, 1);
    sink.push(Event::Used { key, count: 1 });
    let kind = cure.kind;
    let mut well = true;
    let mut healed = Ql::ZERO;
    if kind != CureKind::Tonic {
        let d = draws::<CURE_DRAWS>(&mut world.rng.world).0;
        well = ppb_hit(d[0], odds);
    }
    if kind == CureKind::Dressing {
        let heals = heals(content, world, cure, ql);
        healed = if well { heals } else { Ql(heals.0 / 2) };
        healed = healed.min(world.body.wounds);
        world.body.wounds = world.body.wounds.sub_floor(healed);
        world.medicine.hands = Some(Countdown::new(content.tuning.medicine.busy));
    } else {
        // A salve put on badly lasts half as long.
        let lasts = if well { cure.lasts } else { cure.lasts / 2 };
        let dose = Dose {
            item: key.item,
            ql,
            left: Countdown::new(lasts.max(1)),
        };
        world.medicine.on.insert(kind, dose);
    }
    if let Some((skill, base_gain)) = trade(&content.tuning.medicine, kind) {
        let basis = Basis {
            base_gain,
            // What one teaches is written whole: ten seconds of work.
            steps: 600,
            skill: world.skill(skill),
            fail_gain: content.skills.get(skill).fail_gain,
            lesson: Lesson::Work(level),
        };
        let fed = body::gain_mults(content, world);
        let by = gain::per_attempt(&content.tuning.core, &basis, odds, well, &fed);
        let gains = Gains {
            skill: by,
            pre_tool: by,
            lesson: basis.lesson,
        };
        gain::award(content, world, skill, None, gains, sink);
    }
    sink.push(Event::Medicine(MedicineEvent::Used {
        kind,
        item: key.item,
        heals: healed,
        well,
    }));
}

/// This system's clocks in the time loop: the hands, and what is at work.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// Whether the clock of a cure of `kind` at work runs.
const fn runs(world: &World, kind: CureKind) -> bool {
    match kind {
        CureKind::Tonic => matches!(world.activity, Activity::Fighting(_)),
        _ => world.body.wounds.0 > 0,
    }
}

fn next_due(sim: &Sim) -> u64 {
    let world = &sim.world;
    let hands = world.medicine.hands.map(|h| h.remaining());
    let on = world.medicine.on.iter();
    let on = on.filter(|(kind, d)| runs(world, **kind) || d.left.ready());
    let all = on.map(|(_, d)| d.left.remaining()).chain(hands);
    all.min().map_or(u64::MAX, u64::from)
}

fn elapse(sim: &mut Sim, n: u64) {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    let running = KINDS.map(|kind| (kind, runs(&sim.world, kind)));
    let bag = &mut sim.world.medicine;
    if let Some(hands) = &mut bag.hands {
        hands.advance(n);
    }
    for (kind, _) in running.into_iter().filter(|(_, runs)| *runs) {
        if let Some(dose) = bag.on.get_mut(&kind) {
            dose.left.advance(n);
        }
    }
}

/// What has run out ends; hands free again in a fight dress wounds that are
/// still at the line.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    let bag = &mut sim.world.medicine;
    bag.on.retain(|_, dose| !dose.left.ready());
    if bag.hands.is_some_and(|h| h.ready()) {
        bag.hands = None;
        if matches!(sim.world.activity, Activity::Fighting(_)) {
            tend(&sim.content, &mut sim.world, Moment::Blow, sink);
        }
    }
}

/// Applies `cmd`: what the player picks must be a cure of its kind, and a
/// tonic has no best.
pub(crate) fn apply(sim: &mut Sim, cmd: &MedicineCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = std::sync::Arc::clone(&sim.content);
    let cure = |item: ItemId| {
        let known = item.0 < content.items.len();
        let cure = known.then(|| content.items.get(item).cure.as_ref());
        cure.flatten().ok_or(Refusal::Unknown)
    };
    match *cmd {
        MedicineCmd::Pick { kind, pick } => {
            let fits = match pick {
                Pick::Best => kind != CureKind::Tonic,
                Pick::None => true,
                Pick::Item(item) => cure(item)?.kind == kind,
            };
            if !fits {
                return Err(Refusal::Unknown);
            }
            sim.world.medicine.picks.insert(kind, pick);
            Ok(())
        }
        MedicineCmd::Line(at) => {
            if !LINES.contains(&at) {
                return Err(Refusal::Unknown);
            }
            sim.world.medicine.line = Some(at);
            Ok(())
        }
        MedicineCmd::Use(item) => {
            let kind = cure(item)?.kind;
            let world = &mut sim.world;
            if matches!(world.activity, Activity::Dead { .. }) {
                return Err(Refusal::Busy);
            }
            if kind != CureKind::Tonic && world.body.wounds == Ql::ZERO {
                return Err(Refusal::Rule(REFUSED_UNHURT));
            }
            if kind == CureKind::Dressing && world.medicine.hands.is_some() {
                return Err(Refusal::Rule(REFUSED_HANDS_BUSY));
            }
            // One at a time, so a salve teaches as fast as wounds heal.
            if kind == CureKind::Salve && world.medicine.on.contains_key(&kind) {
                return Err(Refusal::Rule(REFUSED_SALVE_ON));
            }
            // A second of the same would only throw the first away.
            let on = world.medicine.on.get(&kind);
            if on.is_some_and(|dose| dose.item == item) {
                return Err(Refusal::Rule(REFUSED_TONIC_ON));
            }
            let stacks = world.bank.stacks_of(item);
            let held = stacks.filter(|(_, s)| s.count > 0 && !s.locked);
            let best = held.max_by_key(|(_, s)| s.ql()).map(|(key, _)| key);
            let key = best.ok_or(Refusal::NoInputs(item))?;
            apply_one(&content, world, key, sink);
            Ok(())
        }
    }
}

/// The stack of `item` [`MedicineCmd::Use`] takes from, for the bag's page.
#[must_use]
pub fn held(world: &World, item: ItemId) -> (u64, Ql) {
    let own = world.bank.stacks_of(item).filter(|(_, s)| s.count > 0);
    own.fold((0, Ql::ZERO), |(n, ql), (_, s)| {
        (n + s.count, ql.max(s.peek(1, Take::Best).unwrap_or(ql)))
    })
}

/// A salve or a tonic at work, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoseDto {
    /// The item id.
    pub item: String,
    /// Its quality.
    pub ql: u32,
    /// Until it is over.
    pub left: TimerDto,
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MedicineDto {
    /// What is used of each kind, by its name: `best`, `none` or an item id
    /// after `item:`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<String, String>,
    /// The wounds a dressing is used at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u8>,
    /// Until the hands are free.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hands: Option<TimerDto>,
    /// The salve and the tonic at work, by kind.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub on: BTreeMap<String, DoseDto>,
}

/// The saved name of `kind`.
#[must_use]
pub const fn name(kind: CureKind) -> &'static str {
    match kind {
        CureKind::Dressing => "dressing",
        CureKind::Salve => "salve",
        CureKind::Tonic => "tonic",
    }
}

/// The kind of a saved name.
fn kind_of(saved: &str) -> Option<CureKind> {
    KINDS.into_iter().find(|&kind| name(kind) == saved)
}

impl SavePart for Medicine {
    type Dto = MedicineDto;

    fn to_dto(&self, content: &Content) -> MedicineDto {
        let item = |item: ItemId| content.items.names.name(item).to_owned();
        let picks = self.picks.iter().map(|(&kind, pick)| {
            let said = match *pick {
                Pick::Best => "best".to_owned(),
                Pick::None => "none".to_owned(),
                Pick::Item(own) => format!("item:{}", item(own)),
            };
            (name(kind).to_owned(), said)
        });
        let on = self.on.iter().map(|(&kind, dose)| {
            let dose = DoseDto {
                item: item(dose.item),
                ql: dose.ql.0,
                left: TimerDto::of(dose.left),
            };
            (name(kind).to_owned(), dose)
        });
        MedicineDto {
            picks: picks.collect(),
            line: self.line,
            hands: self.hands.map(TimerDto::of),
            on: on.collect(),
        }
    }

    fn from_dto(dto: MedicineDto, load: &mut Loader<'_>) -> Medicine {
        let mut bag = Medicine {
            line: dto.line.filter(|at| LINES.contains(at)),
            hands: dto.hands.filter(|t| t.length > 0).map(TimerDto::countdown),
            ..Medicine::default()
        };
        for (kind, said) in dto.picks {
            let own = said.strip_prefix("item:").map(|id| load.item(id));
            let pick = match (said.as_str(), own) {
                ("best", _) => Some(Pick::Best),
                ("none", _) => Some(Pick::None),
                (_, Some(Some(item))) => Some(Pick::Item(item)),
                _ => None,
            };
            match kind_of(&kind).zip(pick) {
                Some((kind, pick)) => {
                    bag.picks.insert(kind, pick);
                }
                None => load.orphan(format!("medicine_pick:{kind}"), &said),
            }
        }
        for (kind, dose) in dto.on {
            let found = kind_of(&kind).zip(load.item(&dose.item));
            let found = found.filter(|_| dose.left.length > 0);
            match found {
                Some((kind, item)) => {
                    let (ql, left) = (Ql(dose.ql).min(Ql::MAX), dose.left.countdown());
                    bag.on.insert(kind, Dose { item, ql, left });
                }
                None => load.orphan(format!("medicine_on:{kind}"), &dose),
            }
        }
        bag
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read.
pub(crate) fn adopt(dto: &mut MedicineDto, kind: &str, id: &str, text: &str) -> bool {
    match kind {
        "medicine_pick" => ron::from_str(text).is_ok_and(|said| {
            dto.picks.entry(id.to_owned()).or_insert(said);
            true
        }),
        "medicine_on" => ron::from_str(text).is_ok_and(|dose| {
            dto.on.entry(id.to_owned()).or_insert(dose);
            true
        }),
        _ => false,
    }
}
