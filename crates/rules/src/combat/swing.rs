//! One swing as a skill check (`docs/architecture.md` §10.5, §9.3).
//!
//! ```text
//! character's swing
//!   eff     = trained(weapon's skill) + its parent / parent_divisor
//!           + Fighting / fighting_divisor
//!           + tool_bonus(weapon's QL) + char_bonus(the skill's characteristic)
//!   defense = the foe's creature's defense, with its prefix's Defense modifiers
//! foe's swing
//!   eff     = its creature's attack, with its prefix's Accuracy modifiers
//!   defense = tuning defense + Fighting x fighting_defense, with the
//!             characteristics' Defense modifiers (Finesse)
//! trained   = the skill, at least Fighting x floor: a new weapon is no
//!             useless one
//! block     = block(shield skill + its parent / parent_divisor
//!                   + tool_bonus(shield's QL) + char_bonus)
//!             + a rare shield's tier
//!             of the foe's blows that hit, dealing nothing
//! hit       = success(eff - defense), clamped to [1%, 99%]    the actions' own table
//! damage    = span(d[1], damage range)
//!           x ql_damage(weapon's QL) x Might x the meal
//!           x (1 - the foe's armour x (1 - what goes through it)
//!              + what it takes more of)
//!           x a rare weapon's tier
//!           (the foe's: x its prefix's Damage modifiers x (1 - worn armour))
//!           x crit_mult when d[2] hits the crit chance        one product, one floor
//! ```
//!
//! A swing draws exactly [`SWING_DRAWS`] from `rng.combat`, used or not:
//! `d[0]` hit, `d[1]` damage, `d[2]` crit, `d[3]` block. The character's
//! swing trains the weapon's skill (and its parent) and Fighting by the
//! actions' gain formula, a miss as a failed attempt, and the characteristics
//! of the fighting style, whose `mods` are in every fold; a block trains the shield's skill (and its
//! group). Each skill learns by its own level from the level the foe is a match
//! for (`CreatureDef::lesson`): one far below it teaches it next to nothing. [`Swing`] is what the combat page shows:
//! the numbers the rules roll.

use super::{Fight, Foe, char_mods, fold, shield, weapon, wounded};
use crate::body;
use crate::buffs;
use crate::content::Content;
use crate::content::kinds::creature::{CreatureDef, DmgKind};
use crate::event::{Event, Sink};
use crate::gear;
use crate::ids::{CreatureId, InstanceId, PrefixId, SkillId};
use crate::luck::{SWING_DRAWS, draws, ppb_hit, span};
use crate::mods::{self, Modifier, Target};
use crate::rarity;
use crate::state::{Rarity, World};
use crate::units::{Chance, Mult, Pts, Ql, apply_mults};
use crate::work::check::{chance, margin, tool_bonus};
use crate::work::gain::{self, Basis, Gains};

use super::{CombatEvent, roles, trap};

/// One side's swing, planned: the chances and the damage it can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swing {
    /// The swinger's effective skill (attack).
    pub eff: Pts,
    /// The other side's defense.
    pub defense: Pts,
    /// The chance it hits.
    pub hit: Chance,
    /// The chance the other side's shield blocks a hit.
    pub block: Chance,
    /// The chance a hit is critical.
    pub crit: Chance,
    /// The least and most base damage, before `mults`.
    pub damage: (Ql, Ql),
    /// The damage multipliers but the crit's.
    pub mults: Vec<Mult>,
    /// The swing's length, in steps (at least 1).
    pub steps: u32,
}

/// What one swing did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    /// Whether it hit.
    pub hit: bool,
    /// Whether the hit was critical.
    pub crit: bool,
    /// Whether it would have hit, but a shield took it all.
    pub blocked: bool,
    /// The wounds it dealt (0 on a miss or a block).
    pub damage: Ql,
}

impl Swing {
    /// The blow the draws `d` give: `d[0]` against the hit chance, `d[1]`
    /// the base damage, `d[2]` against the crit chance, `d[3]` against the
    /// block chance (a miss or a blocked blow is never critical).
    #[must_use]
    pub fn roll(&self, crit_mult: Mult, d: [u32; SWING_DRAWS]) -> Blow {
        let lands = ppb_hit(d[0], self.hit);
        let blocked = lands && ppb_hit(d[3], self.block);
        let hit = lands && !blocked;
        let crit = hit && ppb_hit(d[2], self.crit);
        if !hit {
            return Blow {
                hit,
                crit,
                blocked,
                damage: Ql::ZERO,
            };
        }
        let base = span(d[1], u64::from(self.damage.0.0), u64::from(self.damage.1.0));
        let mut mults = self.mults.clone();
        if crit {
            mults.push(crit_mult);
        }
        let damage = apply_mults(base, &mults);
        Blow {
            hit,
            crit,
            blocked,
            damage: Ql(u32::try_from(damage).unwrap_or(u32::MAX)),
        }
    }
}

