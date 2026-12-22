//! Equipping and unequipping, slots and the stats gear gives.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1). Ticket 0205 adds the tool part (§9.5): which
//! owned tool an action uses and how well a damaged tool works. Ticket 0219
//! adds `GearCmd::Wear` and the hands: what is worn in a slot is used
//! there, and with nothing worn the best owned thing for it is. Armour comes
//! with ticket T24.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::item::ItemDef;
use crate::event::Sink;
use crate::ids::{InstanceId, ItemId, SkillId, ToolKind};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, Instance, World};
use crate::units::Ql;

/// The slot a weapon is held in.
pub const MAIN_HAND: &str = "main_hand";
/// The slot a shield is held in.
pub const OFF_HAND: &str = "off_hand";
/// The text key of a `Wear` refused because the item goes in no slot.
pub const REFUSED_NOT_WORN: &str = "refused.not_worn";

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GearCmd {
    /// Wears or holds this owned thing in its slot, in place of what is
    /// there (which stays in the bank).
    Wear(InstanceId),
}

/// Applies `cmd`: an instance this world lacks is `Unknown`, and one that
/// goes in no slot a `Rule` refusal.
pub(crate) fn apply(sim: &mut Sim, cmd: &GearCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    let GearCmd::Wear(id) = *cmd;
    let held = sim.world.bank.instances.get(&id).ok_or(Refusal::Unknown)?;
    let equip = sim.content.items.get(held.item).equip.as_ref();
    let slot = equip.ok_or(Refusal::Rule(REFUSED_NOT_WORN))?.slot;
    sim.world.equipped.insert(slot, id);
    Ok(())
}

/// Puts `id`, just bought, in its slot if it is only for fighting (no tool)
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
/// else of the owned, unbroken things that do the highest effective
/// quality, then the lowest `InstanceId` (as tools are picked, §9.5).
/// Says the instance and its effective quality.
fn in_slot(
    content: &Content,
    world: &World,
    slot: &str,
    fits: impl Fn(&ItemDef) -> bool,
) -> Option<(InstanceId, Ql)> {
    let usable = |id: &InstanceId| {
        let inst = world.bank.instances.get(id)?;
        let fits = fits(content.items.get(inst.item)) && inst.damage < Ql::MAX;
        fits.then(|| (*id, effective_ql(content, inst)))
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

/// The weapon the character swings, and its effective quality ([`in_slot`]).
#[must_use]
pub fn weapon(content: &Content, world: &World) -> Option<(InstanceId, Ql)> {
    in_slot(content, world, MAIN_HAND, |item| {
        item.equip.as_ref().is_some_and(|e| e.weapon.is_some())
    })
}

/// The shield the character blocks with, and its effective quality
/// ([`in_slot`]).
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

/// How well `instance` works: its quality times `damage_penalty` of its
/// damage, floored once.
#[must_use]
pub fn effective_ql(content: &Content, instance: &Instance) -> Ql {
    let penalty = content
        .tuning
        .core
        .damage_penalty
        .at(i64::from(instance.damage.0));
    let ql = penalty.apply(u64::from(instance.ql.0));
    Ql(u32::try_from(ql).unwrap_or(u32::MAX)).min(Ql::MAX)
}

/// The tool of `kind` an action uses: of the owned, unbroken instances
/// whose item is a tool of that kind, the highest effective quality, then
/// the lowest `InstanceId`. Says the instance and its effective quality.
#[must_use]
pub fn best_tool(content: &Content, bank: &Bank, kind: ToolKind) -> Option<(InstanceId, Ql)> {
    let mut best: Option<(InstanceId, Ql)> = None;
    for (id, instance) in &bank.instances {
        let is_kind = content
            .items
            .get(instance.item)
            .tool
            .as_ref()
            .is_some_and(|t| t.kind == kind);
        if !is_kind || instance.damage >= Ql::MAX {
            continue;
        }
        let ql = effective_ql(content, instance);
        // Instances come in ascending id order: only a strictly better one
        // replaces the one found first.
        if best.is_none_or(|(_, b)| ql > b) {
            best = Some((*id, ql));
        }
    }
    best
}
