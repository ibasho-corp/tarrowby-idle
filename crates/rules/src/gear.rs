//! Equipping and unequipping, slots and the stats gear gives.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1). Ticket 0205 adds the tool part (§9.5): which
//! owned tool an action uses. Ticket 0219 adds `GearCmd::Wear` and the hands:
//! what is worn in a slot is used there, and with nothing worn the best owned
//! thing for it is. Ticket 0309 adds the body's slots and rings, what worn
//! armour takes off a blow ([`armour`]) and what worn things give
//! ([`worn_mods`]). Tickets 0663 and 0664 add what a tool's metal gives
//! ([`metal()`]) and which tool is used ([`best_tool`]).
//!
//! Use lowers a thing's quality slowly ([`wear`], ticket 0231): after each
//! `wear_every` of use, by `wear_share` of what it has, down to
//! quality 1. Nothing ever breaks, and work never stops for it. A tool of some
//! metals wears more slowly ([`metal::wear_every`]).
//!
//! ```text
//! 12h of use = 72 x 10 minutes, each x 0.999      93% of the quality is left
//! ```

use serde::{Deserialize, Serialize};

use crate::allow::{self, Taker};
use crate::combat::SetDef;
use crate::content::Content;
use crate::content::kinds::creature::DmgKind;
use crate::content::kinds::item::{ArmourDef, EquipDef};
use crate::event::{Event, Sink};
use crate::ids::{InstanceId, ItemId, SkillId, SlotId, ToolKind};
use crate::improve;
use crate::mods::{self, Modifier, Target};
use crate::rarity;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Instance, World};
use crate::units::{Mult, Ql};
use crate::wardrobe;

pub mod metal;
pub mod pick;

pub(crate) use metal::samples;
pub use metal::{
    Samples, Second, Work, helps, helps_at, metal, more_ql, rough, sample_of, sampled, second,
    tool_mods, tool_rank,
};
pub(crate) use pick::Rack;
pub use pick::{ToolPick, ToolPicks, best_tool, tool_of};

/// The slot a weapon is held in.
pub const MAIN_HAND: &str = "main_hand";
/// The slot a shield is held in.
pub const OFF_HAND: &str = "off_hand";
/// The slots of armour, each with the share of every blow it takes: a head's
/// 15%, and so on; a whole set takes it all.
pub const BODY: [(&str, Mult); 6] = [
    ("head", Mult(1_500)),
    ("torso", Mult(3_500)),
    ("arms", Mult(1_200)),
    ("hands", Mult(800)),
    ("legs", Mult(2_000)),
    ("feet", Mult(1_000)),
];
/// The most worn armour takes off a blow.
pub const ARMOUR_MOST: Mult = Mult(6_000);
/// The text key of a `Wear` refused because the item goes in no slot.
pub const REFUSED_NOT_WORN: &str = "refused.not_worn";

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GearCmd {
    /// Wears or holds this owned thing in its slot, in place of what is
    /// there (which stays in the bank).
    Wear(InstanceId),
    /// Takes off what is worn or held in this slot; it stays in the bank.
    TakeOff(SlotId),
    /// Wears it in this one of the slots it goes in, as a ring on the hand
    /// picked; where `Wear` puts it while this one is full and the other is
    /// empty, and for a slot it doesn't go in.
    WearIn(InstanceId, SlotId),
}

/// Applies `cmd`: an instance this world lacks and an empty slot are
/// `Unknown`, and a thing that goes in no slot a `Rule` refusal.
pub(crate) fn apply(sim: &mut Sim, cmd: &GearCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    let id = match *cmd {
        GearCmd::Wear(id) | GearCmd::WearIn(id, _) => id,
        GearCmd::TakeOff(slot) => {
            let worn = sim.world.equipped.remove(&slot);
            return worn.map(|_| ()).ok_or(Refusal::Unknown);
        }
    };
    let held = sim.world.bank.instances.get(&id).ok_or(Refusal::Unknown)?;
    let equip = sim.content.items.get(held.item).equip.as_ref();
    let equip = equip.ok_or(Refusal::Rule(REFUSED_NOT_WORN))?;
    if wardrobe::is_for_work(&sim.content, held.item) {
        // Work clothes put themselves on.
        return Err(Refusal::Rule(REFUSED_NOT_WORN));
    }
    if sim.world.equipped.values().any(|&worn| worn == id) {
        return Ok(());
    }
    let mut slot = goes_in(&sim.content, &sim.world, equip);
    if let GearCmd::WearIn(_, at) = *cmd {
        let full = |slot| sim.world.equipped.contains_key(&slot);
        let fits = equip.slot == at || equip.also == Some(at);
        if fits && (full(slot) || !full(at)) {
            slot = at;
        }
    }
    let id = sim.world.own(id);
    sim.world.equipped.insert(slot, id);
    Ok(())
}

