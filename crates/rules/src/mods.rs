//! Modifiers (`docs/architecture.md` §10.2): one fold of every bonus
//! (characteristics, gear, rarity, enchants, buffs, stations, tracks,
//! familiarity), with the breakdown a tooltip shows.
//!
//! Ticket 0203 gave the shape content writes a modifier in ([`Modifier`]);
//! ticket 0309 the one list of what holds ([`lasting`]) and who reads it:
//!
//! | Target | Read by |
//! |---|---|
//! | `Speed` | [`faster`], after an action's shortest time |
//! | `Chance` | `work::check::fed`, which costs no skill |
//! | `Effective` | `work::check::Parts::help`, as a tool's help |
//! | `Double`, `Refund` | `work::once`, by [`again`] and, with a tool in hand, [`twice_or_back`] |
//! | `Ql` | [`crate::gear::more_ql`], of the tool's metal alone |
//! | `Wear` | [`crate::gear::metal::wear_every`], of the tool's metal alone |
//! | `Damage`, `Accuracy`, `Defense`, `SwingSpeed` | `combat::swing` |
//! | `Crit`, `Through`, `Shield` | `combat::swing` |
//! | `Armour`, a share of a blow | [`crate::gear::armour`] |
//! | `Healing`, a share | `body::heal_every` |
//! | `Gain(All)`, a share | `body::gain_mults`; [`crate::fed`] names each. Lessons are apart ([`crate::lessons`]) |
//! | `Lasts`, a share | `body::lasts` |
//! | `Healing`, a share | `body::heal_every` |
//! | `OfflineCap` | `away::cap_seconds` |
//! | `Growth` | [`faster_growth`]: a crop as it is sown, the ranch's young |
//! | `Prices` | `bank_cmd::sale_of`, by [`prices`] |
//! | `Healing` | `body::heal_every` |
//! | `Gives`, `Strikes` | `ranch::coats`, for a store's units and a beast's blows |
//! | `RarityGap` | `rarity`, as each wait is drawn |
//!
//! A target no table row names waits for its system. What a tool's metal gives is
//! no lasting bonus: it holds for the work done with that tool ([`Gathered::of`]).

use serde::Deserialize;

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::content::kinds::creature::DmgKind;
use crate::gear::metal::Second;
use crate::ids::{GroupId, InstanceId, SkillId, SpeciesId};
use crate::state::World;
use crate::units::dec::{parse_duration, parse_signed};
use crate::units::{Chance, DecError, Mult, Pts, Steps};
use crate::{draughts, fires, gear, home, hunt, medicine, pets, projects, ranch, roads, wardrobe};

/// Which actions a modifier reaches. Content writes skills and groups by
/// their string ids (`Sel<String, String>`); the built one holds dense ids.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Sel<S = SkillId, G = GroupId> {
    /// Every action.
    All,
    /// One skill's actions.
    Skill(S),
    /// The actions of a sidebar group's skills.
    Group(G),
    /// One kind of action.
    Kind(ActionKind),
}

impl Sel {
    /// Whether it reaches the action `def`.
    #[must_use]
    pub fn reaches(&self, content: &Content, def: &ActionDef) -> bool {
        match *self {
            Sel::All => true,
            Sel::Skill(skill) => skill == def.skill,
            Sel::Group(group) => content
                .skills
                .get(def.skill)
                .page
                .is_some_and(|page| content.pages.get(page).group == group),
            Sel::Kind(kind) => kind == def.kind,
        }
    }
}

/// A kind of food, by the tag its item has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Served {
    /// On a plate: the tag `dish`.
    Dish,
    /// In a cup: the tag `drink`. A tonic is medicine, and none.
    Drink,
}

impl Served {
    /// The tag of its items.
    // check-text: not player text, tags
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Served::Dish => "dish",
            Served::Drink => "drink",
        }
    }
}

