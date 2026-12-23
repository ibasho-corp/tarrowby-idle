//! Equipping and unequipping, slots and the stats gear gives.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1). Ticket 0205 adds the tool part (§9.5): which
//! owned tool an action uses. Ticket 0219 adds `GearCmd::Wear` and the hands:
//! what is worn in a slot is used there, and with nothing worn the best owned
//! thing for it is. Ticket 0309 adds the body's slots and rings, what worn
//! armour takes off a blow ([`armour`]) and what worn things give
//! ([`worn_mods`]).
//!
//! Use lowers a thing's quality slowly ([`wear`], ticket 0231): after each
//! `wear_every` of use, by `wear_share` of what it has, down to
//! quality 1. Nothing ever breaks, and work never stops for it.
//!
//! ```text
//! 12h of use = 72 x 10 minutes, each x 0.999      93% of the quality is left
//! ```

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::creature::DmgKind;
use crate::content::kinds::item::ItemDef;
use crate::event::{Event, Sink};
use crate::ids::{InstanceId, ItemId, SkillId, SlotId, ToolKind};
use crate::improve;
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, World};
use crate::units::{Mult, Ql};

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
}

/// Applies `cmd`: an instance this world lacks and an empty slot are
/// `Unknown`, and a thing that goes in no slot a `Rule` refusal.
pub(crate) fn apply(sim: &mut Sim, cmd: &GearCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    let id = match *cmd {
        GearCmd::Wear(id) => id,
        GearCmd::TakeOff(slot) => {
            let worn = sim.world.equipped.remove(&slot);
            return worn.map(|_| ()).ok_or(Refusal::Unknown);
        }
    };
    let held = sim.world.bank.instances.get(&id).ok_or(Refusal::Unknown)?;
    let equip = sim.content.items.get(held.item).equip.as_ref();
    let slot = equip.ok_or(Refusal::Rule(REFUSED_NOT_WORN))?.slot;
    sim.world.equipped.insert(slot, id);
    Ok(())
}

/// Puts `id`, just bought or made, in its slot if it is only for fighting (no tool)
/// and nothing is worn there.
pub(crate) fn take_up(content: &Content, world: &mut World, id: InstanceId) {
    let Some(inst) = world.bank.instances.get(&id) else {
        return;
    };
    let def = content.items.get(inst.item);
    if let Some(equip) = def.equip.as_ref().filter(|_| def.tool.is_none()) {
        world.equipped.entry(equip.slot).or_insert(id);
    }
}

/// What the character uses in slot `slot`: what is worn there if it `fits`,
/// else of the owned things that do the highest quality, then the lowest
/// `InstanceId` (as tools are picked, §9.5). Says the instance and its
/// quality.
fn in_slot(
    content: &Content,
    world: &World,
    slot: &str,
    fits: impl Fn(&ItemDef) -> bool,
) -> Option<(InstanceId, Ql)> {
    let usable = |id: &InstanceId| {
        let inst = world.bank.instances.get(id)?;
        fits(content.items.get(inst.item)).then_some((*id, inst.ql))
    };
    let worn = content.slots.get(slot);
    let worn = worn.and_then(|slot| world.equipped.get(&slot));
    worn.and_then(usable).or_else(|| {
        let owned = world.bank.instances.keys().filter_map(usable);
        // Ids come in ascending order: only a strictly better one replaces
        // the one found first.
        owned.reduce(|best, next| if next.1 > best.1 { next } else { best })
    })
}

/// The weapon the character swings, and its quality ([`in_slot`]).
#[must_use]
pub fn weapon(content: &Content, world: &World) -> Option<(InstanceId, Ql)> {
    in_slot(content, world, MAIN_HAND, |item| {
        item.equip.as_ref().is_some_and(|e| e.weapon.is_some())
    })
}

