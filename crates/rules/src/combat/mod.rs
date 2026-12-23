//! Combat (`docs/architecture.md` §10.5): idle auto-combat in an area.
//!
//! `FightCmd::Engage` picks an area (and a creature, or any of the area's)
//! and the character fights there until the player stops, flees, or the
//! fight stops by itself. Two swing clocks run while a foe stands: the
//! character's (its weapon's swing time) and the foe's (its creature's).
//! Each swing is a skill check through the action engine's chance table
//! (§9.3, `swing.rs`): the character's effective weapon skill against the
//! foe's defense, the foe's attack against the character's defense. Hits
//! add wounds; a foe at its `wounds_max` dies, rolls its loot into the bank
//! (`crate::loot`) and the next one comes after its `respawn` (`spawn.rs`).
//! A shield in the off hand may block a blow that would have hit.
//! The character's wounds heal on the body's clock (`body.rs`).
//!
//! Thresholds are checked right after the swing that changed them (§4.4,
//! invariant 3): at `flee_at` wounds the character flees (the fight stops),
//! at 100 it dies (`Activity::Dead`, gear worn a little, nothing lost: D04).
//!
//! The fight's clocks run in the activity's slot of the time loop
//! (`work::HOOKS`, which hands a fight to [`next_due`], [`elapse`] and
//! [`fire`]). Slice (ticket 0208): Normal mode only, no armour slots,
//! fixed drops, natural healing only; modes, armour, corpses and auto-heal
//! are ticket T24's, focus and stances T47's.

pub mod spawn;
pub mod swing;

use std::borrow::Cow;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::body;
use crate::buffs;
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::event::{Event, Sink, StopReason};
use crate::gear;
pub use crate::gear::{shield, weapon};
use crate::ids::{AreaId, CreatureId, PrefixId, SkillId};
use crate::improve;
use crate::loot;
use crate::mods::{Modifier, RawModifier};
pub(crate) use crate::mods::{char_mods, fold};
use crate::records;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, TimerDto};
use crate::sim::Sim;
use crate::state::{Activity, World};
use crate::units::{Chance, Curve, Dec, Mult, Pts, Ql, Steps, Wounds};

/// The text key of a fight stopped because the character fled at the
/// tuning's `flee_at` wounds.
pub const STOPPED_FLED: &str = "stopped.fled";
/// The text key of a fight stopped because no weapon is left to swing.
pub const STOPPED_NO_WEAPON: &str = "stopped.no_weapon";
/// The text key of an `Engage` refused for want of a weapon.
pub const REFUSED_NO_WEAPON: &str = "refused.no_weapon";
/// The text key of an `Engage` refused because the character's wounds are
/// at the flee line already.
pub const REFUSED_TOO_WOUNDED: &str = "refused.too_wounded";
/// The text key of a `Flee` refused because there is no fight.
pub const REFUSED_NOT_FIGHTING: &str = "refused.not_fighting";
/// The text key of an `Engage` refused because the creature doesn't live
/// in the area.
pub const REFUSED_NOT_IN_AREA: &str = "refused.not_in_area";

/// What the player asks of the fight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightCmd {
    /// Fight in `area`: always `creature` when given, else any of the
    /// area's by weight. Replaces what the character was doing.
    Engage {
        /// The area.
        area: AreaId,
        /// The one creature to fight, or `None` for any of the area's.
        creature: Option<CreatureId>,
    },
    /// Step out of the fight (the same as `Stop` while fighting).
    Flee,
}

/// How the character fights. The slice has Normal only; Aggressive and
/// Defensive come with ticket T24 (at Fighting 5 and 15).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightMode {
    /// Balanced: trains Normal fighting.
    #[default]
    Normal,
}

impl FightMode {
    /// The mode's saved name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            FightMode::Normal => "normal",
        }
    }

    /// The mode of a saved name.
    #[must_use]
    pub fn of(name: &str) -> Option<FightMode> {
        match name {
            "normal" => Some(FightMode::Normal),
            _ => None,
        }
    }
}