/// The character's swing against `foe`, with the weapon it swings and the
/// weapon's skill; `None` with no weapon.
#[must_use]
pub fn character(
    content: &Content,
    world: &World,
    foe: &Foe,
) -> Option<(Swing, InstanceId, SkillId)> {
    let (instance, ql) = weapon(content, world)?;
    let item = world.bank.instances.get(&instance)?.item;
    let w = content.items.get(item).equip.as_ref()?.weapon.as_ref()?;
    let steps = quick(content, world, w.swing);
    let swing = at_foe(
        content,
        world,
        foe,
        (w.skill, ql),
        (w.damage, w.kind),
        steps,
    );
    let swing = rarer(content, world, instance, swing);
    Some((swing, instance, w.skill))
}

/// `swing` with what the rarity of its weapon `held` adds.
pub(crate) fn rarer(content: &Content, world: &World, held: InstanceId, mut swing: Swing) -> Swing {
    let tier = rarity::gives::tier_of(&world.bank, held);
    let rare = rarity::gives::weapon(content, tier);
    if rare > Mult::ZERO {
        swing.mults.push(body::more(rare));
    }
    swing
}

/// The character's blow of `damage` and its kind at `foe`, with `skill` and a
/// weapon of quality `ql`, `steps` long: a swing, or a shot.
#[must_use]
pub fn at_foe(
    content: &Content,
    world: &World,
    foe: &Foe,
    (skill, ql): (SkillId, Ql),
    (damage, kind): ((Ql, Ql), DmgKind),
    steps: u32,
) -> Swing {
    let tuning = &content.tuning.combat;
    let fighting = divided(world, tuning.fighting, tuning.fighting_divisor);
    let lasting: Vec<_> = mods::lasting(content, world).collect();
    let all = || fighting_mods(content, world, lasting.iter().copied());
    let held = trained(content, world, skill);
    let eff = with(content, world, skill, held, ql).0;
    let eff = eff.saturating_add(fighting);
    let eff = fold(all(), |t| matches!(t, Target::Accuracy), i64::from(eff));
    let eff = u32::try_from(eff).unwrap_or(u32::MAX);
    let creature = content.creatures.get(foe.creature);
    let defense = defense(content, foe);
    let might = fold(
        all(),
        |t| matches!(t, Target::Damage),
        i64::from(body::more(body::gives(content, world).damage).0),
    );
    let lands = lands_by(creature, kind, lasting.iter().copied());
    let crit = fold(
        lasting.iter().copied(),
        |t| matches!(t, Target::Crit),
        i64::from(tuning.crit.0),
    );
    let crit = Chance(u32::try_from(crit).unwrap_or(u32::MAX)).min(Chance::ONE);
    Swing {
        eff: Pts(eff),
        defense,
        hit: hits(content, Pts(eff), defense),
        block: roles::block(content, foe),
        crit,
        damage,
        mults: vec![
            tuning.ql_damage.at(i64::from(ql.0)),
            Mult(u32::try_from(might).unwrap_or(u32::MAX)),
            lands,
        ],
        steps,
    }
}

/// The share of a blow of `kind` by the character that lands on `creature`: over
/// one where it is weak to it, under one where it resists it, what goes through
/// armor (`Target::Through`) in.
#[must_use]
pub fn lands(content: &Content, world: &World, creature: &CreatureDef, kind: DmgKind) -> Mult {
    lands_by(creature, kind, mods::lasting(content, world))
}