/// What a modifier changes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Target<S = Sel> {
    /// Effective skill.
    Effective(S),
    /// Success chance.
    Chance(S),
    /// Skill gained.
    Gain(S),
    /// Skill gained before the headroom.
    GainBase(S),
    /// Attempt time.
    Speed(S),
    /// Quality made.
    Ql(S),
    /// Chance of an input given back.
    Refund(S),
    /// Chance of a doubled output.
    Double(S),
    /// Tool wear.
    Wear(S),
    /// Forbids a kind of action.
    Blocks(ActionKind),
    /// Nutrition.
    Nutrition,
    /// How long a meal of one kind lasts.
    Lasts(Served),
    /// How much away time counts.
    OfflineCap,
    /// Time between lucky moments.
    RarityGap,
    /// Damage dealt.
    Damage,
    /// Chance to hit.
    Accuracy,
    /// Chance to dodge or parry.
    Defense,
    /// Damage taken of one kind.
    Armour(DmgKind),
    /// Swing time.
    SwingSpeed,
    /// Most favor.
    FavorMax,
    /// Favor regained.
    FavorRegen,
    /// Prices sold at.
    Prices,
    /// How long crops and young animals take to grow.
    Growth,
    /// Completions counted for familiarity.
    Familiar(S),
    /// The power a cast puts on a thing.
    EnchantPower,
    /// Chance of a critical hit.
    Crit,
    /// The share of a foe's armour a blow passes by.
    Through,
    /// Chance to block with a shield.
    Shield,
    /// How fast wounds heal.
    Healing,
    /// Dread taken from a ghost.
    Calm,
    /// How much every animal of one kind gives. Written by a kind's `set`
    /// alone (`content::kinds::animal`).
    #[serde(skip)]
    Gives(SpeciesId),
    /// How hard every beast of one kind strikes, written the same way.
    #[serde(skip)]
    Strikes(SpeciesId),
}

/// How a modifier changes its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Adds this, at the target's scale ([`Target::add_digits`]).
    Add(i64),
    /// Multiplies by one plus this, in ten-thousandths: 500 is +5%.
    Pct(i32),
    /// Forbids it.
    Block,
}

/// How content writes an [`Op`]: `Add("0.1")`, `Pct("-0.2%")`, `Block`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawOp {
    /// A signed amount at the target's scale (a duration for time targets).
    Add(String),
    /// A signed share: `"5%"`, `"0.05"`.
    Pct(String),
    /// Forbids it.
    Block,
}

/// One modifier: a target and how it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modifier {
    /// What it changes.
    pub target: Target,
    /// How.
    pub op: Op,
}

/// A modifier as content writes it: `(target: Damage, op: Pct("0.5%"))`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawModifier {
    /// What it changes, skills and groups by string id.
    pub target: Target<Sel<String, String>>,
    /// How.
    pub op: RawOp,
}

impl<S> Target<S> {
    /// The decimal places an `Add` to it is written at; `None` for a
    /// duration (written `"1h"`) or a target nothing adds to.
    #[must_use]
    pub fn add_digits(&self) -> Option<u32> {
        match self {
            Target::Effective(_)
            | Target::Gain(_)
            | Target::GainBase(_)
            | Target::Accuracy
            | Target::Defense => Some(6),
            Target::Chance(_) | Target::Crit | Target::Shield => Some(9),
            Target::OfflineCap | Target::RarityGap | Target::Blocks(_) => None,
            _ => Some(4),
        }
    }