/// A fight: the area, what it is fought for, the character's swing clock
/// and the foe standing (or the wait for the next).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    /// The area fought in.
    pub area: AreaId,
    /// The one creature fought, or `None` for any of the area's.
    pub pick: Option<CreatureId>,
    /// How the character fights.
    pub mode: FightMode,
    /// The character's swing: its length fixed when it started (§4.4,
    /// invariant 5). It runs only while a foe stands.
    pub swing: Countdown,
    /// The foe standing, or `None` while the next one comes.
    pub foe: Option<Foe>,
    /// Until the next foe comes (runs only while no foe stands).
    pub between: Countdown,
}

/// The creature being fought.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foe {
    /// Its creature.
    pub creature: CreatureId,
    /// Its prefix, if it came with one.
    pub prefix: Option<PrefixId>,
    /// Its wounds: at its creature's `wounds_max` it dies.
    pub wounds: Wounds,
    /// Its swing.
    pub swing: Countdown,
}

/// What happened in a fight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum CombatEvent {
    /// A foe came.
    Spawned {
        /// Its creature.
        creature: CreatureId,
        /// Its prefix.
        prefix: Option<PrefixId>,
    },
    /// The character swung.
    Swung {
        /// Whether it hit.
        hit: bool,
        /// Whether the hit was critical.
        crit: bool,
        /// The wounds it dealt.
        damage: Ql,
    },
    /// The foe swung.
    Struck {
        /// Whether it hit.
        hit: bool,
        /// Whether the hit was critical.
        crit: bool,
        /// Whether it would have hit, but the shield took it all.
        blocked: bool,
        /// The wounds it dealt.
        damage: Ql,
    },
    /// The foe died.
    Killed {
        /// Its creature.
        creature: CreatureId,
        /// Its prefix.
        prefix: Option<PrefixId>,
    },
    /// The character fled at the flee line.
    Fled,
    /// The character died.
    Died {
        /// What killed it.
        creature: CreatureId,
    },
}

/// The combat tuning as content writes it (`tuning/combat.ron`), skills
/// and characteristics by string id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCombat {
    /// The parent of every fight mode, trained by every swing.
    #[serde(default)]
    pub fighting: Option<String>,
    /// Normal mode's skill, trained by its swings.
    #[serde(default)]
    pub normal: Option<String>,
    /// What Fighting's level is divided by in a swing's check and in the
    /// character's defense (10 if not written).
    #[serde(default)]
    pub fighting_divisor: Option<u32>,
    /// The character's defense before Fighting and characteristics.
    #[serde(default)]
    pub defense: Option<Dec<Pts>>,
    /// A swing's gain per ten seconds of swing time.
    #[serde(default)]
    pub base_gain: Option<Dec<Pts>>,
    /// The chance a hit is critical.
    #[serde(default)]
    pub crit: Option<Dec<Chance>>,
    /// A critical hit's damage multiplier.
    #[serde(default)]
    pub crit_mult: Option<Dec<Mult>>,
    /// A weapon's damage by its quality.
    #[serde(default)]
    pub ql_damage: Option<Curve<Ql, Mult>>,
    /// The chance a shield blocks a blow that hits, by the effective skill
    /// with it (none if not written).
    #[serde(default)]
    pub block: Option<Curve<Pts, Chance>>,
    /// A block's gain per ten seconds of the blow's swing time.
    #[serde(default)]
    pub block_gain: Option<Dec<Pts>>,
    /// The wounds at which the character flees.
    #[serde(default)]
    pub flee_at: Option<Dec<Ql>>,
    /// How long a dead character is out.
    #[serde(default)]
    pub death: Option<Dec<Steps>>,
    /// The use dying is worth to each weapon and worn item.
    #[serde(default)]
    pub death_wear: Option<Dec<Steps>>,
    /// The wounds a character comes back from death with.
    #[serde(default)]
    pub wounds_after_death: Option<Dec<Ql>>,
    /// The weight of a foe coming with no prefix.
    #[serde(default)]
    pub plain_weight: Option<u32>,
    /// The quality of a drop whose loot row gives none.
    #[serde(default)]
    pub drop_ql: Option<Dec<Ql>>,
    /// The sets of armour: an id, how many pieces make it whole, and what a
    /// whole one gives.
    #[serde(default)]
    pub sets: Vec<(String, u32, Vec<RawModifier>)>,
}