/// [`lands`] with the bonuses `lasting`.
fn lands_by<'a>(
    creature: &CreatureDef,
    kind: DmgKind,
    lasting: impl Iterator<Item = (&'a Modifier, i64)>,
) -> Mult {
    let share = |of: &std::collections::BTreeMap<_, Mult>| of.get(&kind).map_or(0, |m| m.0);
    let takes = Mult::SCALE.saturating_add(share(&creature.more));
    let scale = i64::from(Mult::SCALE);
    let through = mods::share_by(lasting, |t| matches!(t, Target::Through));
    let left = Mult(u32::try_from((scale - through).clamp(0, scale)).unwrap_or(0));
    let armour = left.apply(u64::from(share(&creature.armour)));
    let armour = u32::try_from(armour).unwrap_or(u32::MAX);
    Mult(takes.saturating_sub(armour))
}

/// The chance a blow of `eff` hits against `defense`.
pub(super) fn hits(content: &Content, eff: Pts, defense: Pts) -> Chance {
    chance(&content.tuning.core, margin(eff, defense), false)
}

/// `s`'s points divided by `by`; 0 with no skill.
fn divided(world: &World, s: Option<SkillId>, by: u32) -> u32 {
    s.map_or(0, |s| world.skill(s).0.checked_div(by).unwrap_or(0))
}

/// The character's points in `skill`, a weapon's: at least the
/// tuning's `floor` of its Fighting.
fn trained(content: &Content, world: &World, skill: SkillId) -> Pts {
    let tuning = &content.tuning.combat;
    let fighting = tuning.fighting.map_or(Pts::ZERO, |s| world.skill(s));
    let least = tuning.floor.apply(u64::from(fighting.0));
    let least = Pts(u32::try_from(least).unwrap_or(u32::MAX));
    world.skill(skill).max(least)
}

/// What the character fights with beside its skills: its characteristics,
/// the `lasting` bonuses, and its fighting style.
fn fighting_mods<'a>(
    content: &'a Content,
    world: &'a World,
    lasting: impl Iterator<Item = (&'a Modifier, i64)>,
) -> impl Iterator<Item = (&'a Modifier, i64)> {
    let style = content.tuning.combat.style(world.hunt.style);
    let style = style.into_iter().flat_map(|s| &s.mods);
    let chars = char_mods(content, world);
    chars.chain(lasting).chain(style.map(|m| (m, 1)))
}

/// The character's effective skill `skill`, of which it has `points`, with a
/// thing of effective quality `ql` in hand: its parent's, the quality's and
/// its first characteristic's help in.
fn with(content: &Content, world: &World, skill: SkillId, points: Pts, ql: Ql) -> Pts {
    let core = &content.tuning.core;
    let def = content.skills.get(skill);
    let char_bonus = def.chars.first().map_or(Pts::ZERO, |&(ch, _)| {
        core.char_bonus.at(i64::from(world.char(ch).0))
    });
    let parent = divided(world, def.parent, core.parent_divisor);
    let parts = [parent, tool_bonus(core, ql).0, char_bonus.0];
    Pts(parts.iter().fold(points.0, |a, p| a.saturating_add(*p)))
}

/// The skill the character blocks with and the chance it blocks a blow that
/// hits, what is worn helping (`Target::Shield`); `None` with no shield.
#[must_use]
pub fn block(content: &Content, world: &World) -> Option<(SkillId, Chance)> {
    block_by(content, world, mods::lasting(content, world))
}

/// [`block`] with the bonuses `lasting`.
fn block_by<'a>(
    content: &Content,
    world: &World,
    lasting: impl Iterator<Item = (&'a Modifier, i64)>,
) -> Option<(SkillId, Chance)> {
    let (instance, ql) = shield(content, world)?;
    let item = world.bank.instances.get(&instance)?.item;
    let skill = content.items.get(item).equip.as_ref()?.shield?;
    let tier = rarity::gives::tier_of(&world.bank, instance);
    let chance = fold(
        lasting,
        |t| matches!(t, Target::Shield),
        i64::from(block_as(content, world, skill, (ql, tier)).0),
    );
    let chance = Chance(u32::try_from(chance).unwrap_or(u32::MAX));
    Some((skill, chance.min(Chance::ONE)))
}

/// The chance the character blocks a blow that hits with a shield of
/// quality `ql` that asks for `skill`.
#[must_use]
pub fn block_with(content: &Content, world: &World, skill: SkillId, ql: Ql) -> Chance {
    let eff = with(content, world, skill, world.skill(skill), ql);
    let chance = content.tuning.combat.block.at(i64::from(eff.0));
    chance.min(Chance::ONE)
}

