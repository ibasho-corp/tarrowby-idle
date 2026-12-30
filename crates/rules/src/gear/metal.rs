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
//! ([`tool_rank`]), at work it does something for ([`helps`]). A material with no `tool:` (iron, rock, wood) gives nothing.
//! The rough stone and wood of the free tools (`rough`) make work slower, and any other
//! tool is taken before them.
//! A sword is no tool, and gets nothing from here.

use std::collections::{BTreeMap, BTreeSet};

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::content::kinds::material::ToolGives;
use crate::farm;
use crate::ids::{ActionId, InstanceId, ItemId, SkillId, ToolKind};
use crate::in_use;
use crate::mods::{self, Modifier, Op, Target};
use crate::rarity;
use crate::state::{Bank, ImproveStep, Instance};
use crate::units::{Chance, Mult, Ql};

/// What the metal of the tool `item` gives; `None` for a thing that is no
/// tool, and for a tool of a material that gives nothing.
#[must_use]
pub fn metal(content: &Content, item: ItemId) -> Option<&ToolGives> {
    let def = content.items.get(item);
    def.tool.as_ref()?;
    content.materials.get(def.material?).tool.as_ref()
}

/// Whether `item` is of the rough stone or wood the free tools are of, a weapon or a
/// shield too (ticket 0709).
#[must_use]
pub fn rough(content: &Content, item: ItemId) -> bool {
    let material = content.items.get(item).material;
    let gives = material.and_then(|m| content.materials.get(m).tool.as_ref());
    gives.is_some_and(|gives| gives.rough)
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

/// The work a tool is picked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Work {
    /// All work with a tool of its kind.
    All,
    /// All of it that is a skill's.
    Of(SkillId),
    /// This piece of work.
    At(ActionId),
}

impl From<Option<SkillId>> for Work {
    fn from(skill: Option<SkillId>) -> Work {
        skill.map_or(Work::All, Work::Of)
    }
}

impl From<SkillId> for Work {
    fn from(skill: SkillId) -> Work {
        Work::Of(skill)
    }
}

impl From<ActionId> for Work {
    fn from(action: ActionId) -> Work {
        Work::At(action)
    }
}

/// For each kind of tool and each skill, one piece of work for each way the
/// metals help there: what holds for these holds for all its work.
pub type Samples = BTreeMap<(ToolKind, SkillId), Vec<ActionId>>;

/// A tool of `kind` of each metal that gives something.
fn of_each(content: &Content, kind: ToolKind) -> Vec<ItemId> {
    let mut own: BTreeMap<_, ItemId> = BTreeMap::new();
    for (item, def) in content.items.iter() {
        if def.tool.as_ref().is_some_and(|t| t.kind == kind) && metal(content, item).is_some() {
            own.entry(def.material).or_insert(item);
        }
    }
    own.into_values().collect()
}

/// Which of `tools` have a metal that does something for `action`, and what a
/// second one is there.
fn way(content: &Content, tools: &[ItemId], action: ActionId) -> (Vec<bool>, Option<Second>) {
    let helped = tools.iter().map(|&item| helps(content, item, action));
    let second = second(content, content.actions.get(action));
    (helped.collect(), second)
}

/// Works out `content`'s [`Samples`].
pub(crate) fn samples(content: &Content) -> Samples {
    let mut kinds: BTreeSet<ToolKind> = BTreeSet::new();
    for (item, def) in content.items.iter() {
        let tool = def.tool.as_ref().filter(|_| metal(content, item).is_some());
        kinds.extend(tool.map(|t| t.kind));
    }
    let mut all = Samples::new();
    let mut seen = BTreeSet::new();
    for kind in kinds {
        let tools = of_each(content, kind);
        // The trades with a step done with it.
        let mut trades = BTreeSet::new();
        for (profile, skill) in content.items.iter().filter_map(|(_, item)| item.improve) {
            let mut steps = content.improve.get(profile).steps.iter();
            if steps.any(|step| step.uses == ImproveStep::Tool(kind)) {
                trades.insert(skill);
            }
        }
        for (action, def) in content.actions.iter() {
            let upgrades = def.kind == ActionKind::Improve && trades.contains(&def.skill);
            let with = upgrades || in_use::works_with(content, action, kind);
            if with && seen.insert((kind, def.skill, way(content, &tools, action))) {
                all.entry((kind, def.skill)).or_default().push(action);
            }
        }
    }
    all
}

/// One piece of work with a tool of `kind` for each way the metals help at
/// `work`.
#[must_use]
pub fn sampled(content: &Content, kind: ToolKind, work: Work) -> Vec<ActionId> {
    let all = &content.tool_work;
    match work {
        Work::All => {
            let own = all.range((kind, SkillId(0))..=(kind, SkillId(u16::MAX)));
            own.flat_map(|(_, all)| all).copied().collect()
        }
        Work::Of(skill) => all.get(&(kind, skill)).cloned().unwrap_or_default(),
        Work::At(action) => vec![action],
    }
}

/// Which of the samples of its skill's work with a tool of `kind` stands for
/// `action`, by its place there.
#[must_use]
pub fn sample_of(content: &Content, kind: ToolKind, action: ActionId) -> usize {
    let skill = content.actions.get(action).skill;
    let own = content.tool_work.get(&(kind, skill));
    let own = own.map_or(&[][..], Vec::as_slice);
    let tools = of_each(content, kind);
    let ways = way(content, &tools, action);
    let at = own
        .iter()
        .position(|&one| way(content, &tools, one) == ways);
    at.unwrap_or(0)
}

/// Whether the metal of the tool `item` does something for any of `work`.
#[must_use]
pub fn helps_at(content: &Content, item: ItemId, work: Work) -> bool {
    let Some(tool) = content.items.get(item).tool.as_ref() else {
        return false;
    };
    let mut all = match (metal(content, item), work) {
        (None, _) => return false,
        (_, Work::At(action)) => return helps(content, item, action),
        (_, work) => sampled(content, tool.kind, work).into_iter(),
    };
    all.any(|action| helps(content, item, action))
}

/// How good `held` is as a tool, when the game picks one for `work`: its quality,
/// what its rarity is worth beside it, and its metal, where that does something
/// for the work.
#[must_use]
pub fn tool_rank(content: &Content, held: &Instance, work: Work) -> Ql {
    let counts = metal_counts(content, held.item, work);
    Ql(rarity::rank(content, held).0.saturating_add(counts.0))
}

/// The part of [`tool_rank`] that is the metal's.
pub(super) fn metal_counts(content: &Content, item: ItemId, work: Work) -> Ql {
    let gives = metal(content, item).filter(|_| helps_at(content, item, work));
    gives.map_or(Ql::ZERO, |g| g.counts)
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    let one = def.only_finds() || def.pays.is_some();
    let twice = one || outs.any(|out| content.items.get(out.item).stack);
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
            !def.outputs.is_empty() || def.extra.is_some() || def.pays.is_some()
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