/// A set of armour: what wearing enough of its pieces gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetDef {
    /// Its id, which its pieces name (`equip.armour.set`).
    pub id: String,
    /// The pieces that make it whole.
    pub pieces: u32,
    /// What it gives then.
    pub mods: Vec<Modifier>,
}

/// The combat tuning, built: swings, wounds, fleeing, death and drops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatTuning {
    /// The parent of every fight mode (`None`: nothing trains it).
    pub fighting: Option<SkillId>,
    /// Normal mode's skill.
    pub normal: Option<SkillId>,
    /// What Fighting's level is divided by in checks and defense.
    pub fighting_divisor: u32,
    /// The character's defense before Fighting and characteristics.
    pub defense: Pts,
    /// A swing's gain per ten seconds of swing time.
    pub base_gain: Pts,
    /// The chance a hit is critical.
    pub crit: Chance,
    /// A critical hit's damage multiplier.
    pub crit_mult: Mult,
    /// A weapon's damage by its quality.
    pub ql_damage: Curve<Ql, Mult>,
    /// The chance a shield blocks a blow that hits, by the effective skill
    /// with it.
    pub block: Curve<Pts, Chance>,
    /// A block's gain per ten seconds of the blow's swing time: more than a
    /// swing's, as blocks are few.
    pub block_gain: Pts,
    /// The wounds at which the character flees (above 0).
    pub flee_at: Ql,
    /// How long a dead character is out, in steps (at least 1).
    pub death: u32,
    /// The use dying is worth to each weapon and worn item (D04), in steps.
    pub death_wear: u32,
    /// The wounds a character comes back from death with.
    pub wounds_after_death: Ql,
    /// The weight of a foe coming with no prefix.
    pub plain_weight: u32,
    /// The quality of a drop whose loot row gives none.
    pub drop_ql: Ql,
    /// The sets of armour.
    pub sets: Vec<SetDef>,
}

impl CombatTuning {
    /// Fighting's divisor when content doesn't say.
    pub const FIGHTING_DIVISOR: u32 = 10;
    /// The flee line when content doesn't say: 70 wounds (design
    /// `combat.md` §7).
    pub const FLEE_AT: Ql = Ql(70 * Ql::SCALE);
    /// What dying wears gear by when content doesn't say: an hour's use.
    pub const DEATH_WEAR: u32 = 60 * 60 * 60;
    /// Death's length when content doesn't say: a minute (§8).
    pub const DEATH: u32 = 60 * 60;
}

impl Default for CombatTuning {
    /// The design's stand-ins (`docs/design/combat.md`), with no combat
    /// skills named.
    fn default() -> CombatTuning {
        CombatTuning {
            fighting: None,
            normal: None,
            fighting_divisor: Self::FIGHTING_DIVISOR,
            defense: Pts::points(10),
            base_gain: Pts(30_000),
            crit: Chance(50_000_000),
            crit_mult: Mult(16_000),
            ql_damage: Curve::flat(i64::from(Mult::SCALE)),
            block: Curve::flat(0),
            block_gain: Pts(30_000),
            flee_at: Self::FLEE_AT,
            death: Self::DEATH,
            death_wear: Self::DEATH_WEAR,
            wounds_after_death: Ql(50 * Ql::SCALE),
            plain_weight: 60,
            drop_ql: Ql(20 * Ql::SCALE),
            sets: Vec::new(),
        }
    }
}