/// [`block_with`] a shield of a tier: what that adds comes on top.
#[must_use]
pub fn block_as(
    content: &Content,
    world: &World,
    skill: SkillId,
    (ql, tier): (Ql, Rarity),
) -> Chance {
    let plain = block_with(content, world, skill, ql);
    let more = rarity::gives::shield(content, tier);
    Chance(plain.0.saturating_add(more.0)).min(Chance::ONE)
}

/// The length of the character's next swing; `None` with no weapon.
#[must_use]
pub fn character_steps(content: &Content, world: &World) -> Option<u32> {
    let (instance, _) = weapon(content, world)?;
    let item = world.bank.instances.get(&instance)?.item;
    let w = content.items.get(item).equip.as_ref()?.weapon.as_ref()?;
    Some(quick(content, world, w.swing))
}

/// The character's swing of `steps`, as quick as the characteristics make
/// it (`Target::SwingSpeed`: Quickness); at least 1.
fn quick(content: &Content, world: &World, steps: u32) -> u32 {
    let steps = fold(
        char_mods(content, world),
        |t| matches!(t, Target::SwingSpeed),
        i64::from(steps),
    );
    let steps = u32::try_from(steps).unwrap_or(u32::MAX).max(1);
    mods::faster_swing(content, world, steps)
}

/// `foe`'s swing against the character.
#[must_use]
pub fn foe(content: &Content, world: &World, foe: &Foe) -> Swing {
    let tuning = &content.tuning.combat;
    let creature = content.creatures.get(foe.creature);
    let prefix = prefix_mods(content, foe);
    let eff = fold(
        prefix.iter().map(|m| (*m, 1)),
        |t| matches!(t, Target::Accuracy),
        i64::from(creature.attack.0),
    );
    let eff = Pts(u32::try_from(eff).unwrap_or(u32::MAX));
    let fighting = tuning.fighting.map_or(Pts::ZERO, |s| world.skill(s));
    let fighting = tuning.fighting_defense.apply(u64::from(fighting.0));
    let lasting: Vec<_> = mods::lasting(content, world).collect();
    let defense = fold(
        fighting_mods(content, world, lasting.iter().copied()),
        |t| matches!(t, Target::Defense),
        i64::from(tuning.defense.0).saturating_add_unsigned(fighting),
    );
    let defense = Pts(u32::try_from(defense).unwrap_or(u32::MAX));
    let damage = fold(
        prefix.iter().map(|m| (*m, 1)),
        |t| matches!(t, Target::Damage),
        i64::from(Mult::SCALE),
    );
    let mut mults = vec![Mult(u32::try_from(damage).unwrap_or(u32::MAX))];
    let armour = gear::armour_by(content, world, creature.kind, lasting.iter().copied());
    if armour > Mult::ZERO {
        mults.push(Mult(Mult::SCALE.saturating_sub(armour.0)));
    }
    Swing {
        eff,
        defense,
        hit: hits(content, eff, defense),
        block: block_by(content, world, lasting.iter().copied())
            .map_or(Chance::ZERO, |(_, chance)| chance),
        crit: tuning.crit,
        damage: creature.damage,
        mults,
        steps: foe_steps(content, (foe.creature, foe.prefix)),
    }
}

/// The length of the swing of a foe of a creature and a prefix (at least 1):
/// the prefix's `SwingSpeed` makes it quicker or slower.
#[must_use]
pub fn foe_steps(content: &Content, (creature, prefix): (CreatureId, Option<PrefixId>)) -> u32 {
    let steps = content.creatures.get(creature).swing;
    let mods = prefix.map(|p| &content.prefixes.get(p).mods);
    mods::swing_by(mods.into_iter().flatten(), steps)
}

/// The defense of `foe`, with its prefix's modifiers.
pub(super) fn defense(content: &Content, foe: &Foe) -> Pts {
    let prefix = prefix_mods(content, foe);
    let defense = fold(
        prefix.iter().map(|m| (*m, 1)),
        |t| matches!(t, Target::Defense),
        i64::from(content.creatures.get(foe.creature).defense.0),
    );
    Pts(u32::try_from(defense).unwrap_or(u32::MAX))
}

/// The modifiers `foe`'s prefix carries.
fn prefix_mods<'a>(content: &'a Content, foe: &Foe) -> Vec<&'a crate::mods::Modifier> {
    foe.prefix
        .map_or_else(Vec::new, |p| content.prefixes.get(p).mods.iter().collect())
}

