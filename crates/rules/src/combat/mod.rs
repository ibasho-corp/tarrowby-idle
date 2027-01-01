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
//! invariant 3): at `flee_at` wounds the character steps back,
//! at 100 it dies (`Activity::Dead`, gear worn a little, nothing lost: D04).
//! Both go back to the fight by themselves (`rest.rs`); between foes the
//! character cuts up what they left (`crate::butchery`). A place's great
//! beast is `crate::hunt`'s.
//!
//! The fight's clocks run in the activity's slot of the time loop
//! (`work::HOOKS`, which hands a fight to [`next_due`], [`elapse`] and
//! [`fire`]). What a foe's role does is [`roles`]'s.

pub mod odds;
pub mod pace;
pub mod rest;
pub mod roles;
pub mod spawn;
pub mod swing;
pub mod threat;
pub mod trap;
pub mod volley;

use std::borrow::Cow;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::body;
use crate::buffs;
use crate::butchery;
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::creature::DmgKind;
use crate::content::kinds::item::TrapDef;
use crate::event::{Event, Sink, StopReason};
use crate::gear;
pub use crate::gear::{shield, weapon};
use crate::hunt;
use crate::ids::{AreaId, CharId, CreatureId, ItemId, LootId, PrefixId, SkillId};
use crate::improve;
use crate::loot;
use crate::medicine::{self, Moment};
use crate::mods::{Modifier, RawModifier};
pub(crate) use crate::mods::{char_mods, fold};
use crate::rarity::{self, How};
use crate::records;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, TimerDto};
use crate::sim::Sim;
use crate::state::activity::is_zero;
use crate::state::{Activity, World};
use crate::units::{Chance, Coins, Curve, Dec, Mult, Pts, Ql, Steps, Wounds, apply_mults};
use crate::work;

/// The text key of a fight stopped because even the area's easiest creature
/// kept beating the character back.
pub const STOPPED_BEATEN: &str = "stopped.beaten";
/// The text key of a fight stopped because no weapon is left to swing.
pub const STOPPED_NO_WEAPON: &str = "stopped.no_weapon";
/// The text key of an `Engage` refused for want of a weapon.
pub const REFUSED_NO_WEAPON: &str = "refused.no_weapon";
/// The text key of an `Engage` refused because the great beast isn't there
/// now.
pub const REFUSED_AWAY: &str = "refused.beast_away";
/// The text key of a `Style` refused because Fighting is too low for it.
pub const REFUSED_STYLE: &str = "refused.style";
/// The text key of a `Flee` refused because there is no fight.
pub const REFUSED_NOT_FIGHTING: &str = "refused.not_fighting";
/// The text key of an `Engage` refused because the creature doesn't live
/// in the area.
pub const REFUSED_NOT_IN_AREA: &str = "refused.not_in_area";

/// The wounds suggested to the player to have the character rest at.
pub const LINES: [u8; 3] = [50, 70, 90];
/// The fewest and the most it may rest at (ticket 0773). A rest ends at 20: from fewer
/// than 30 on every blow or two would begin one. At 100 it falls, which is no rest.
pub const LINE: std::ops::RangeInclusive<u8> = 30..=99;

/// The wounds at which the character steps back from an ordinary foe: what the player
/// chose, else the tuning's.
#[must_use]
pub fn flee_at(content: &Content, world: &World) -> Ql {
    let chosen = world.hunt.step_back.map(|at| Ql(u32::from(at) * Ql::SCALE));
    chosen.unwrap_or(content.tuning.combat.flee_at)
}

/// [`flee_at`] from `creature`: a round with a great beast always ends at the tuning's,
/// or its odds would be the player's to choose.
#[must_use]
pub fn flees_from(content: &Content, world: &World, creature: Option<CreatureId>) -> Ql {
    if creature.is_some_and(|c| hunt::uniques::home(content, c).is_some()) {
        return content.tuning.combat.flee_at;
    }
    flee_at(content, world)
}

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
    /// Step out of the fight (the same as `Stop` while fighting); while
    /// dead, don't go back to it.
    Flee,
    /// Fights this way from the next swing on.
    Style(FightMode),
    /// Sets this trap for the foes that come, or none.
    Trap(Option<ItemId>),
    /// Sets one only for a foe at least this strong.
    TrapFrom(threat::Threat),
    /// The wounds to step back at from now on, within [`LINE`].
    StepBack(u8),
}

/// How the character fights: what each style gives, trains and asks for is
/// the tuning's (`CombatTuning::styles`). It has no level of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightMode {
    /// Balanced.
    #[default]
    Normal,
    /// Hits harder, is hit more.
    Onslaught,
    /// Is hit less, hits softer.
    Guard,
}

impl FightMode {
    /// Every one, the first the one the character starts with.
    pub const ALL: [FightMode; 3] = [FightMode::Normal, FightMode::Onslaught, FightMode::Guard];