/// Builds `raw`; a flee line of 0 (or past 100) and a crit multiplier
/// below 1 are problems.
pub fn resolve_tuning(raw: &RawCombat, at: &Origin, cx: &mut Cx) -> CombatTuning {
    let d = CombatTuning::default();
    let skill = |cx: &mut Cx, s: &Option<String>| s.as_ref().map(|s| cx.skill(at, s));
    let fighting = skill(cx, &raw.fighting);
    let normal = skill(cx, &raw.normal);
    let flee_at = Cx::or(raw.flee_at.as_ref(), d.flee_at);
    if flee_at == Ql::ZERO || flee_at > Ql::MAX {
        cx.error(at, None, "combat `flee_at` must be above 0 and at most 100");
    }
    let crit_mult = Cx::or(raw.crit_mult.as_ref(), d.crit_mult);
    if crit_mult < Mult::ONE {
        cx.error(at, None, "combat `crit_mult` must be at least 1");
    }
    let sets = raw.sets.iter().map(|(id, pieces, mods)| SetDef {
        id: id.clone(),
        pieces: (*pieces).max(1),
        mods: cx.mods(at, mods),
    });
    let sets = sets.collect();
    CombatTuning {
        sets,
        fighting,
        normal,
        fighting_divisor: raw.fighting_divisor.unwrap_or(d.fighting_divisor),
        defense: Cx::or(raw.defense.as_ref(), d.defense),
        base_gain: Cx::or(raw.base_gain.as_ref(), d.base_gain),
        crit: Cx::or(raw.crit.as_ref(), d.crit),
        crit_mult,
        ql_damage: raw.ql_damage.clone().unwrap_or(d.ql_damage),
        block: raw.block.clone().unwrap_or(d.block),
        block_gain: Cx::or(raw.block_gain.as_ref(), d.block_gain),
        flee_at,
        death: raw
            .death
            .as_ref()
            .map_or(d.death, |s| s.0.clamp_u32().max(1)),
        death_wear: raw.death_wear.map_or(d.death_wear, |s| s.0.clamp_u32()),
        wounds_after_death: Cx::or(raw.wounds_after_death.as_ref(), d.wounds_after_death)
            .min(Ql::MAX),
        plain_weight: raw.plain_weight.unwrap_or(d.plain_weight),
        drop_ql: Cx::or(raw.drop_ql.as_ref(), d.drop_ql),
    }
}

/// Applies `cmd`.
pub(crate) fn apply(sim: &mut Sim, cmd: &FightCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        FightCmd::Engage { area, creature } => engage(sim, area, creature, sink),
        FightCmd::Flee => match sim.world.activity {
            Activity::Fighting(_) => {
                leave(&sim.content, &mut sim.world);
                sim.world.activity = Activity::Idle;
                Ok(())
            }
            _ => Err(Refusal::Rule(REFUSED_NOT_FIGHTING)),
        },
    }
}

/// Whether the character can fight in `area` (for `creature`, or any)
/// now, changing nothing.
pub fn engageable(sim: &Sim, area: AreaId, creature: Option<CreatureId>) -> Result<(), Refusal> {
    let content = &sim.content;
    if area.0 >= content.areas.len() {
        return Err(Refusal::Unknown);
    }
    let def = content.areas.get(area);
    if let Some(c) = creature {
        if c.0 >= content.creatures.len() {
            return Err(Refusal::Unknown);
        }
        if !def.foes.iter().any(|&(f, w)| f == c && w > 0) {
            return Err(Refusal::Rule(REFUSED_NOT_IN_AREA));
        }
    }
    if matches!(sim.world.activity, Activity::Dead { .. }) {
        return Err(Refusal::Busy);
    }
    if let Some(req) = sim.first_unmet(&def.requires) {
        return Err(Refusal::Locked(req.clone()));
    }
    if sim.world.body.wounds >= content.tuning.combat.flee_at {
        return Err(Refusal::Rule(REFUSED_TOO_WOUNDED));
    }
    if weapon(content, &sim.world).is_none() {
        return Err(Refusal::Rule(REFUSED_NO_WEAPON));
    }
    Ok(())
}