/// The character swings at the foe: the blow's wounds, the gains, and the
/// next swing started. Says whether the foe died; `None` (nothing drawn)
/// with no weapon or no foe.
pub(crate) fn by_character(
    content: &Content,
    world: &mut World,
    fight: &mut Fight,
    sink: &mut dyn Sink,
) -> Option<bool> {
    let foe = fight.foe.as_ref()?;
    let creature = foe.creature;
    let (swing, held, skill) = character(content, world, foe)?;
    let d = draws::<SWING_DRAWS>(&mut world.rng.combat).0;
    let tuning = &content.tuning.combat;
    let blow = swing.roll(tuning.crit_mult, d);
    sink.push(Event::Combat(CombatEvent::Swung {
        hit: blow.hit,
        crit: blow.crit,
        blocked: blow.blocked,
        damage: blow.damage,
    }));
    let taught = (skill, creature);
    train(
        content,
        world,
        (swing.steps, swing.hit),
        taught,
        blow.hit,
        sink,
    );
    gear::wear(content, world, held, swing.steps, sink);
    let dead = wounded(content, fight, blow.damage);
    fight.swing =
        shuyi_core::timer::Countdown::new(character_steps(content, world).unwrap_or(swing.steps));
    buffs::settle(world);
    Some(dead)
}

/// The gains of one of the character's swings: the weapon's skill, Fighting
/// and the style's characteristics, each by the actions' formula at the swing's
/// `chance` and length (a weapon's parent takes its share in `award`), as much
/// as the creature swung at teaches.
pub(crate) fn train(
    content: &Content,
    world: &mut World,
    (steps, chance): (u32, Chance),
    taught: (SkillId, CreatureId),
    hit: bool,
    sink: &mut dyn Sink,
) {
    let lesson = content.creatures.get(taught.1).lesson();
    // The same for each skill, and the dearest part of a blow.
    let fed = body::gain_mults(content, world);
    let tuning = &content.tuning.combat;
    if let (Some(fighting), Some(style)) = (tuning.fighting, tuning.style(world.hunt.style)) {
        let basis = Basis {
            lesson,
            base_gain: tuning.base_gain,
            steps,
            skill: world.skill(fighting),
            fail_gain: content.skills.get(fighting).fail_gain,
        };
        let by = gain::per_attempt(&content.tuning.core, &basis, chance, hit, &fed);
        gain::raise_chars(content, world, &style.chars, by, sink);
    }
    for (skill, base_gain) in trains(content, taught) {
        let basis = Basis {
            lesson,
            base_gain,
            steps,
            skill: world.skill(skill),
            fail_gain: content.skills.get(skill).fail_gain,
        };
        raise(content, world, (skill, &basis), (chance, hit), &fed, sink);
    }
}

/// What a fight with `creature` still teaches the character's Fighting, as a
/// share of all there is to learn from it, and the level up to which it teaches
/// all of it.
#[must_use]
pub fn teaches(content: &Content, world: &World, creature: CreatureId) -> (Mult, Pts) {
    let def = content.creatures.get(creature);
    let core = &content.tuning.core;
    let fighting = content.tuning.combat.fighting;
    let level = fighting.map_or(Pts::ZERO, |s| world.skill(s));
    let whole = |&&(_, share): &&(i64, i64)| share >= i64::from(Mult::SCALE);
    let points = core.outgrown_foe.points();
    let past = match points.last() {
        // Content that knows no end to it.
        Some(last) if whole(&last) => i64::from(Pts::MAX.0),
        _ => (points.iter().rfind(whole)).map_or(0, |&(over, _)| over),
    };
    let best = i64::from(def.match_for.0).saturating_add(past).max(0);
    let best = Pts(u32::try_from(best).unwrap_or(u32::MAX)).min(Pts::MAX);
    (def.lesson().share(core, level), best)
}

/// The skills a swing with a weapon of `weapon_skill` at `creature` trains, with
/// the gain of each per ten seconds of it.
pub(crate) fn trains(
    content: &Content,
    (weapon_skill, creature): (SkillId, CreatureId),
) -> impl Iterator<Item = (SkillId, Pts)> + use<> {
    let tuning = &content.tuning.combat;
    let teaches = content.creatures.get(creature).teaches;
    let own = teaches.apply(u64::from(tuning.fighting_gain.0));
    let own = Pts(u32::try_from(own).unwrap_or(u32::MAX));
    let fighting = tuning.fighting.map(|skill| (skill, own));
    let fighting = fighting.filter(|&(_, gain)| gain > Pts::ZERO);
    std::iter::once((weapon_skill, tuning.base_gain)).chain(fighting)
}