    /// The mode's saved name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            FightMode::Normal => "normal",
            FightMode::Onslaught => "onslaught",
            FightMode::Guard => "guard",
        }
    }

    /// The mode of a saved name.
    #[must_use]
    pub fn of(name: &str) -> Option<FightMode> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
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
    /// The character's swing: its length fixed when it started (§4.4,
    /// invariant 5). It runs only while a foe stands.
    pub swing: Countdown,
    /// The foe standing, or `None` while the next one comes.
    pub foe: Option<Foe>,
    /// Until the next foe comes, or while `resting` until the next piece of
    /// the rest (runs only while no foe stands).
    pub between: Countdown,
    /// The foe on its way under the character's arrows: neither side swings
    /// until it is here ([`volley`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volley: Option<volley::Volley>,
    /// The trap the foe standing is in ([`trap`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trap: Option<trap::Caught>,
    /// The character stepped back and heals.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resting: bool,
    /// How often it was beaten back since its last kill (`rest::beaten`).
    #[serde(default, skip_serializing_if = "none")]
    pub beaten: u8,
    /// The foes are a camp's defenders (`hunt::camps`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camp: bool,
    /// The corpses cut between its foes.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cut: u32,
}

/// For what a fight is saved without while it is 0.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for one")]
const fn none(n: &u8) -> bool {
    *n == 0
}

impl Fight {
    /// A fight in `area` for `pick`, or any of its creatures: none has come.
    #[must_use]
    pub fn new(area: AreaId, pick: Option<CreatureId>) -> Fight {
        Fight {
            area,
            pick,
            swing: Countdown::new(1),
            foe: None,
            between: Countdown::new(1),
            resting: false,
            beaten: 0,
            volley: None,
            trap: None,
            camp: false,
            cut: 0,
        }
    }

    /// Whether `creature` is a great beast of the area fought in.
    #[must_use]
    pub fn is_beast(&self, content: &Content, creature: CreatureId) -> bool {
        hunt::is_beast(content, self.area, creature)
    }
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
        /// Whether it would have hit, but the foe's shield took it all.
        blocked: bool,
        /// The wounds it dealt.
        damage: Ql,
    },
    /// The character shot at a foe on its way.
    Shot {
        /// Whether it hit.
        hit: bool,
        /// Whether the hit was critical.
        crit: bool,
        /// The wounds it dealt.
        damage: Ql,
    },
    /// The last arrow is gone: it was one of these.
    NoArrows {
        /// The arrow.
        item: ItemId,
    },
    /// The foe that came walked into a trap, before anything else.
    Trapped {
        /// The trap.
        item: ItemId,
        /// What it does to this foe.
        does: TrapDef,
    },
    /// The last trap of the kind set is gone.
    NoTraps {
        /// The trap.
        item: ItemId,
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
    /// The character stepped back at the flee line, to heal and go on.
    Fled,
    /// It has healed enough: the next foe comes.
    Rested,
    /// Beaten back too often, it goes for an easier creature.
    Settled {
        /// What beat it.
        from: CreatureId,
        /// What it fights now.
        to: CreatureId,
    },
    /// A great beast was beaten, and paid its prize.
    BeastBeaten {
        /// The beast.
        beast: CreatureId,
        /// What it paid.
        coins: Coins,
    },
    /// The character died.
    Died {
        /// What killed it.
        creature: CreatureId,
    },
    /// A foe's critical hit held the character's next swing back.
    Stunned {
        /// By how long.
        by: Steps,
    },
    /// Another defender healed the foe standing.
    Mended {
        /// The wounds it took away.
        by: Ql,
    },
}

/// The combat tuning as content writes it (`tuning/combat.ron`), skills
/// and characteristics by string id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCombat {
    /// Fighting, trained by every swing.
    #[serde(default)]
    pub fighting: Option<String>,
    /// What Fighting's level is divided by in a swing's check (10 if not
    /// written).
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
    /// The wounds at which the character steps back.
    #[serde(default)]
    pub flee_at: Option<Dec<Ql>>,
    /// The wounds down to which it heals before it goes on.
    #[serde(default)]
    pub return_at: Option<Dec<Ql>>,
    /// How much faster it heals while it rests from a fight.
    #[serde(default)]
    pub rest_heal: Option<Dec<Mult>>,
    /// What full protein adds to that.
    #[serde(default)]
    pub food_heal: Option<Dec<Mult>>,
    /// The share of Fighting added to the character's defense (a tenth if
    /// not written).
    #[serde(default)]
    pub fighting_defense: Option<Dec<Mult>>,
    /// The share of Fighting a weapon's skill counts as at least, so a new
    /// one is no useless one (none if not written).
    #[serde(default)]
    pub floor: Option<Dec<Mult>>,
    /// What a swing teaches Fighting per ten seconds (nothing if not written).
    #[serde(default)]
    pub fighting_gain: Option<Dec<Pts>>,
    /// The ways to fight.
    #[serde(default)]
    pub styles: Vec<RawStyle>,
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

