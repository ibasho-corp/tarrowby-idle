//! What the metal of a tool gives (ticket 0663, `docs/design/smithing.md`
//! §2). It is written once, on the material (`tool:` in the content), so every
//! tool made of it has it, whatever its kind, quality or rarity.
//!
//! ```text
//! Speed, Chance   one more bonus of the attempt        mods::Gathered
//! Ql              beside what the rarity adds          more_ql
//! Double          a second one of what comes, or the
//!                 materials back where one single
//!                 thing is made or built               second
//! Wear            the use it takes until it wears      wear_every
//! ```
//!
//! `counts` is how much quality it is worth when the game picks a tool
//! ([`tool_rank`]). A material with no `tool:` (iron, rock, wood) gives nothing.
//! A sword is no tool, and gets nothing from here.

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::content::kinds::material::ToolGives;
use crate::farm;
use crate::ids::{ActionId, InstanceId, ItemId};
use crate::mods::{self, Modifier, Op, Target};
use crate::rarity;
use crate::state::{Bank, Instance};
use crate::units::{Chance, Mult, Ql};

/// What the metal of the tool `item` gives; `None` for a thing that is no
/// tool, and for a tool of a material that gives nothing.
#[must_use]
pub fn metal(content: &Content, item: ItemId) -> Option<&ToolGives> {
    let def = content.items.get(item);
    def.tool.as_ref()?;
    content.materials.get(def.material?).tool.as_ref()
}

/// The bonuses of the metal of the tool `hand` in `bank`, each counted once.
pub fn tool_mods<'a>(
    content: &'a Content,
    bank: &Bank,
    hand: Option<InstanceId>,
) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
    let held = hand.and_then(|id| bank.instances.get(&id));
    let gives = held.and_then(|i| metal(content, i.item));
    gives.into_iter().flat_map(|g| &g.mods).map(|m| (m, 1))
}

/// How good `held` is as a tool, when the game picks one: its quality, and what
/// its rarity and its metal are worth beside it.
#[must_use]
pub fn tool_rank(content: &Content, held: &Instance) -> Ql {
    let counts = metal(content, held.item).map_or(Ql::ZERO, |g| g.counts);
    Ql(rarity::rank(content, held).0.saturating_add(counts.0))
}

/// The quality the tool `held` adds to what it makes or gathers, and to its own
/// when it helps an upgrade: by its rarity and by its metal.
#[must_use]
pub fn more_ql(content: &Content, held: &Instance) -> Ql {
    let (_, rare) = rarity::gives::tool(content, held.rarity);
    Ql(rare.0.saturating_add(metal_ql(content, held.item).0))
}

/// The part of [`more_ql`] that is the metal's.
#[must_use]
pub fn metal_ql(content: &Content, item: ItemId) -> Ql {
    let mods = metal(content, item).map_or(&[][..], |g| &g.mods);
    let more = mods.iter().map(|m| match (&m.target, m.op) {
        (Target::Ql(_), Op::Add(by)) => by,
        _ => 0,
    });
    Ql(u32::try_from(more.sum::<i64>()).unwrap_or(0))
}

/// The use, in steps, after which `item` loses some quality: `every`, longer for
/// a tool of a metal that wears slowly.
///
/// ```text
/// every / (1 - the share)          wears half as fast: twice as long
/// ```
#[must_use]
pub fn wear_every(content: &Content, item: ItemId, every: u32) -> u32 {
    let Some(gives) = metal(content, item) else {
        return every;
    };
    let own = gives.mods.iter().map(|m| (m, 1));
    let share = mods::share_by(own, |t| matches!(t, Target::Wear(_)));
    let one = i64::from(Mult::SCALE);
    let slower = one.saturating_add(share).max(1);
    u32::try_from(i64::from(every).saturating_mul(one) / slower)
        .unwrap_or(u32::MAX)
        .max(1)
}

/// What the chance of a second one that a tool's metal gives comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Second {
    /// As much again of what the work brings.
    Twice,
    /// The materials back: of one single thing there is no second.
    Back,
}

/// What a second one is at the work `def`; `None` where there is none. A
/// harvest, which is one job of the farm's work, sees to itself (`crate::farm`).
#[must_use]
pub fn second(content: &Content, def: &ActionDef) -> Option<Second> {
    let mut outs = def.outputs.iter();
    let twice = def.only_finds() || outs.any(|out| content.items.get(out.item).stack);
    match def.kind {
        ActionKind::Gather | ActionKind::Butcher | ActionKind::Make if twice => Some(Second::Twice),
        ActionKind::Make if !def.inputs.is_empty() => Some(Second::Back),
        ActionKind::Build => Some(Second::Back),
        _ => None,
    }
}

/// The chance of a second one that the metal of the tool `hand` in `bank`
/// gives `def`.
#[must_use]
pub(crate) fn double(
    content: &Content,
    bank: &Bank,
    hand: Option<InstanceId>,
    def: &ActionDef,
) -> Chance {
    mods::again_by(
        tool_mods(content, bank, hand),
        |t| matches!(t, Target::Double(sel) if sel.reaches(content, def)),
    )
}

/// Whether the metal of the tool `item` does something for `action`, for the
/// screens. Wearing slowly alone doesn't count.
#[must_use]
pub fn helps(content: &Content, item: ItemId, action: ActionId) -> bool {
    let (Some(gives), Some(tool)) = (metal(content, item), &content.items.get(item).tool) else {
        return false;
    };
    let def = content.actions.get(action);
    let harvests = farm::harvests_with(content, action, tool.kind);
    let has_quality = match def.kind {
        ActionKind::Gather | ActionKind::Make | ActionKind::Butcher => {
            !def.outputs.is_empty() || def.extra.is_some()
        }
        ActionKind::Improve => true,
        // A road has none.
        ActionKind::Build => def.project.is_some(),
        _ => harvests,
    };
    gives.mods.iter().any(|m| match &m.target {
        Target::Speed(sel) => sel.reaches(content, def),
        Target::Chance(sel) => !def.never_fails && sel.reaches(content, def),
        Target::Ql(_) => has_quality,
        Target::Double(sel) => {
            sel.reaches(content, def) && (harvests || second(content, def).is_some())
        }
        _ => false,
    })
}