    /// The same target with its selection mapped by `f`.
    pub fn map<T, E>(self, f: impl FnOnce(S) -> Result<T, E>) -> Result<Target<T>, E> {
        Ok(match self {
            Target::Effective(s) => Target::Effective(f(s)?),
            Target::Chance(s) => Target::Chance(f(s)?),
            Target::Gain(s) => Target::Gain(f(s)?),
            Target::GainBase(s) => Target::GainBase(f(s)?),
            Target::Speed(s) => Target::Speed(f(s)?),
            Target::Ql(s) => Target::Ql(f(s)?),
            Target::Refund(s) => Target::Refund(f(s)?),
            Target::Double(s) => Target::Double(f(s)?),
            Target::Wear(s) => Target::Wear(f(s)?),
            Target::Blocks(k) => Target::Blocks(k),
            Target::Nutrition => Target::Nutrition,
            Target::Lasts(k) => Target::Lasts(k),
            Target::OfflineCap => Target::OfflineCap,
            Target::RarityGap => Target::RarityGap,
            Target::Damage => Target::Damage,
            Target::Accuracy => Target::Accuracy,
            Target::Defense => Target::Defense,
            Target::Armour(k) => Target::Armour(k),
            Target::SwingSpeed => Target::SwingSpeed,
            Target::FavorMax => Target::FavorMax,
            Target::FavorRegen => Target::FavorRegen,
            Target::Prices => Target::Prices,
            Target::Growth => Target::Growth,
            Target::Familiar(s) => Target::Familiar(f(s)?),
            Target::EnchantPower => Target::EnchantPower,
            Target::Crit => Target::Crit,
            Target::Through => Target::Through,
            Target::Shield => Target::Shield,
            Target::Healing => Target::Healing,
            Target::Calm => Target::Calm,
            Target::Gives(species) => Target::Gives(species),
            Target::Strikes(species) => Target::Strikes(species),
        })
    }
}

impl RawOp {
    /// The op for `target`, its amount read at the target's scale.
    pub fn resolve<S>(&self, target: &Target<S>) -> Result<Op, DecError> {
        match self {
            RawOp::Block => Ok(Op::Block),
            RawOp::Pct(text) => {
                let raw = parse_signed(text, 4)?;
                i32::try_from(raw)
                    .map(Op::Pct)
                    .map_err(|_| DecError::OutOfRange)
            }
            RawOp::Add(text) => {
                if let Some(digits) = target.add_digits() {
                    return parse_signed(text, digits).map(Op::Add);
                }
                let (sign, body) = match text.trim().strip_prefix('-') {
                    Some(body) => (-1, body),
                    None => (1, text.trim()),
                };
                let steps = Steps(u64::from(parse_duration(body)?));
                Ok(Op::Add(sign * i64::try_from(steps.0).unwrap_or(i64::MAX)))
            }
        }
    }
}

/// The most often a job brings double, or gives its materials back: half.
pub const MOST_AGAIN: i64 = 5_000;

/// **The one list of lasting bonuses**: what is built, owned at home, worn
/// or followed, each modifier with how many times it counts. The
/// characteristics are apart ([`everything`] has both). A system with a
/// bonus of its own chains one line here and nowhere else.
pub fn lasting<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    projects::mods(content, world)
        .chain(home::mods(content, world))
        .chain(gear::worn_mods(content, world))
        .chain(ranch::beside::mods(content, world))
        .chain(ranch::coats::mods(content, world))
        .chain(roads::mods(content, world))
        .chain(pets::mods(content, world))
        .chain(hunt::mods(content, world))
        .chain(medicine::mods(content, world))
        .chain(draughts::mods(content, world))
}

/// The characteristics' modifiers and the [`lasting`] ones.
pub fn everything<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    char_mods(content, world).chain(lasting(content, world))
}

/// The [`lasting`] bonuses that count for the work `def`, what the station
/// that serves it gives, and the work clothes that help it, which put
/// themselves on.
pub fn for_work<'a>(
    content: &'a Content,
    world: &'a World,
    def: &'a ActionDef,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    lasting(content, world)
        .chain(fires::helps(content, world, def))
        .chain(wardrobe::mods(content, world, def))
}

/// The [`for_work`] bonuses of one attempt, looked for once: each reader of
/// them would else go through everything owned again, and a day away is
/// thousands of attempts.
pub(crate) struct Gathered<'a> {
    all: Vec<(&'a Modifier, i64)>,
    /// How many of them, the first, are [`lasting`].
    lasting: usize,
    /// Where those of the tool's metal begin: the last ones.
    tool: usize,
}