/// `FightCmd::Engage`. In a fight in the same area that this choice fits (the
/// foe standing, any of the area's, or none standing yet), only what comes
/// next changes: the foe, its wounds and every clock go on. Else a new fight
/// starts, its first foe at once, or after what is left of the wait for a
/// foe ([`World::next_foe`]): leaving a fight never brings one sooner.
fn engage(
    sim: &mut Sim,
    area: AreaId,
    creature: Option<CreatureId>,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    engageable(sim, area, creature)?;
    if let Activity::Fighting(fight) = &mut sim.world.activity
        && fight.area == area
        && (fight.foe.as_ref()).is_none_or(|foe| creature.is_none_or(|c| c == foe.creature))
    {
        fight.pick = creature;
        return Ok(());
    }
    let content = Arc::clone(&sim.content);
    leave(&content, &mut sim.world);
    let wait = Steps(sim.world.next_foe.0.saturating_sub(sim.world.now.0));
    let mut fight = Fight {
        area,
        pick: creature,
        mode: FightMode::Normal,
        swing: Countdown::new(1),
        foe: None,
        between: Countdown::new(wait.clamp_u32().max(1)),
    };
    if wait.0 == 0 && !spawn::next(&content, &mut sim.world, &mut fight, sink) {
        return Err(Refusal::Rule(REFUSED_NO_WEAPON));
    }
    buffs::settle(&mut sim.world);
    sim.world.activity = Activity::Fighting(Box::new(fight));
    sim.world.back = Activity::Idle;
    body::top_up(sim, sink);
    Ok(())
}

/// The character leaves the fight it is in, if it is in one, for whatever is
/// next: with a foe standing, the next one comes no sooner than if it had
/// died.
pub(crate) fn leave(content: &Content, world: &mut World) {
    if let Activity::Fighting(fight) = &world.activity
        && let Some(foe) = &fight.foe
    {
        let wait = content.creatures.get(foe.creature).respawn;
        world.next_foe = world.next_foe.max(world.now.plus(wait.into()));
    }
}

/// Steps until the fight's next event: the nearer swing while a foe
/// stands, else the next foe's coming.
pub(crate) fn next_due(fight: &Fight) -> u64 {
    match &fight.foe {
        Some(foe) => u64::from(fight.swing.remaining().min(foe.swing.remaining())),
        None => u64::from(fight.between.remaining()),
    }
}

/// Moves the fight's clocks `n` steps (at most its `next_due`).
pub(crate) fn elapse(fight: &mut Fight, n: u32) {
    match &mut fight.foe {
        Some(foe) => {
            fight.swing.advance(n);
            foe.swing.advance(n);
        }
        None => {
            fight.between.advance(n);
        }
    }
}

/// How a firing left the fight.
enum After {
    /// It goes on.
    On,
    /// It stopped, for this reason.
    Stop(StopReason),
    /// The character died, at the hands of this creature.
    Died(CreatureId),
}

