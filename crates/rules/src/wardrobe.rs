//! Work clothes (ticket 0341, `docs/design/quality.md` §6): aprons, gloves,
//! shoes and packs that put themselves on.
//!
//! They go in four slots of their own ([`SLOTS`]) and are never in
//! `World.equipped`: for each attempt, of each slot, the owned thing that
//! helps it most is worn, as the best tool is used. What it gives is in its
//! item's `equip.mods`, for each whole point of its quality
//! (`counts: Points`), and counts for that attempt alone
//! (`mods::for_work`). Each wears by the length of the attempts it helps and
//! is kept up with the tool.

use std::cmp::Reverse;

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::item::EquipDef;
use crate::ids::{InstanceId, ItemId};
use crate::mods::{Modifier, Op, Target};
use crate::state::World;

/// The slots of what is worn for work alone.
pub const SLOTS: [&str; 4] = ["work_body", "work_hands", "work_feet", "back"];

/// The place in [`SLOTS`] of the slot `equip` goes in, if it is one.
fn slot(content: &Content, equip: &EquipDef) -> Option<usize> {
    let name = content.slots.name(equip.slot);
    SLOTS.iter().position(|s| *s == name)
}

/// Whether `item` is worn for work, by itself where it helps.
#[must_use]
pub fn is_for_work(content: &Content, item: ItemId) -> bool {
    let equip = content.items.get(item).equip.as_ref();
    equip.is_some_and(|e| slot(content, e).is_some())
}

/// Whether `m` helps the work `def`.
fn helps(content: &Content, def: &ActionDef, m: &Modifier) -> bool {
    match &m.target {
        Target::Speed(sel)
        | Target::Chance(sel)
        | Target::Effective(sel)
        | Target::Double(sel)
        | Target::Refund(sel) => sel.reaches(content, def),
        _ => false,
    }
}

/// What `m` comes to, bigger for more.
fn size(m: &Modifier) -> i64 {
    match m.op {
        Op::Add(a) => a.abs(),
        Op::Pct(p) => i64::from(p).abs(),
        Op::Block => 0,
    }
}

/// What the character wears for the work `def`, in the slots' order: of each
/// slot's owned things, the one that helps it most, then the highest quality,
/// then the lowest `InstanceId`. A locked one too: a lock only keeps it from
/// being sold.
#[must_use]
pub fn worn(content: &Content, world: &World, def: &ActionDef) -> Vec<InstanceId> {
    let mut best: [Option<(i64, u32, Reverse<InstanceId>)>; SLOTS.len()] = [None; SLOTS.len()];
    for (&id, held) in &world.bank.instances {
        let Some(equip) = &content.items.get(held.item).equip else {
            continue;
        };
        let Some(at) = slot(content, equip) else {
            continue;
        };
        let help = equip.mods.iter().filter(|m| helps(content, def, m));
        let help = help.map(size).sum::<i64>() * equip.counts.at(held.ql);
        if help > 0 {
            best[at] = best[at].max(Some((help, held.ql.0, Reverse(id))));
        }
    }
    best.into_iter().flatten().map(|(_, _, id)| id.0).collect()
}

/// Whether `id` is worn for some work: nothing owned helps that work more in
/// its slot.
#[must_use]
pub fn in_use(content: &Content, world: &World, id: InstanceId) -> bool {
    let held = world.bank.instances.get(&id);
    let Some(held) = held.filter(|i| is_for_work(content, i.item)) else {
        return false;
    };
    let equip = content.items.get(held.item).equip.as_ref();
    let helped = |def: &ActionDef| {
        let mut mods = equip.into_iter().flat_map(|e| &e.mods);
        mods.any(|m| helps(content, def, m))
    };
    let mut works = content.actions.iter();
    works.any(|(_, def)| helped(def) && worn(content, world, def).contains(&id))
}

/// What the work clothes give the work `def`, each modifier with its times.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
    def: &ActionDef,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let worn = worn(content, world, def).into_iter();
    worn.flat_map(|id| {
        let held = world.bank.instances.get(&id);
        let equip = held.and_then(|i| Some((i.ql, content.items.get(i.item).equip.as_ref()?)));
        equip.into_iter().flat_map(|(ql, e)| {
            let times = e.counts.at(ql);
            e.mods.iter().map(move |m| (m, times))
        })
    })
}