impl<'a> Gathered<'a> {
    /// Those of the work `def`, done with the tool `hand`.
    pub fn of(
        content: &'a Content,
        world: &'a World,
        def: &'a ActionDef,
        hand: Option<InstanceId>,
    ) -> Gathered<'a> {
        Gathered::beside(
            lasting(content, world).collect(),
            content,
            world,
            (def, hand),
        )
    }

    /// [`Gathered::of`] with the [`lasting`] ones in `all` already: they are the same
    /// for all work, so that who weighs much of it looks for them once.
    pub fn beside(
        mut all: Vec<(&'a Modifier, i64)>,
        content: &'a Content,
        world: &'a World,
        (def, hand): (&'a ActionDef, Option<InstanceId>),
    ) -> Gathered<'a> {
        let lasting = all.len();
        all.extend(fires::helps(content, world, def));
        all.extend(wardrobe::mods(content, world, def));
        let tool = all.len();
        all.extend(gear::tool_mods(content, &world.bank, hand));
        Gathered { all, lasting, tool }
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = (&'a Modifier, i64)> + '_ {
        self.all.iter().copied()
    }

    /// The [`lasting`] ones.
    pub fn lasting(&self) -> impl Iterator<Item = (&'a Modifier, i64)> + '_ {
        self.all[..self.lasting].iter().copied()
    }

    /// [`twice_or_back`] of the work `def`.
    pub fn twice_or_back(&self, content: &Content, def: &ActionDef) -> (Chance, Chance) {
        let (others, tool) = self.all.split_at(self.tool);
        twice_or_back(content, def, others, tool)
    }
}

/// The chance that a success of `def` brings double, and that it uses nothing
/// up, by the bonuses `others` and those of the tool's metal, `tool`: each at
/// most half. A metal's chance of a second one gives the materials back where
/// there can be no second ([`gear::metal::second`]).
pub(crate) fn twice_or_back(
    content: &Content,
    def: &ActionDef,
    others: &[(&Modifier, i64)],
    tool: &[(&Modifier, i64)],
) -> (Chance, Chance) {
    let doubles =
        |m: &Modifier| matches!(&m.target, Target::Double(sel) if sel.reaches(content, def));
    let refunds =
        |m: &Modifier| matches!(&m.target, Target::Refund(sel) if sel.reaches(content, def));
    let (gathers, makes) = (def.kind == ActionKind::Gather, def.kind == ActionKind::Make);
    let second = gear::metal::second(content, def);
    let of_tool = |what| {
        let own = tool.iter().filter(move |_| second == Some(what));
        own.filter(|(m, _)| doubles(m))
    };
    let twice = others
        .iter()
        .filter(|(m, _)| (gathers || makes) && doubles(m));
    let back = others.iter().filter(|(m, _)| makes && refunds(m));
    let chance = |all: &mut dyn Iterator<Item = &(&Modifier, i64)>| {
        let all: Vec<(&Modifier, i64)> = all.copied().collect();
        again_by(all.into_iter(), |_| true)
    };
    (
        chance(&mut twice.chain(of_tool(Second::Twice))),
        chance(&mut back.chain(of_tool(Second::Back))),
    )
}

/// The shares of `mods` for the targets `matches` accepts, in ten-thousandths
/// (an `Add` to a share counts as one): those below 0 added up, and those
/// above.
fn shares<'a>(
    mods: impl Iterator<Item = (&'a Modifier, i64)>,
    matches: impl Fn(&Target) -> bool,
) -> (i64, i64) {
    let of = mods.filter(|(m, _)| matches(&m.target));
    of.fold((0i64, 0i64), |(less, more), (m, times)| {
        let by = match m.op {
            Op::Add(a) => a,
            Op::Pct(p) => i64::from(p),
            Op::Block => 0,
        };
        let by = by.saturating_mul(times);
        (
            less.saturating_add(by.min(0)),
            more.saturating_add(by.max(0)),
        )
    })
}

/// `steps` made quicker by `less` and slower by `more`: one floor, at least 1.
///
/// ```text
/// steps x (1 + more) / (1 + less)
/// ```
///
/// `Pct("-2%")` on a time is **2% faster**: 2% more jobs an hour, whatever
/// else helps, so no bonus is worth less for the others and none needs a
/// limit.
pub(crate) fn quicker(steps: u32, (less, more): (i64, i64)) -> u32 {
    let scale = i128::from(Mult::SCALE);
    let steps = i128::from(steps) * (scale + i128::from(more));
    let steps = steps / (scale - i128::from(less)).max(1);
    u32::try_from(steps).unwrap_or(u32::MAX).max(1)
}

/// The length of an attempt of `def` that takes `steps` without the
/// [`lasting`] bonuses. They go under the action's shortest time, their
/// shares added and applied once ([`quicker`]). Skill is gained by time, so faster
/// work brings more goods an hour and the same skill.
#[must_use]
pub fn faster(content: &Content, world: &World, def: &ActionDef, steps: u32) -> u32 {
    faster_by(content, def, for_work(content, world, def), steps)
}

/// [`faster`] by `mods`.
pub(crate) fn faster_by<'a>(
    content: &Content,
    def: &ActionDef,
    mods: impl Iterator<Item = (&'a Modifier, i64)>,
    steps: u32,
) -> u32 {
    let by = shares(
        mods,
        |t| matches!(t, Target::Speed(sel) if sel.reaches(content, def)),
    );
    quicker(steps, by)
}

/// The length of a swing of `steps` with the [`lasting`] bonuses and what the
/// worn armour weighs.
#[must_use]
pub fn faster_swing(content: &Content, world: &World, steps: u32) -> u32 {
    let (less, more) = shares(lasting(content, world), |t| matches!(t, Target::SwingSpeed));
    let worn = i64::from(gear::slows(content, world).0);
    quicker(steps, (less, more.saturating_add(worn)))
}

/// The length of a swing of `steps` with `mods` alone (a foe's prefix).
pub(crate) fn swing_by<'a>(mods: impl Iterator<Item = &'a Modifier>, steps: u32) -> u32 {
    let mods = mods.map(|m| (m, 1));
    quicker(steps, shares(mods, |t| matches!(t, Target::SwingSpeed)))
}

/// The [`lasting`] shares for the targets `matches` accepts, added up, in
/// ten-thousandths.
#[must_use]
pub fn share(content: &Content, world: &World, matches: impl Fn(&Target) -> bool) -> i64 {
    share_by(lasting(content, world), matches)
}

/// [`share`] of `mods`.
pub(crate) fn share_by<'a>(
    mods: impl Iterator<Item = (&'a Modifier, i64)>,
    matches: impl Fn(&Target) -> bool,
) -> i64 {
    let (less, more) = shares(mods, matches);
    less.saturating_add(more)
}

/// The length of a growth of `steps` with the [`lasting`] bonuses
/// ([`Target::Growth`]).
#[must_use]
pub fn faster_growth(content: &Content, world: &World, steps: u32) -> u32 {
    let by = shares(lasting(content, world), |t| matches!(t, Target::Growth));
    quicker(steps, by)
}

/// What the [`lasting`] bonuses multiply all skill gained by
/// (`Target::Gain(All)`, the only one read).
#[must_use]
pub fn gain(content: &Content, world: &World) -> Mult {
    gain_by(lasting(content, world))
}

/// [`gain`] by `mods`.
pub(crate) fn gain_by<'a>(mods: impl Iterator<Item = (&'a Modifier, i64)>) -> Mult {
    one_and_by(mods, gains)
}