/// The shield the character blocks with, and its quality ([`in_slot`]).
#[must_use]
pub fn shield(content: &Content, world: &World) -> Option<(InstanceId, Ql)> {
    in_slot(content, world, OFF_HAND, |item| {
        item.equip.as_ref().is_some_and(|e| e.shield.is_some())
    })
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

/// What the character fights with: the weapon, the shield and the armour it
/// wears, each once.
#[must_use]
pub fn fights_with(content: &Content, world: &World) -> Vec<InstanceId> {
    let hands = [weapon(content, world), shield(content, world)];
    let hands = hands.into_iter().flatten().map(|(id, _)| id);
    let worn = world.equipped.values().copied().filter(|id| {
        let held = world.bank.instances.get(id);
        held.is_some_and(|i| fights(content, i.item))
    });
    let mut all: Vec<InstanceId> = worn.chain(hands).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// What worn things give, each modifier with how many times it counts.
pub(crate) fn worn_mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let worn = world.equipped.values();
    let worn = worn.filter_map(|id| world.bank.instances.get(id));
    worn.flat_map(|i| {
        let equip = content.items.get(i.item).equip.iter();
        equip.flat_map(|e| {
            let times = e.counts.at(i.ql);
            e.mods.iter().map(move |m| (m, times))
        })
    })
}

/// The share of a blow of `kind` the worn armour takes away: every piece
/// counts for its part of every blow, so nothing is drawn.
///
/// ```text
/// sum of part(slot) x reduce[kind] x (0.5 + quality / 100)      at most 60%, one floor
/// ```
///
/// `reduce` is written for a whole set at quality 50.
#[must_use]
pub fn armour(content: &Content, world: &World, kind: DmgKind) -> Mult {
    let scale = u64::from(Mult::SCALE);
    let of = |(slot, part): &(&str, Mult)| {
        let worn = content.slots.get(slot);
        let worn = worn.and_then(|s| world.equipped.get(&s));
        let held = worn.and_then(|id| world.bank.instances.get(id))?;
        let equip = content.items.get(held.item).equip.as_ref()?;
        let reduce = equip.armour.as_ref()?.reduce.get(&kind)?;
        // 0.5 at quality 0, 1.5 at 100.
        let by_ql = scale / 2 + u64::from(held.ql.0) * scale / u64::from(Ql::MAX.0);
        Some(u64::from(part.0) * u64::from(reduce.0) * by_ql)
    };
    let sum: u64 = BODY.iter().filter_map(of).sum();
    let taken = u32::try_from(sum / (scale * scale)).unwrap_or(u32::MAX);
    Mult(taken).min(ARMOUR_MOST)
}

/// The tool of `kind` an action uses: of the owned instances whose item is
/// a tool of that kind, the highest quality, then the lowest `InstanceId`.
/// Says the instance and its quality.
#[must_use]
pub fn best_tool(content: &Content, bank: &Bank, kind: ToolKind) -> Option<(InstanceId, Ql)> {
    let of_kind = bank.instances.iter().filter(|(_, instance)| {
        let tool = content.items.get(instance.item).tool.as_ref();
        tool.is_some_and(|t| t.kind == kind)
    });
    // Instances come in ascending id order: only a strictly better one
    // replaces the one found first.
    of_kind
        .map(|(id, instance)| (*id, instance.ql))
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
}

/// Counts `steps` of use of `id`: each `wear_every` of it takes
/// `wear_share` of the quality it has, never below quality 1. Says so once
/// when it is worn enough to be kept up as the character works and nothing
/// is there to do it with.
pub(crate) fn wear(
    content: &Content,
    world: &mut World,
    id: InstanceId,
    steps: u32,
    sink: &mut dyn Sink,
) {
    let core = &content.tuning.core;
    let Some(inst) = world.bank.instances.get_mut(&id) else {
        return;
    };
    let every = core.wear_every.max(1);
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
        && world.bank.pick_plainest(content, tag, 1).is_none()
    {
        sink.push(Event::CantRestore { item, tag });
    }
}