/// Fires what is due in the fight, in a fixed order: the next foe comes;
/// else the character swings (a kill ends the foe's turn: it never swings
/// back), then the foe swings and the thresholds are checked (death, then
/// the flee line).
pub(crate) fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    let Activity::Fighting(mut fight) = std::mem::take(&mut sim.world.activity) else {
        return;
    };
    let content = Arc::clone(&sim.content);
    let foe = fight.foe.is_some();
    let after = step(&content, &mut sim.world, &mut fight, sink);
    if foe && fight.foe.is_none() && matches!(after, After::On) {
        // Between two foes: what it fights with is kept up.
        let gear = gear::fights_with(&content, &sim.world);
        let upkeep = improve::upkeep(sim, gear, sink);
        let wait = fight.between.length().saturating_add(upkeep);
        fight.between = Countdown::new(wait);
        sim.world.next_foe = sim.world.now.plus(wait.into());
    }
    match after {
        After::On => sim.world.activity = Activity::Fighting(fight),
        After::Stop(why) => {
            sim.world.activity = Activity::Fighting(fight);
            leave(&content, &mut sim.world);
            sim.world.activity = Activity::Idle;
            sink.push(Event::Stopped { why });
        }
        After::Died(creature) => die(&content, &mut sim.world, creature, sink),
    }
    // A drop that may be eaten, if there was no meal.
    body::top_up(sim, sink);
}

/// One firing of the fight's clocks.
fn step(content: &Content, world: &mut World, fight: &mut Fight, sink: &mut dyn Sink) -> After {
    if fight.foe.is_none() {
        if fight.between.ready() && !spawn::next(content, world, fight, sink) {
            return After::Stop(StopReason::Rule(Cow::Borrowed(STOPPED_NO_WEAPON)));
        }
        return After::On;
    }
    if fight.swing.ready() {
        match swing::by_character(content, world, fight, sink) {
            None => return After::Stop(StopReason::Rule(Cow::Borrowed(STOPPED_NO_WEAPON))),
            Some(true) => return kill(content, world, fight, sink),
            Some(false) => {}
        }
    }
    let Some(foe) = &fight.foe else {
        return After::On;
    };
    if foe.swing.ready() {
        let creature = foe.creature;
        swing::by_foe(content, world, fight, sink);
        let wounds = world.body.wounds;
        if wounds >= Ql::MAX {
            return After::Died(creature);
        }
        if wounds >= content.tuning.combat.flee_at {
            sink.push(Event::Combat(CombatEvent::Fled));
            return After::Stop(StopReason::Rule(Cow::Borrowed(STOPPED_FLED)));
        }
    }
    After::On
}

/// The foe died: the kill is counted, its loot rolled into the bank, and
/// the next one comes after its creature's `respawn`. A drop with no room
/// stops the fight (`BankFull`), as a full bank stops gathering.
fn kill(content: &Content, world: &mut World, fight: &mut Fight, sink: &mut dyn Sink) -> After {
    let Some(foe) = fight.foe.take() else {
        return After::On;
    };
    world.stats.kills = world.stats.kills.saturating_add(1);
    records::killed(world, foe.creature);
    sink.push(Event::Combat(CombatEvent::Killed {
        creature: foe.creature,
        prefix: foe.prefix,
    }));
    let def = content.creatures.get(foe.creature);
    fight.between = Countdown::new(def.respawn.max(1));
    world.next_foe = world.now.plus(def.respawn.into());
    let bonus = foe
        .prefix
        .map_or(Mult::ONE, |p| content.prefixes.get(p).loot_bonus);
    let ql = content.tuning.combat.drop_ql;
    if loot::roll(content, world, def.loot, (bonus, ql), sink) {
        After::On
    } else {
        After::Stop(StopReason::BankFull)
    }
}

/// The character died (D04): out for the tuning's `death`, back with
/// `wounds_after_death`; the weapon, the shield and every worn item wear by
/// `death_wear`; coins, items and skill are kept.
fn die(content: &Content, world: &mut World, creature: CreatureId, sink: &mut dyn Sink) {
    let tuning = &content.tuning.combat;
    for id in gear::fights_with(content, world) {
        gear::wear(content, world, id, tuning.death_wear, sink);
    }
    world.body.wounds = Ql::ZERO;
    body::wound(content, world, tuning.wounds_after_death);
    world.stats.deaths = world.stats.deaths.saturating_add(1);
    sink.push(Event::Combat(CombatEvent::Died { creature }));
    sink.push(Event::Stopped {
        why: StopReason::Died,
    });
    world.activity = Activity::Dead {
        timer: Countdown::new(tuning.death.max(1)),
    };
}