/// Whether `target` is all skill gained.
pub(crate) const fn gains(target: &Target) -> bool {
    matches!(target, Target::Gain(Sel::All))
}

/// What the [`lasting`] bonuses multiply the time a meal of `kind` lasts by.
#[must_use]
pub fn lasts(content: &Content, world: &World, kind: Served) -> Mult {
    one_and(
        content,
        world,
        |t| matches!(t, Target::Lasts(k) if *k == kind),
    )
}

/// How much faster the [`lasting`] bonuses heal wounds (`Target::Healing`).
#[must_use]
pub fn healing(content: &Content, world: &World) -> Mult {
    one_and(content, world, |t| matches!(t, Target::Healing))
}

/// What the [`lasting`] bonuses multiply every price sold at by.
#[must_use]
pub fn prices(content: &Content, world: &World) -> Mult {
    one_and(content, world, |t| matches!(t, Target::Prices))
}

/// One and the [`lasting`] shares for the targets `matches` accepts.
fn one_and(content: &Content, world: &World, matches: impl Fn(&Target) -> bool) -> Mult {
    one_and_by(lasting(content, world), matches)
}

/// One and the shares of `mods` for the targets `matches` accepts.
pub(crate) fn one_and_by<'a>(
    mods: impl Iterator<Item = (&'a Modifier, i64)>,
    matches: impl Fn(&Target) -> bool,
) -> Mult {
    let (less, more) = shares(mods, matches);
    let factor = i64::from(Mult::SCALE)
        .saturating_add(more)
        .saturating_add(less)
        .max(0);
    Mult(u32::try_from(factor).unwrap_or(u32::MAX))
}