/// Raises `skill` by an attempt on `basis` at `chance`, a success or not, times
/// all of `fed`.
fn raise(
    content: &Content,
    world: &mut World,
    (skill, basis): (SkillId, &Basis),
    (chance, success): (Chance, bool),
    fed: &[Mult],
    sink: &mut dyn Sink,
) {
    let by = gain::per_attempt(&content.tuning.core, basis, chance, success, fed);
    let gains = Gains {
        skill: by,
        pre_tool: by,
        lesson: basis.lesson,
    };
    gain::award(content, world, skill, None, gains, sink);
}

/// The foe swings at the character: the blow's wounds on the body, or the
/// gain of a block, and the foe's next swing started. The caller checks the
/// thresholds.
pub(crate) fn by_foe(content: &Content, world: &mut World, fight: &mut Fight, sink: &mut dyn Sink) {
    let trap = fight.trap;
    let misses = trap::misses(fight);
    let Some(f) = fight.foe.as_mut() else {
        return;
    };
    let mut swing = foe(content, world, f);
    swing.steps = trap::slowed(trap, swing.steps);
    if misses {
        swing.hit = Chance::ZERO;
    }
    let d = draws::<SWING_DRAWS>(&mut world.rng.combat).0;
    let blow = swing.roll(content.tuning.combat.crit_mult, d);
    f.swing = shuyi_core::timer::Countdown::new(swing.steps);
    let lesson = content.creatures.get(f.creature).lesson();
    sink.push(Event::Combat(CombatEvent::Struck {
        hit: blow.hit,
        crit: blow.crit,
        blocked: blow.blocked,
        damage: blow.damage,
    }));
    if blow.blocked
        && let Some((skill, chance)) = block(content, world)
    {
        let basis = Basis {
            base_gain: content.tuning.combat.block_gain,
            steps: swing.steps,
            skill: world.skill(skill),
            fail_gain: Mult::ZERO,
            lesson,
        };
        let fed = body::gain_mults(content, world);
        raise(content, world, (skill, &basis), (chance, true), &fed, sink);
    }
    let armed = weapon(content, world).map(|(id, _)| id);
    for id in gear::fights_with(content, world) {
        if Some(id) != armed {
            gear::wear(content, world, id, swing.steps, sink);
        }
    }
    crate::body::wound(content, world, blow.damage);
    roles::after_blow(content, world, fight, blow, sink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_miss_or_a_block_deals_nothing_and_is_never_critical() {
        let mut swing = Swing {
            eff: Pts::ZERO,
            defense: Pts::ZERO,
            hit: Chance(500_000_000),
            block: Chance::ZERO,
            crit: Chance::ONE,
            damage: (Ql(10_000), Ql(30_000)),
            mults: vec![Mult::ONE],
            steps: 60,
        };
        let miss = swing.roll(Mult(15_000), [u32::MAX, 0, 0, 0]);
        assert_eq!(
            miss,
            Blow {
                hit: false,
                crit: false,
                blocked: false,
                damage: Ql::ZERO
            }
        );
        // d[0] = 0 hits; d[1] = 0 is the least damage; the crit is certain.
        let crit = swing.roll(Mult(15_000), [0, 0, 0, 0]);
        assert_eq!(
            crit,
            Blow {
                hit: true,
                crit: true,
                blocked: false,
                damage: Ql(15_000)
            }
        );
        // d[1] = u32::MAX is the most.
        let most = swing.roll(Mult(15_000), [0, u32::MAX, 0, 0]);
        assert_eq!(most.damage, Ql(45_000));
        // d[3] = 0 blocks what would have hit, and no miss.
        swing.block = Chance(100_000_000);
        let blocked = swing.roll(Mult(15_000), [0, 0, 0, 0]);
        assert_eq!(
            blocked,
            Blow {
                hit: false,
                crit: false,
                blocked: true,
                damage: Ql::ZERO
            }
        );
        assert!(!swing.roll(Mult(15_000), [u32::MAX, 0, 0, 0]).blocked);
        assert!(swing.roll(Mult(15_000), [0, 0, 0, u32::MAX]).hit);
    }
}