/// A day of combat for the bench (ticket 0601's `away_24h_combat`): a new
/// world made with `seed`, every skill and characteristic at least 50 (a
/// fighter who holds the first area's first foe off for the whole day on
/// the stand-in numbers), fighting that foe. `Advance` it by a day.
pub fn bench_fight(content: Arc<Content>, seed: u64) -> Result<Sim, Refusal> {
    let first = content
        .areas
        .iter()
        .next()
        .and_then(|(_, a)| a.foes.first())
        .map(|&(c, _)| c);
    let mut sim = Sim::new(content, seed);
    for p in sim
        .world
        .skills
        .iter_mut()
        .chain(sim.world.chars.iter_mut())
    {
        *p = (*p).max(Pts::points(50));
    }
    sim.apply_to(
        &crate::command::Command::Fight(FightCmd::Engage {
            area: AreaId(0),
            creature: first,
        }),
        &mut crate::event::Discard,
    )?;
    Ok(sim)
}

/// A foe, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoeDto {
    /// The creature id.
    pub creature: String,
    /// The prefix id.
    pub prefix: Option<String>,
    /// Its wounds, in ten-thousandths.
    pub wounds: u32,
    /// Its swing.
    pub swing: TimerDto,
}

/// A fight, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightDto {
    /// The area id.
    pub area: String,
    /// The one creature fought, by id.
    pub pick: Option<String>,
    /// The mode's name (`normal`).
    pub mode: String,
    /// The character's swing.
    pub swing: TimerDto,
    /// The foe standing.
    pub foe: Option<FoeDto>,
    /// Until the next foe comes.
    pub between: TimerDto,
}

impl Fight {
    /// The fight, saved.
    #[must_use]
    pub fn to_dto(&self, content: &Content) -> FightDto {
        let f = self;
        FightDto {
            area: content.areas.names.name(f.area).to_owned(),
            pick: f.pick.map(|c| content.creatures.names.name(c).to_owned()),
            mode: f.mode.name().to_owned(),
            swing: TimerDto::of(f.swing),
            foe: f.foe.as_ref().map(|foe| FoeDto {
                creature: content.creatures.names.name(foe.creature).to_owned(),
                prefix: foe
                    .prefix
                    .map(|p| content.prefixes.names.name(p).to_owned()),
                wounds: foe.wounds.0,
                swing: TimerDto::of(foe.swing),
            }),
            between: TimerDto::of(f.between),
        }
    }

    /// The fight back, or `None` when it can't resume: its area, creature
    /// or prefix is gone, or a running clock has no length (§4.4,
    /// invariant 4).
    pub fn from_dto(dto: FightDto, load: &mut Loader<'_>) -> Option<Fight> {
        let area = load.area(&dto.area)?;
        let pick = match dto.pick {
            Some(c) => Some(load.creature(&c)?),
            None => None,
        };
        let mode = FightMode::of(&dto.mode)?;
        let foe = match dto.foe {
            Some(f) => {
                let prefix = match f.prefix {
                    Some(p) => Some(load.content.prefixes.names.get(&p)?),
                    None => None,
                };
                if f.swing.length == 0 || dto.swing.length == 0 {
                    return None;
                }
                Some(Foe {
                    creature: load.creature(&f.creature)?,
                    prefix,
                    wounds: Wounds(f.wounds),
                    swing: f.swing.countdown(),
                })
            }
            None if dto.between.length == 0 => return None,
            None => None,
        };
        Some(Fight {
            area,
            pick,
            mode,
            swing: dto.swing.countdown(),
            foe,
            between: dto.between.countdown(),
        })
    }
}