/// The chance the [`for_work`] bonuses give `def` through the targets
/// `matches` accepts ([`Target::Double`], [`Target::Refund`]): at most half.
#[must_use]
pub fn again(
    content: &Content,
    world: &World,
    def: &ActionDef,
    matches: impl Fn(&Target) -> bool,
) -> Chance {
    again_by(for_work(content, world, def), matches)
}

/// [`again`] by `mods`.
pub(crate) fn again_by<'a>(
    mods: impl Iterator<Item = (&'a Modifier, i64)>,
    matches: impl Fn(&Target) -> bool,
) -> Chance {
    let (less, more) = shares(mods, matches);
    let share = more.saturating_add(less);
    let share = u32::try_from(share.clamp(0, MOST_AGAIN)).unwrap_or(0);
    Chance(share * (Chance::ONE.0 / Mult::SCALE))
}

/// `base` with `mods` applied for the targets `matches` accepts, each
/// counted `times` (a characteristic's per-point modifiers count once per
/// whole point above its base): `(base + Σ Add) × (1 + Σ Pct)`, one floor,
/// never below 0.
pub(crate) fn fold<'a>(
    mods: impl Iterator<Item = (&'a Modifier, i64)>,
    matches: impl Fn(&Target) -> bool,
    base: i64,
) -> i64 {
    let (mut add, mut pct) = (0i64, 0i64);
    for (m, times) in mods {
        if !matches(&m.target) {
            continue;
        }
        match m.op {
            Op::Add(a) => add = add.saturating_add(a.saturating_mul(times)),
            Op::Pct(p) => pct = pct.saturating_add(i64::from(p).saturating_mul(times)),
            Op::Block => {}
        }
    }
    let scale = i64::from(Mult::SCALE);
    let factor = scale.saturating_add(pct).max(0);
    let sum = base.saturating_add(add).max(0);
    i64::try_from(i128::from(sum) * i128::from(factor) / i128::from(scale)).unwrap_or(i64::MAX)
}

/// Every characteristic's per-point modifiers, each with its whole points
/// above the characteristic's base.
pub(crate) fn char_mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    content.chars.iter().flat_map(move |(id, def)| {
        let above = i64::from(world.char(id).0.saturating_sub(def.base.0) / Pts::SCALE);
        def.per_point.iter().map(move |m| (m, above))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ops_read_at_the_targets_scale() {
        let pct = RawOp::Pct("0.5%".into());
        assert_eq!(pct.resolve(&Target::<Sel>::Damage), Ok(Op::Pct(50)));
        let add = RawOp::Add("0.1".into());
        assert_eq!(add.resolve(&Target::<Sel>::Defense), Ok(Op::Add(100_000)));
        assert_eq!(add.resolve(&Target::<Sel>::Nutrition), Ok(Op::Add(1_000)));
        let time = RawOp::Add("-1m".into());
        assert_eq!(
            time.resolve(&Target::<Sel>::OfflineCap),
            Ok(Op::Add(-3_600))
        );
        assert_eq!(RawOp::Block.resolve(&Target::<Sel>::Damage), Ok(Op::Block));
    }
}
