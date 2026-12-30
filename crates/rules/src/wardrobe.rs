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

use std::collections::BTreeSet;

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::item::EquipDef;
use crate::gear;
use crate::ids::{InstanceId, ItemId, SkillId};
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
/// then the first by `Singles::of_items`. A locked one too: a lock only keeps it
/// from being sold.
#[must_use]
pub fn worn(content: &Content, world: &World, def: &ActionDef) -> Vec<InstanceId> {
    let mut best: [Option<(i64, u32, InstanceId)>; SLOTS.len()] = [None; SLOTS.len()];
    for (id, held) in world.bank.instances.of_items(&content.uses.clothes) {
        let Some(equip) = &content.items.get(held.item).equip else {
            continue;
        };
        let Some(at) = slot(content, equip) else {
            continue;
        };
        let help = equip.mods.iter().filter(|m| helps(content, def, m));
        let ql = gear::picked_at(content, held);
        let help = help.map(size).sum::<i64>() * equip.counts.at(ql);
        let had = best[at].map(|(help, ql, _)| (help, ql));
        if help > 0 && had < Some((help, ql.0)) {
            best[at] = Some((help, ql.0, id));
        }
    }
    best.into_iter().flatten().map(|(_, _, id)| id).collect()
}

/// The place in [`SLOTS`] of the slot `item` is worn in for work, and the skills
/// some work of which it helps; none for what isn't worn for work.
#[must_use]
pub fn works(content: &Content, item: ItemId) -> Option<(u8, Vec<SkillId>)> {
    let equip = content.items.get(item).equip.as_ref()?;
    let at = u8::try_from(slot(content, equip)?).ok()?;
    let helped = |def: &ActionDef| equip.mods.iter().any(|m| helps(content, def, m));
    let all = content.actions_of_skill.iter();
    let skills = all.filter(|(_, own)| own.iter().any(|&a| helped(content.actions.get(a))));
    Some((at, skills.map(|(&skill, _)| skill).collect()))
}

/// What the character wears for some work of `skill`, each with the place of its
/// slot in [`SLOTS`]: more than one of a slot where two kinds of its work are
/// helped by two things.
#[must_use]
pub fn worn_for(content: &Content, world: &World, skill: SkillId) -> BTreeSet<(u8, InstanceId)> {
    let mut all = BTreeSet::new();
    let mut kinds = Vec::new();
    for &action in content.actions_of_skill.get(&skill).into_iter().flatten() {
        // What helps goes by the skill and the kind of work alone.
        let def = content.actions.get(action);
        if kinds.contains(&def.kind) {
            continue;
        }
        kinds.push(def.kind);
        for id in worn(content, world, def) {
            let item = world.bank.instances[&id].item;
            let equip = content.items.get(item).equip.as_ref();
            let at = equip.and_then(|e| slot(content, e));
            all.extend(at.and_then(|at| Some((u8::try_from(at).ok()?, id))));
        }
    }
    all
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