/// The slot a thing of `equip` goes in: its own; of two (rings), the empty
/// one, else the one whose thing sells for less.
#[must_use]
pub fn goes_in(content: &Content, world: &World, equip: &EquipDef) -> SlotId {
    let Some(also) = equip.also else {
        return equip.slot;
    };
    let price = |slot: SlotId| {
        let held = world.equipped.get(&slot);
        let held = held.and_then(|id| world.bank.instances.get(id))?;
        let value = content.items.get(held.item).value.0;
        let by = content.tuning.core.price_by_ql.at(i64::from(held.ql.0));
        Some(u128::from(value) * u128::from(by.0))
    };
    if price(also) < price(equip.slot) {
        also
    } else {
        equip.slot
    }
}

/// Puts `id`, just bought or made, in its slot if it is only for fighting (no tool)
/// and nothing is worn there. Work clothes put themselves on
/// (`crate::wardrobe`).
pub(crate) fn take_up(content: &Content, world: &mut World, id: InstanceId) {
    let Some(inst) = world.bank.instances.get(&id) else {
        return;
    };
    let def = content.items.get(inst.item);
    let for_work = wardrobe::is_for_work(content, inst.item);
    let equip = def.equip.as_ref();
    if let Some(equip) = equip.filter(|_| def.tool.is_none() && !for_work) {
        let slot = goes_in(content, world, equip);
        world.equipped.entry(slot).or_insert(id);
    }
}

/// What the character uses in slot `slot`: what is worn there if it `fits`,
/// else of the owned things that do the highest quality with its tier's help
/// ([`rarity::rank`]), then the first by `Singles::of_items` (as tools are picked, §9.5).
/// `fits` has the items that do, in ascending order. Says the instance and its quality.
fn in_slot(
    content: &Content,
    world: &World,
    slot: &str,
    fits: &[ItemId],
) -> Option<(InstanceId, Ql)> {
    let ranked = |(id, inst): (InstanceId, &Instance)| (id, inst.ql, rarity::rank(content, inst));
    let usable = |id: &InstanceId| {
        let inst = world.bank.instances.get(id)?;
        let fits = fits.binary_search(&inst.item).is_ok();
        fits.then(|| ranked((*id, inst)))
    };
    let worn = content.slots.get(slot);
    let worn = worn.and_then(|slot| world.equipped.get(&slot));
    let used = worn.and_then(usable).or_else(|| {
        let owned = world.bank.instances.of_items(fits).into_iter().map(ranked);
        // Of those as good as each other the first used comes first: only a strictly
        // better one replaces it.
        owned.reduce(|best, next| if next.2 > best.2 { next } else { best })
    });
    used.map(|(id, ql, _)| (id, ql))
}

/// The weapon the character swings, and its quality ([`in_slot`]).
#[must_use]
pub fn weapon(content: &Content, world: &World) -> Option<(InstanceId, Ql)> {
    in_slot(content, world, MAIN_HAND, &content.uses.weapons)
}

/// Whether the weapon in use takes both hands.
#[must_use]
pub fn both_hands(content: &Content, world: &World) -> bool {
    let held = weapon(content, world).and_then(|(id, _)| world.bank.instances.get(&id));
    let equip = held.and_then(|i| content.items.get(i.item).equip.as_ref());
    equip.is_some_and(|e| e.weapon.as_ref().is_some_and(|w| w.two_handed))
}

/// The shield the character blocks with, and its quality ([`in_slot`]); none
/// beside a weapon for both hands, whose shield stays where it is, unused.
#[must_use]
pub fn shield(content: &Content, world: &World) -> Option<(InstanceId, Ql)> {
    if both_hands(content, world) {
        return None;
    }
    in_slot(content, world, OFF_HAND, &content.uses.shields)
}

/// What a thing is for: two of one kind do the same work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A tool of this kind.
    Tool(ToolKind),
    /// A weapon that is no tool, of this group of skills.
    Weapon(SkillId),
    /// A shield.
    Shield,
}

/// The kind of tool, weapon or shield `item` is, if it is one.
#[must_use]
pub fn kind(content: &Content, item: ItemId) -> Option<Kind> {
    let def = content.items.get(item);
    if let Some(tool) = &def.tool {
        return Some(Kind::Tool(tool.kind));
    }
    let equip = def.equip.as_ref()?;
    if equip.shield.is_some() {
        return Some(Kind::Shield);
    }
    Some(Kind::Weapon(group(content, equip.weapon.as_ref()?.skill)))
}