/// A way to fight, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawStyle {
    /// Which.
    pub mode: FightMode,
    /// The level of Fighting it opens at.
    pub from: Dec<Pts>,
    /// The characteristics its swings train, with their shares of a gain of
    /// `base_gain`, beside those of Fighting and of the weapon's skill.
    pub chars: Vec<(String, Dec<Mult>)>,
    /// What it changes: `Accuracy`, `Damage`, `Defense`.
    pub mods: Vec<RawModifier>,
}

/// A way to fight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// Which.
    pub mode: FightMode,
    /// The level of Fighting it opens at.
    pub from: Pts,
    /// The characteristics its swings train, with their shares.
    pub chars: Vec<(CharId, Mult)>,
    /// What it changes.
    pub mods: Vec<Modifier>,
}

/// The combat tuning, built: swings, wounds, fleeing, death and drops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatTuning {
    /// Fighting (`None`: nothing trains it).
    pub fighting: Option<SkillId>,
    /// What Fighting's level is divided by in a swing's check.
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
    /// The wounds at which the character steps back (above 0).
    pub flee_at: Ql,
    /// The wounds down to which it heals before it goes on (under `flee_at`).
    pub return_at: Ql,
    /// How much faster it heals while it rests from a fight.
    pub rest_heal: Mult,
    /// What full protein adds to that.
    pub food_heal: Mult,
    /// The share of Fighting added to the character's defense.
    pub fighting_defense: Mult,
    /// The share of Fighting a weapon's skill counts as at least.
    pub floor: Mult,
    /// What a swing teaches Fighting per ten seconds.
    pub fighting_gain: Pts,
    /// The ways to fight.
    pub styles: Vec<Style>,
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
    /// The flee line until the player chooses one ([`flee_at`]), when content
    /// doesn't say: 70 wounds (design `combat.md` §7).
    pub const FLEE_AT: Ql = Ql(70 * Ql::SCALE);
    /// The wounds a rest heals down to when content doesn't say: 20.
    pub const RETURN_AT: Ql = Ql(20 * Ql::SCALE);
    /// What dying wears gear by when content doesn't say: an hour's use.
    pub const DEATH_WEAR: u32 = 60 * 60 * 60;
    /// Death's length when content doesn't say: a minute (§8).
    pub const DEATH: u32 = 60 * 60;

    /// What `mode` is (`None`: content has only the first, which changes
    /// nothing).
    #[must_use]
    pub fn style(&self, mode: FightMode) -> Option<&Style> {
        self.styles.iter().find(|s| s.mode == mode)
    }
}

impl Default for CombatTuning {
    /// The design's stand-ins (`docs/design/combat.md`), with no combat
    /// skills named.
    fn default() -> CombatTuning {
        CombatTuning {
            fighting: None,
            fighting_divisor: Self::FIGHTING_DIVISOR,
            defense: Pts::points(10),
            base_gain: Pts(30_000),
            crit: Chance(50_000_000),
            crit_mult: Mult(16_000),
            ql_damage: Curve::flat(i64::from(Mult::SCALE)),
            block: Curve::flat(0),
            block_gain: Pts(30_000),
            flee_at: Self::FLEE_AT,
            return_at: Self::RETURN_AT,
            rest_heal: Mult(20_000),
            food_heal: Mult(30_000),
            fighting_defense: Mult(1_000),
            floor: Mult::ZERO,
            fighting_gain: Pts::ZERO,
            styles: Vec::new(),
            death: Self::DEATH,
            death_wear: Self::DEATH_WEAR,
            wounds_after_death: Ql(90 * Ql::SCALE),
            plain_weight: 60,
            drop_ql: Ql(20 * Ql::SCALE),
            sets: Vec::new(),
        }
    }
}