/// The group weapon skill `skill` is in: its parent, or itself with none.
#[must_use]
pub fn group(content: &Content, skill: SkillId) -> SkillId {
    content.skills.get(skill).parent.unwrap_or(skill)
}

/// Whether `item` is worn by a fight: a weapon, a shield or armour, and no
/// ring, charm or work clothes.
fn fights(content: &Content, item: ItemId) -> bool {
    let equip = content.items.get(item).equip.as_ref();
    equip.is_some_and(|e| e.weapon.is_some() || e.shield.is_some() || e.armour.is_some())
}

/// What is worn and in use, whatever for: not a shield beside a weapon for
/// both hands.
pub(crate) fn in_use<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = InstanceId> + 'a {
    let hands = [MAIN_HAND, OFF_HAND].map(|slot| content.slots.get(slot));
    let worn = world.equipped.iter();
    let worn = worn.filter(move |(slot, _)| !hands.contains(&Some(**slot)));
    let held = [weapon(content, world), shield(content, world)];
    let held = held.into_iter().flatten().map(|(id, _)| id);
    worn.map(|(_, &id)| id).chain(held)
}

/// What the character fights with: the weapon, the shield and the armour it
/// wears, each once.
#[must_use]
pub fn fights_with(content: &Content, world: &World) -> Vec<InstanceId> {
    let used = in_use(content, world).filter(|id| {
        let held = world.bank.instances.get(id);
        held.is_some_and(|i| fights(content, i.item))
    });
    let mut all: Vec<InstanceId> = used.collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The sets some of whose pieces are worn, each with how many are.
#[must_use]
pub fn sets<'a>(content: &'a Content, world: &World) -> Vec<(&'a SetDef, u32)> {
    let all = content.tuning.combat.sets.iter();
    let worn = |set: &SetDef| {
        let pieces = world.equipped.values().filter(|id| {
            let held = world.bank.instances.get(id);
            let equip = held.and_then(|i| content.items.get(i.item).equip.as_ref());
            let armour = equip.and_then(|e| e.armour.as_ref());
            armour.is_some_and(|a| a.set.as_deref() == Some(&set.id))
        });
        u32::try_from(pieces.count()).unwrap_or(u32::MAX)
    };
    all.map(|set| (set, worn(set)))
        .filter(|&(_, n)| n > 0)
        .collect()
}

/// What worn things and whole sets give, each modifier with how many times it
/// counts.
pub fn worn_mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let whole = sets(content, world).into_iter();
    let whole = whole.filter(|(set, n)| *n >= set.pieces);
    let whole = whole.flat_map(|(set, _)| set.mods.iter().map(|m| (m, 1)));
    let worn = in_use(content, world).filter_map(|id| world.bank.instances.get(&id));
    worn.flat_map(|i| own_mods(content, i)).chain(whole)
}

/// What `held` gives by itself while it is worn.
pub(crate) fn own_mods<'a>(
    content: &'a Content,
    held: &Instance,
) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
    let ql = held.ql;
    let equip = content.items.get(held.item).equip.iter();
    equip.flat_map(move |e| {
        let times = e.counts.at(ql);
        e.mods.iter().map(move |m| (m, times))
    })
}

/// The armour worn in body slot `slot`, and the thing it is.
fn piece<'a>(
    content: &'a Content,
    world: &'a World,
    slot: &str,
) -> Option<(&'a ArmourDef, &'a Instance)> {
    let worn = content.slots.get(slot);
    let worn = worn.and_then(|s| world.equipped.get(&s));
    let held = worn.and_then(|id| world.bank.instances.get(id))?;
    let equip = content.items.get(held.item).equip.as_ref()?;
    Some((equip.armour.as_ref()?, held))
}

/// How much slower the worn armour makes the character swing: each piece its
/// part of its set's.
#[must_use]
pub fn slows(content: &Content, world: &World) -> Mult {
    let of = |(slot, part): &(&str, Mult)| {
        let (armour, _) = piece(content, world, slot)?;
        Some(u64::from(part.0) * u64::from(armour.slows.0))
    };
    let sum: u64 = BODY.iter().filter_map(of).sum();
    Mult(u32::try_from(sum / u64::from(Mult::SCALE)).unwrap_or(u32::MAX))
}