/// Builds `raw`; a flee line of 0 (or past 100), one a rest doesn't heal
/// under and a crit multiplier below 1 are problems.
pub fn resolve_tuning(raw: &RawCombat, at: &Origin, cx: &mut Cx) -> CombatTuning {
    let d = CombatTuning::default();
    let fighting = raw.fighting.as_ref().map(|s| cx.skill(at, s));
    let flee_at = Cx::or(raw.flee_at.as_ref(), d.flee_at);
    if flee_at == Ql::ZERO || flee_at > Ql::MAX {
        cx.error(at, None, "combat `flee_at` must be above 0 and at most 100");
    }
    let return_at = Cx::or(raw.return_at.as_ref(), d.return_at);
    if return_at >= flee_at {
        cx.error(at, None, "combat `return_at` must be under `flee_at`");
    }
    let styles = raw.styles.iter().map(|s| Style {
        mode: s.mode,
        from: s.from.0,
        chars: (s.chars.iter())
            .map(|(c, share)| (cx.char(at, c), share.0))
            .collect(),
        mods: cx.mods(at, &s.mods),
    });
    let styles = styles.collect();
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
        fighting_divisor: raw.fighting_divisor.unwrap_or(d.fighting_divisor),
        defense: Cx::or(raw.defense.as_ref(), d.defense),
        base_gain: Cx::or(raw.base_gain.as_ref(), d.base_gain),
        crit: Cx::or(raw.crit.as_ref(), d.crit),
        crit_mult,
        ql_damage: raw.ql_damage.clone().unwrap_or(d.ql_damage),
        block: raw.block.clone().unwrap_or(d.block),
        block_gain: Cx::or(raw.block_gain.as_ref(), d.block_gain),
        flee_at,
        return_at,
        rest_heal: Cx::or(raw.rest_heal.as_ref(), d.rest_heal),
        food_heal: Cx::or(raw.food_heal.as_ref(), d.food_heal),
        fighting_defense: Cx::or(raw.fighting_defense.as_ref(), d.fighting_defense),
        floor: Cx::or(raw.floor.as_ref(), d.floor),
        fighting_gain: Cx::or(raw.fighting_gain.as_ref(), d.fighting_gain),
        styles,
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
        FightCmd::Flee => {
            hunt::camps::left(&mut sim.world);
            match &mut sim.world.activity {
                Activity::Fighting(_) => {
                    leave(&sim.content, &mut sim.world, sink);
                    sim.world.activity = Activity::Idle;
                    rarity::take_lucky(&mut sim.world);
                }
                Activity::Dead { fight, .. } if fight.is_some() => *fight = None,
                _ => return Err(Refusal::Rule(REFUSED_NOT_FIGHTING)),
            }
            sim.world.wait(Vec::new());
            Ok(())
        }
        FightCmd::Style(mode) => {
            if !can_fight_as(&sim.content, &sim.world, mode) {
                return Err(Refusal::Rule(REFUSED_STYLE));
            }
            sim.world.hunt.style = mode;
            Ok(())
        }
        FightCmd::Trap(item) => {
            let is_trap = |item: ItemId| {
                let there = item.0 < sim.content.items.len();
                there && sim.content.items.get(item).trap.is_some()
            };
            if item.is_some_and(|item| !is_trap(item)) {
                return Err(Refusal::Unknown);
            }
            sim.world.hunt.traps.item = item;
            Ok(())
        }
        FightCmd::TrapFrom(from) => {
            sim.world.hunt.traps.from = from;
            Ok(())
        }
        FightCmd::StepBack(at) => {
            if !LINE.contains(&at) {
                return Err(Refusal::Unknown);
            }
            sim.world.hunt.step_back = Some(at);
            Ok(())
        }
    }
}

/// The place that opens first.
#[must_use]
pub fn first_area(content: &Content) -> Option<AreaId> {
    let areas = content.areas.iter();
    areas.min_by_key(|(_, def)| def.level()).map(|(id, _)| id)
}

/// Whether the character has Fighting `level`.
#[must_use]
pub fn fights_at(content: &Content, world: &World, level: Pts) -> bool {
    let fighting = content.tuning.combat.fighting;
    fighting.is_some_and(|s| world.skill(s) >= level)
}

/// Whether the character can fight as `mode`: the first always, another once
/// its Fighting is high enough.
#[must_use]
pub fn can_fight_as(content: &Content, world: &World, mode: FightMode) -> bool {
    let style = content.tuning.combat.style(mode);
    match style {
        Some(style) => fights_at(content, world, style.from),
        None => mode == FightMode::Normal,
    }
}

/// The wounds that kill `foe`, with what its prefix gives it.
#[must_use]
pub fn health(content: &Content, foe: &Foe) -> Wounds {
    let whole = content.creatures.get(foe.creature).wounds_max;
    let by = foe.prefix.map(|p| content.prefixes.get(p).health);
    let health = by.map_or(u64::from(whole.0), |by| by.apply(u64::from(whole.0)));
    Wounds(u32::try_from(health).unwrap_or(u32::MAX))
}

/// The wounds a kill of `creature` with `prefix` is expected to cost the
/// character as it is now, in percent of the flee line; none with no weapon.
#[must_use]
pub fn cost(sim: &Sim, creature: CreatureId, prefix: Option<PrefixId>) -> Option<u64> {
    cost_in(sim, (creature, prefix), trap::Round::default())
}

/// [`cost`] of a foe that `trap` does its part to.
fn cost_in(
    sim: &Sim,
    (creature, prefix): (CreatureId, Option<PrefixId>),
    trap: trap::Round,
) -> Option<u64> {
    let (content, world) = (&sim.content, &sim.world);
    let foe = Foe {
        creature,
        prefix,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let (mine, ..) = swing::character(content, world, &foe)?;
    let health = u128::from(health(content, &foe).0).saturating_sub(trap.wounds);
    let its = trap.slowed(swing::foe(content, world, &foe));
    // What a swing is expected to deal, crits aside; per step once divided
    // by `steps`.
    let dealt = |s: &swing::Swing| {
        let of = |ql: Ql| u128::from(apply_mults(u64::from(ql.0), &s.mults));
        let through = Chance::ONE.0.saturating_sub(s.block.0);
        let hits = u64::from(s.hit.0) * u64::from(through) / u64::from(Chance::ONE.0);
        u128::from(hits) * (of(s.damage.0) + of(s.damage.1))
    };
    let line = u128::from(flees_from(content, world, Some(creature)).0);
    let steps = u128::from(roles::slowed(content, &mine, &its, &foe));
    let cost = health * dealt(&its) * steps * 100;
    // What a healer behind it gives it back is taken off, in the same parts.
    let healed = 2 * u128::from(Chance::ONE.0) * u128::from(roles::heals(content, world, &foe));
    let blow = dealt(&its);
    let dealt = (dealt(&mine) * u128::from(its.steps)).saturating_sub(healed * steps);
    let by = (dealt * line).max(1);
    // The swings a net makes miss, in hundredths as the percent are.
    let kept = blow * trap.misses / (2 * u128::from(Chance::ONE.0) * line).max(1);
    Some(u64::try_from((cost / by).saturating_sub(kept)).unwrap_or(u64::MAX))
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
        match hunt::fightable(content, &sim.world, (area, c)) {
            Some(beast) => beast?,
            None if def.foes.iter().any(|&(f, w)| f == c && w > 0) => {}
            None => return Err(Refusal::Rule(REFUSED_NOT_IN_AREA)),
        }
    }
    if matches!(sim.world.activity, Activity::Dead { .. }) {
        return Err(Refusal::Busy);
    }
    if let Some(req) = sim.first_unmet(&def.requires) {
        return Err(Refusal::Locked(req.clone()));
    }
    if weapon(content, &sim.world).is_none() {
        return Err(Refusal::Rule(REFUSED_NO_WEAPON));
    }
    Ok(())
}

/// `FightCmd::Engage`. In a fight in the same area that this choice fits (the
/// foe standing, any of the area's, or none standing yet), only what comes
/// next changes: the foe, its wounds and every clock go on. Else a new fight
/// starts: with a rest for a character at the flee line, else its first foe at
/// once, or after what is left of the wait for a foe ([`World::next_foe`]):
/// leaving a fight never brings one sooner. In a camp any choice is one to
/// leave it (`hunt::camps::left`). Won or lost, a fight with a great beast goes
/// back to what it took the place of.
fn engage(
    sim: &mut Sim,
    area: AreaId,
    creature: Option<CreatureId>,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    engageable(sim, area, creature)?;
    // A great beast is an errand: the character goes back to what it did.
    let beast = creature.is_some_and(|c| hunt::is_beast(&sim.content, area, c));
    let waiting = if beast {
        work::back_now(sim, |a| matches!(a, Activity::Fighting(_)))
    } else {
        Vec::new()
    };
    if let Activity::Fighting(fight) = &mut sim.world.activity
        && fight.area == area
        && !fight.camp
        && (fight.foe.as_ref()).is_none_or(|foe| creature.is_none_or(|c| c == foe.creature))
    {
        if fight.pick != creature {
            fight.pick = creature;
            fight.beaten = 0;
            sim.world.wait(waiting);
        }
        return Ok(());
    }
    hunt::camps::left(&mut sim.world);
    begin(sim, Fight::new(area, creature), waiting, sink)
}

/// The character leaves what it does for `fight`, `waiting` for it to be over
/// (as [`engage`]).
pub(crate) fn begin(
    sim: &mut Sim,
    mut fight: Fight,
    waiting: Vec<Activity>,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    // From fight to fight the count goes on.
    if let Activity::Fighting(last) = &sim.world.activity {
        fight.cut = last.cut;
    }
    leave(&content, &mut sim.world, sink);
    let wait = Steps(sim.world.next_foe.0.saturating_sub(sim.world.now.0));
    if sim.world.body.wounds >= flees_from(&content, &sim.world, fight.pick) {
        rest::begin(sim, &mut fight, sink);
    } else if wait.0 > 0 {
        fight.between = Countdown::new(wait.clamp_u32().max(1));
    } else if spawn::next(&content, &mut sim.world, (&mut fight, false), sink) {
        trap::set(sim, (&mut fight, false), sink);
    } else {
        return Err(Refusal::Rule(REFUSED_NO_WEAPON));
    }
    buffs::settle(&mut sim.world);
    // What was under way before had its own luck.
    rarity::take_lucky(&mut sim.world);
    sim.world.activity = Activity::Fighting(Box::new(fight));
    sim.world.wait(waiting);
    medicine::tend(&content, &mut sim.world, Moment::Foe, sink);
    body::top_up(sim, sink);
    Ok(())
}

/// The character leaves the fight it is in, if it is in one, for whatever is
/// next: with a foe standing, the next one comes no sooner than if it had
/// died, and a great beast has won the round.
pub(crate) fn leave(content: &Content, world: &mut World, sink: &mut dyn Sink) {
    let Activity::Fighting(fight) = &world.activity else {
        return;
    };
    let Some(creature) = fight.foe.as_ref().map(|foe| foe.creature) else {
        return;
    };
    let wait = content.creatures.get(creature).respawn;
    let (area, beast) = (fight.area, fight.is_beast(content, creature));
    world.next_foe = world.next_foe.max(world.now.plus(wait.into()));
    if beast {
        hunt::round_lost(content, world, (area, creature), sink);
    }
}