/// What a whole set of armour like `armour` takes off a blow of `kind` at
/// quality `ql`, before what [`armour`] adds and its limit.
#[must_use]
pub fn takes(armour: &ArmourDef, kind: DmgKind, ql: Ql) -> Mult {
    let reduce = armour.reduce.get(&kind).map_or(0, |m| u64::from(m.0));
    let taken = reduce * by_ql(ql) / u64::from(Mult::SCALE);
    Mult(u32::try_from(taken).unwrap_or(u32::MAX))
}

/// What quality `ql` makes of armour: 0.5 at quality 0, 1.5 at 100.
fn by_ql(ql: Ql) -> u64 {
    let scale = u64::from(Mult::SCALE);
    scale / 2 + u64::from(ql.0) * scale / u64::from(Ql::MAX.0)
}

/// The share of a blow of `kind` the worn armour takes away: every piece
/// counts for its part of every blow, so nothing is drawn.
///
/// ```text
/// sum of part(slot) x reduce[kind] x (0.5 + quality / 100), one floor
///   + the lasting shares (`Target::Armour`: a whole set)         at most 60%
/// ```
///
/// `reduce` is written for a whole set at quality 50. A rare piece adds its
/// tier's share of its part.
#[must_use]
pub fn armour(content: &Content, world: &World, kind: DmgKind) -> Mult {
    armour_by(content, world, kind, mods::lasting(content, world))
}

/// [`armour`] with the bonuses `lasting`.
pub(crate) fn armour_by<'a>(
    content: &Content,
    world: &World,
    kind: DmgKind,
    lasting: impl Iterator<Item = (&'a Modifier, i64)>,
) -> Mult {
    let scale = u64::from(Mult::SCALE);
    let of = |(slot, part): &(&str, Mult)| {
        let (armour, held) = piece(content, world, slot)?;
        let reduce = armour.reduce.get(&kind)?;
        let rare = u64::from(rarity::gives::armour(content, held.rarity).0) * scale;
        Some(u64::from(part.0) * (u64::from(reduce.0) * by_ql(held.ql) + rare))
    };
    let sum: u64 = BODY.iter().filter_map(of).sum();
    let more = mods::share_by(lasting, |t| *t == Target::Armour(kind));
    let taken = i64::try_from(sum / (scale * scale)).unwrap_or(i64::MAX);
    let taken = taken.saturating_add(more).max(0);
    Mult(u32::try_from(taken).unwrap_or(u32::MAX)).min(ARMOUR_MOST)
}

/// The quality `held` is picked by when several could be used: its best while it has
/// lost less than keeping it up brings back (`upkeep_from`), so that the one in use
/// stays in use. By the quality it has, each of a hundred alike hatchets would be
/// worn a hair in its turn, and be a thing of its own ever after (ticket 0722).
#[must_use]
pub fn picked_at(content: &Content, held: &Instance) -> Ql {
    if held.lost() < content.tuning.core.upkeep_from {
        held.best.max(held.ql)
    } else {
        held.ql
    }
}

/// Counts `steps` of use of `id`: each `wear_every` of it (more for a tool of
/// a metal that wears slowly, whatever it is used for) takes
/// `wear_share` of the quality it has, never below quality 1. Says so once
/// when it is worn enough to be kept up as the character works and nothing
/// is there to do it with. Says the number it has from now on, which is another
/// than `id` for a plain copy ([`World::own`]).
pub(crate) fn wear(
    content: &Content,
    world: &mut World,
    id: InstanceId,
    steps: u32,
    sink: &mut dyn Sink,
) -> InstanceId {
    let core = &content.tuning.core;
    let id = world.own(id);
    let Some(inst) = world.bank.instances.get_mut(&id) else {
        return id;
    };
    let every = metal::wear_every(content, inst.item, core.wear_every).max(1);
    let used = inst.used.saturating_add(steps);
    inst.used = used % every;
    let before = inst.lost();
    for _ in 0..used / every {
        let by = core.wear_share.apply(u64::from(inst.ql.0));
        let by = Ql(u32::try_from(by).unwrap_or(u32::MAX));
        inst.ql = inst.ql.sub_floor(by).max(Ql::MIN_MADE.min(inst.ql));
    }
    let (item, due) = (inst.item, core.upkeep_from);
    if before < due
        && inst.lost() >= due
        && !world.settings.no_upkeep
        && let Some(tag) = improve::restores(content, item)
        && let Some(by) = improve::action_for(content, item)
        && let rule = allow::rule(content, world, Taker::Action(by), tag)
        && world.bank.pick_plainest(content, &rule, 1).is_none()
    {
        sink.push(Event::CantRestore { item, tag });
    }
    id
}