/// Steps until the fight's next event: the nearer swing while a foe
/// stands, else the next foe's coming.
pub(crate) fn next_due(fight: &Fight) -> u64 {
    if let Some(volley) = &fight.volley {
        return volley::next_due(volley);
    }
    match &fight.foe {
        Some(foe) => u64::from(fight.swing.remaining().min(foe.swing.remaining())),
        None => u64::from(fight.between.remaining()),
    }
}

/// Moves the fight's clocks `n` steps (at most its `next_due`).
pub(crate) fn elapse(fight: &mut Fight, n: u32) {
    if let Some(volley) = &mut fight.volley {
        return volley::elapse(volley, n);
    }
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

/// The foe standing, if the character fights one now.
#[must_use]
pub fn foe(world: &World) -> Option<&Foe> {
    match &world.activity {
        Activity::Fighting(fight) => fight.foe.as_ref(),
        _ => None,
    }
}

/// The defense of `foe`, its prefix's part in it, and the share its armour
/// takes off a blow of `kind`.
#[must_use]
pub fn guard_of(content: &Content, foe: &Foe, kind: DmgKind) -> (Pts, Mult) {
    let creature = content.creatures.get(foe.creature);
    let armour = creature.armour.get(&kind).copied();
    (swing::defense(content, foe), armour.unwrap_or(Mult::ZERO))
}

/// How a firing left the fight.
enum After {
    /// It goes on.
    On,
    /// It stopped, for this reason.
    Stop(&'static str),
    /// The character died, at the hands of the foe.
    Died(Foe),
}

/// Fires what is due in the fight, in a fixed order: the next foe comes, or
/// the next piece of a rest; else the character swings (a kill ends the foe's
/// turn: it never swings back), then the foe swings and the thresholds are
/// checked (death, then the flee line).
pub(crate) fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    let Activity::Fighting(mut fight) = std::mem::take(&mut sim.world.activity) else {
        return;
    };
    match step(sim, &mut fight, sink) {
        After::On => go_on(sim, fight, sink),
        After::Stop(why) => {
            let content = Arc::clone(&sim.content);
            sim.world.activity = Activity::Fighting(fight);
            leave(&content, &mut sim.world, sink);
            sink.push(Event::Stopped {
                why: StopReason::Rule(Cow::Borrowed(why)),
            });
            if sim.world.waiting().next().is_some() {
                work::fight_over(sim, sink);
            } else {
                sim.world.activity = Activity::Idle;
                rarity::lose(&mut sim.world, None, sink);
            }
        }
        After::Died(by) => die(sim, fight, &by, sink),
    }
    // A drop that may be eaten, if there was no meal.
    body::top_up(sim, sink);
}

/// `fight` goes on; one for a camp the player sent the character to is over with
/// the camp, one with a great beast with the beast, and what waited for it goes on.
fn go_on(sim: &mut Sim, fight: Box<Fight>, sink: &mut dyn Sink) {
    let beast = fight.pick;
    let beast = beast.is_some_and(|c| fight.is_beast(&sim.content, c));
    let over = !fight.camp && !beast && sim.world.waiting().next().is_some();
    sim.world.activity = Activity::Fighting(fight);
    if over {
        work::fight_over(sim, sink);
    }
}

/// One firing of the fight's clocks.
fn step(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) -> After {
    let content = Arc::clone(&sim.content);
    let tuning = &content.tuning.combat;
    if fight.foe.is_none() {
        if !fight.between.ready() {
            return After::On;
        }
        if fight.resting && sim.world.body.wounds > tuning.return_at {
            rest::go_on(sim, fight, sink);
            return After::On;
        }
        // With more wounds than a round with a great beast may begin with.
        let line = flees_from(&content, &sim.world, fight.pick);
        if !fight.resting && sim.world.body.wounds >= line {
            rest::begin(sim, fight, sink);
            return After::On;
        }
        let rested = std::mem::take(&mut fight.resting);
        if rested {
            sink.push(Event::Combat(CombatEvent::Rested));
        }
        hunt::before_foe(sim, fight, sink);
        if spawn::next(&content, &mut sim.world, (fight, rested), sink) {
            trap::set(sim, (fight, rested), sink);
            medicine::tend(&content, &mut sim.world, Moment::Foe, sink);
            return After::On;
        }
        return After::Stop(STOPPED_NO_WEAPON);
    }
    if fight.volley.is_some() {
        if volley::step(&content, &mut sim.world, fight, sink) {
            kill(sim, fight, sink);
        }
        return After::On;
    }
    if fight.swing.ready() {
        match swing::by_character(&content, &mut sim.world, fight, sink) {
            None => return After::Stop(STOPPED_NO_WEAPON),
            Some(true) => {
                kill(sim, fight, sink);
                return After::On;
            }
            Some(false) => {}
        }
    }
    let due = fight.foe.as_ref().is_some_and(|foe| foe.swing.ready());
    if !due {
        return After::On;
    }
    swing::by_foe(&content, &mut sim.world, fight, sink);
    if let Some(foe) = &fight.foe
        && fight.is_beast(&content, foe.creature)
    {
        hunt::hurt(&mut sim.world, foe.creature, foe.wounds);
    }
    medicine::tend(&content, &mut sim.world, Moment::Blow, sink);
    let wounds = sim.world.body.wounds;
    let from = fight.foe.as_ref().map(|foe| foe.creature);
    if wounds < flees_from(&content, &sim.world, from) {
        return After::On;
    }
    let Some(foe) = fight.foe.take() else {
        return After::On;
    };
    if wounds >= Ql::MAX {
        return After::Died(foe);
    }
    let respawn = content.creatures.get(foe.creature).respawn;
    sim.world.next_foe = sim.world.now.plus(respawn.into());
    sink.push(Event::Combat(CombatEvent::Fled));
    rarity::lose(&mut sim.world, None, sink);
    if rest::beaten(sim, fight, &foe, sink) {
        // As after a death: the wounds are seen to all the same.
        medicine::tend(&content, &mut sim.world, Moment::Rest, sink);
        return After::Stop(STOPPED_BEATEN);
    }
    rest::begin(sim, fight, sink);
    After::On
}

/// Adds `by` wounds to the foe standing in `fight`; says whether it dies of
/// them (`false` with none standing).
fn wounded(content: &Content, fight: &mut Fight, by: Ql) -> bool {
    let Some(foe) = &mut fight.foe else {
        return false;
    };
    foe.wounds = foe.wounds.hurt(by);
    foe.wounds >= health(content, foe)
}

/// Something beside the character struck the foe standing: `wounds` on it,
/// and what a kill does if it dies of them. Nothing with no foe.
pub fn struck(sim: &mut Sim, wounds: Ql, sink: &mut dyn Sink) {
    let Activity::Fighting(mut fight) = std::mem::take(&mut sim.world.activity) else {
        return;
    };
    let content = Arc::clone(&sim.content);
    if wounded(&content, &mut fight, wounds) {
        // It may have died before it was near: no arrow flies at the next one
        // until that comes.
        fight.volley = None;
        kill(sim, &mut fight, sink);
    }
    go_on(sim, fight, sink);
}

/// The loot tables rolled for a killed creature, plain or with a prefix, each as
/// often as it stands there, and the bonus of them all.
pub fn tables(
    content: &Content,
    (creature, prefix): (CreatureId, Option<PrefixId>),
) -> (Mult, impl Iterator<Item = LootId> + use<>) {
    let prefix = prefix.map(|p| content.prefixes.get(p));
    let rolls = usize::from(prefix.map_or(1, |p| p.rolls));
    let own = std::iter::repeat_n(content.creatures.get(creature).loot, rolls);
    let bonus = prefix.map_or(Mult::ONE, |p| p.loot_bonus);
    (bonus, own.chain(prefix.and_then(|p| p.extra)))
}

/// What a killed `foe` drops now, still to be brought in: a row with no quality of
/// its own is between the two of `ql`.
pub fn left(
    content: &Content,
    world: &mut World,
    foe: (CreatureId, Option<PrefixId>),
    ql: (Ql, Ql),
) -> Vec<loot::Drop> {
    let (bonus, tables) = tables(content, foe);
    let drops = tables.flat_map(|table| loot::rolled(content, world, table, bonus, ql));
    drops.collect()
}

/// The foe died: the kill is counted, its loot rolled into the bank, and the
/// next one comes after its creature's `respawn`, or once the character has
/// cut its corpses if that takes longer, and kept up what it fights with. A drop
/// with no room goes to the hold.
fn kill(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) {
    let Some(foe) = fight.foe.take() else {
        return;
    };
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    let beast = fight.is_beast(&content, foe.creature);
    world.stats.kills = world.stats.kills.saturating_add(1);
    records::killed(world, foe.creature);
    if world.body.wounds >= records::HURT {
        records::did(world, records::WON_HURT);
    }
    sink.push(Event::Combat(CombatEvent::Killed {
        creature: foe.creature,
        prefix: foe.prefix,
    }));
    let def = content.creatures.get(foe.creature);
    let prefix = foe.prefix.map(|p| content.prefixes.get(p));
    let drop_ql = content.tuning.combat.drop_ql;
    // The least and most quality of what a table says none of.
    let ql = content.areas.get(fight.area).ql;
    let ql = ql.unwrap_or((drop_ql, drop_ql));
    let mut drops = left(&content, world, (foe.creature, foe.prefix), ql);
    // Of a lucky kill's drops the dearest is rare.
    let lucky = rarity::take_lucky(world).then(|| {
        let chance = loot::any_chance(content.loot.get(def.loot));
        rarity::tier(&content, chance, world.rng.rarity.next_u32())
    });
    let lucky = lucky.map(|tier| (tier, rarity::dearest(&content, &mut [&mut drops])));
    // All a great beast leaves comes in room or not, its trophy locked.
    loot::bring(&content, world, drops, beast, sink);
    match lucky {
        Some((tier, Some(drop))) => {
            let thing = (drop.item, tier, drop.top);
            let id = rarity::add(&content, world, thing, How::Luck, sink);
            let held = id.and_then(|id| world.bank.instances.get_mut(&id));
            if let Some(held) = held.filter(|_| beast) {
                held.locked = true;
            }
        }
        Some((_, None)) => sink.push(Event::LuckLost { action: None }),
        None => {}
    }
    if let Some(prefix) = prefix.filter(|p| p.extra.is_some()) {
        records::did(world, &prefix.id);
    }
    hunt::killed(&content, world, (fight, foe.creature), sink);
    fight.beaten = 0;
    if beast {
        // It is gone now: any of the area's from here on.
        fight.pick = None;
    }
    let cut = butchery::after_kill(sim, fight, sink);
    let mut gear = gear::fights_with(&content, &sim.world);
    gear.extend(volley::kept_up(&content, &sim.world));
    let upkeep = improve::upkeep(sim, gear, sink);
    let wait = def.respawn.max(cut).max(1).saturating_add(upkeep);
    fight.between = Countdown::new(wait);
    sim.world.next_foe = sim.world.now.plus(wait.into());
    medicine::tend(&content, &mut sim.world, Moment::Kill, sink);
}

/// The character died at the hands of `by` (D04): out for the tuning's
/// `death`, back with `wounds_after_death` and in the fight again, which goes
/// on with a rest; the weapon, the shield and every worn item wear by
/// `death_wear`; coins, items and skill are kept.
fn die(sim: &mut Sim, mut fight: Box<Fight>, by: &Foe, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    let tuning = &content.tuning.combat;
    for id in gear::fights_with(&content, world) {
        gear::wear(&content, world, id, tuning.death_wear, sink);
    }
    world.body.wounds = Ql::ZERO;
    body::wound(&content, world, tuning.wounds_after_death);
    world.stats.deaths = world.stats.deaths.saturating_add(1);
    let creature = by.creature;
    sink.push(Event::Combat(CombatEvent::Died { creature }));
    rarity::lose(&mut sim.world, None, sink);
    let over = rest::beaten(sim, &mut fight, by, sink);
    if over {
        medicine::tend(&content, &mut sim.world, Moment::Rest, sink);
        sink.push(Event::Stopped {
            why: StopReason::Died,
        });
        // Once it is back.
        sim.world.wait(work::gathering(sim).into_iter().collect());
    }
    sim.world.activity = Activity::Dead {
        timer: Countdown::new(tuning.death.max(1)),
        fight: (!over).then_some(fight),
    };
}

/// A dead character is back in `fight`: it rests first.
pub(crate) fn rise(sim: &mut Sim, mut fight: Box<Fight>, sink: &mut dyn Sink) {
    rest::begin(sim, &mut fight, sink);
    go_on(sim, fight, sink);
    body::top_up(sim, sink);
}

/// A day of combat for the bench (ticket 0601's `away_24h_combat`): a new
/// world made with `seed`, every skill and characteristic at least 50 (a
/// fighter who holds the first area's first foe off for the whole day on
/// the stand-in numbers), fighting that foe. `Advance` it by a day.
pub fn bench_fight(content: Arc<Content>, seed: u64) -> Result<Sim, Refusal> {
    let area = first_area(&content).ok_or(Refusal::Unknown)?;
    let first = content.areas.get(area).foes.first().map(|&(c, _)| c);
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
            area,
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
    /// The character's swing.
    pub swing: TimerDto,
    /// The foe standing.
    pub foe: Option<FoeDto>,
    /// Until the next foe comes, or the next piece of a rest.
    pub between: TimerDto,
    /// The character rests.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resting: bool,
    /// How often it was beaten back since its last kill.
    #[serde(default, skip_serializing_if = "none")]
    pub beaten: u8,
    /// The foe on its way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volley: Option<volley::VolleyDto>,
    /// The trap the foe is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trap: Option<trap::CaughtDto>,
    /// The foes are a camp's defenders.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camp: bool,
    /// The corpses cut between its foes.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cut: u32,
}

impl Fight {
    /// The fight, saved.
    #[must_use]
    pub fn to_dto(&self, content: &Content) -> FightDto {
        let f = self;
        FightDto {
            area: content.areas.names.name(f.area).to_owned(),
            pick: f.pick.map(|c| content.creatures.names.name(c).to_owned()),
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
            resting: f.resting,
            beaten: f.beaten,
            volley: f.volley.as_ref().map(volley::VolleyDto::of),
            trap: (f.trap.filter(|_| f.foe.is_some()))
                .map(|trap| trap::CaughtDto::of(content, trap)),
            camp: f.camp,
            cut: f.cut,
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
        let trap = dto.trap.filter(|_| foe.is_some());
        Some(Fight {
            area,
            pick,
            trap: trap.and_then(|trap| trap.back(load)),
            swing: dto.swing.countdown(),
            volley: dto
                .volley
                .and_then(volley::VolleyDto::back)
                .filter(|_| foe.is_some()),
            foe,
            between: dto.between.countdown(),
            resting: dto.resting,
            beaten: dto.beaten,
            camp: dto.camp,
            cut: dto.cut,
        })
    }
}
