//! Which tool is used (ticket 0664, `docs/design/quality.md` §5). The game takes
//! the best one by itself; the player may pick another, by its item ("Steel
//! hatchet"), for all work or for one skill's.
//!
//! ```text
//! the skill's own pick, else the pick for all work     while one of that item is owned
//! else, and among those of the item picked: the highest tool_rank for that work, then
//! the one in use, then as `Singles::of_items` orders those as good as each other
//! ```
//!
//! A pick stays when the last of its item goes, and holds again once there is
//! one. A locked tool is used as any other: a lock keeps it from being sold. No
//! wear changes what is picked. Whoever needs a tool asks [`best_tool`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::metal::{Work, metal_counts};
use crate::content::Content;
use crate::ids::{InstanceId, ItemId, SkillId, ToolKind};
use crate::in_use::{self, Role};
use crate::rarity;
use crate::refusal::Refusal;
use crate::save::dto::Loader;
use crate::sim::Sim;
use crate::state::{Bank, Instance, World};
use crate::units::Ql;

/// Which tool of a kind is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolPick {
    /// The best one there is, by the game's rule.
    Best,
    /// The best of this item.
    Item(ItemId),
}

/// The tools the player picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolPicks {
    /// For all work.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    all: BTreeMap<ToolKind, ItemId>,
    /// For one skill's work, over the pick for all.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    own: BTreeMap<SkillId, BTreeMap<ToolKind, ToolPick>>,
}

impl ToolPicks {
    /// Whether nothing is picked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.own.is_empty()
    }

    /// The item picked for all work with a tool of `kind`.
    #[must_use]
    pub fn for_all(&self, kind: ToolKind) -> Option<ItemId> {
        self.all.get(&kind).copied()
    }

    /// What `skill` has of its own for a tool of `kind`.
    #[must_use]
    pub fn own(&self, kind: ToolKind, skill: SkillId) -> Option<ToolPick> {
        self.own.get(&skill)?.get(&kind).copied()
    }

    /// The skills with a pick of their own for a tool of `kind`.
    pub fn skills(&self, kind: ToolKind) -> impl Iterator<Item = SkillId> + '_ {
        let all = self.own.iter();
        let with = all.filter(move |(_, kinds)| kinds.contains_key(&kind));
        with.map(|(skill, _)| *skill)
    }

    /// The item picked for the work of `skill`, or with none for all work;
    /// `None` where the best one is used.
    #[must_use]
    pub fn item(&self, kind: ToolKind, skill: Option<SkillId>) -> Option<ItemId> {
        match skill.and_then(|skill| self.own(kind, skill)) {
            Some(ToolPick::Item(item)) => Some(item),
            Some(ToolPick::Best) => None,
            None => self.for_all(kind),
        }
    }

    /// Has `pick` hold for `skill`, or with none for all work, over every
    /// skill's own.
    fn put(&mut self, kind: ToolKind, skill: Option<SkillId>, pick: Option<ToolPick>) {
        if let Some(skill) = skill {
            let own = self.own.entry(skill).or_default();
            match pick {
                Some(pick) => own.insert(kind, pick),
                None => own.remove(&kind),
            };
        } else {
            match pick {
                Some(ToolPick::Item(item)) => self.all.insert(kind, item),
                Some(ToolPick::Best) | None => self.all.remove(&kind),
            };
            for own in self.own.values_mut() {
                own.remove(&kind);
            }
        }
        self.own.retain(|_, own| !own.is_empty());
    }
}

/// Whether `item` is a tool of `kind`.
fn is_a(content: &Content, item: ItemId, kind: ToolKind) -> bool {
    let tool = content.items.get(item).tool.as_ref();
    tool.is_some_and(|t| t.kind == kind)
}

/// Whether `skill` has work that takes a tool of `kind`.
fn works_with(content: &Content, skill: SkillId, kind: ToolKind) -> bool {
    in_use::works(content, &Role::Tool(kind)).contains(&skill)
}

/// The tool of `kind` that `work` uses, of those in `bank`: its instance and its
/// quality. For a piece of work that is what does it. For a skill, or for all work,
/// a metal counts if it helps any of it, so a piece of work it doesn't help may use
/// another ([`crate::in_use`] has those). The picks are `world`'s; `bank` is
/// another only where something is worked out ahead.
#[must_use]
pub fn best_tool(
    content: &Content,
    world: &World,
    bank: &Bank,
    (kind, work): (ToolKind, impl Into<Work>),
) -> Option<(InstanceId, Ql)> {
    Rack::of(content, bank, kind).used(world, work.into())
}

/// The best tool of `kind` in `bank` for `work`, or of the item `picked` while
/// there is one.
#[must_use]
pub fn tool_of(
    content: &Content,
    bank: &Bank,
    (kind, picked): (ToolKind, Option<ItemId>),
    work: Work,
) -> Option<(InstanceId, Ql)> {
    Rack::of(content, bank, kind).best(picked, work)
}

/// The tools of one kind in a bank, gathered once for all the work that is asked about:
/// of each item only the best, since its metal gives the same to all of them.
pub(crate) struct Rack<'a> {
    content: &'a Content,
    kind: ToolKind,
    /// The first used of those as good as each other first, each with how good it is
    /// without its metal.
    best: Vec<(InstanceId, &'a Instance, Ql)>,
}

impl<'a> Rack<'a> {
    /// Those of `kind` in `bank`.
    pub(crate) fn of(content: &'a Content, bank: &'a Bank, kind: ToolKind) -> Rack<'a> {
        let items = content.uses.tools.get(&kind).map_or(&[][..], |all| all);
        let mut best: Vec<(InstanceId, &Instance, Ql)> = Vec::new();
        // The first used comes first: only a strictly better one goes before it. What is
        // put in later is behind, so they stay in that order.
        for (id, held) in bank.instances.of_items(items) {
            let rank = rarity::rank(content, held);
            match best.iter().position(|(_, own, _)| own.item == held.item) {
                Some(at) if rank > best[at].2 => {
                    best.remove(at);
                    best.push((id, held, rank));
                }
                Some(_) => {}
                None => best.push((id, held, rank)),
            }
        }
        Rack {
            content,
            kind,
            best,
        }
    }

    /// The one that `work` uses in `world`, by what the player picked there.
    pub(crate) fn used(&self, world: &World, work: Work) -> Option<(InstanceId, Ql)> {
        let skill = match work {
            Work::All => None,
            Work::Of(skill) => Some(skill),
            Work::At(action) => Some(self.content.actions.get(action).skill),
        };
        self.best(world.settings.tools.item(self.kind, skill), work)
    }

    /// The best one for `work`, or that of the item `picked` while there is one.
    fn best(&self, picked: Option<ItemId>, work: Work) -> Option<(InstanceId, Ql)> {
        let picked = picked.and_then(|item| self.best.iter().find(|(_, i, _)| i.item == item));
        let ranked = |own: &&(InstanceId, &Instance, Ql)| {
            let metal = metal_counts(self.content, own.1.item, work);
            own.2.0.saturating_add(metal.0)
        };
        let best = || {
            let all = self.best.iter().map(|own| (own, ranked(&own)));
            let best = all.reduce(|best, next| if next.1 > best.1 { next } else { best });
            best.map(|(own, _)| own)
        };
        picked.or_else(best).map(|&(id, held, _)| (id, held.ql))
    }
}

/// Has `pick` hold for tools of `kind` at the work of `skill`, or with none at
/// all work; `None` clears it. An item that is no such tool, or a skill that
/// takes none, is `Unknown`. The item need not be owned.
pub(crate) fn apply(
    sim: &mut Sim,
    (kind, skill): (ToolKind, Option<SkillId>),
    pick: Option<ToolPick>,
) -> Result<(), Refusal> {
    let content = &sim.content;
    let known = content.tool_kinds.ids().any(|own| own == kind);
    let fits = match pick {
        Some(ToolPick::Item(item)) => item.0 < content.items.len() && is_a(content, item, kind),
        Some(ToolPick::Best) | None => true,
    };
    if !known || !fits || skill.is_some_and(|skill| !works_with(content, skill, kind)) {
        return Err(Refusal::Unknown);
    }
    sim.world.settings.tools.put(kind, skill, pick);
    Ok(())
}

/// One pick, saved by ids.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPickDto {
    /// The kind of tool.
    pub kind: String,
    /// For whose work; empty for all.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skill: String,
    /// The item; empty for the best one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
}

/// `picks`, saved.
pub(crate) fn save(picks: &ToolPicks, content: &Content) -> Vec<ToolPickDto> {
    let row = |kind: ToolKind, skill: Option<SkillId>, item: Option<ItemId>| ToolPickDto {
        kind: content.tool_kinds.name(kind).to_owned(),
        skill: skill.map_or_else(String::new, |s| content.skills.names.name(s).to_owned()),
        item: item.map_or_else(String::new, |i| content.items.names.name(i).to_owned()),
    };
    let all = picks.all.iter();
    let all = all.map(|(kind, item)| row(*kind, None, Some(*item)));
    let own = picks.own.iter().flat_map(|(skill, kinds)| {
        kinds.iter().map(|(kind, pick)| match *pick {
            ToolPick::Best => row(*kind, Some(*skill), None),
            ToolPick::Item(item) => row(*kind, Some(*skill), Some(item)),
        })
    });
    all.chain(own).collect()
}

/// What `row` says, if this content has all it names and it goes together.
fn read(row: &ToolPickDto, load: &mut Loader<'_>) -> Option<(ToolKind, Option<SkillId>, ToolPick)> {
    let content = load.content;
    let kind = content.tool_kinds.get(&row.kind)?;
    let skill = if row.skill.is_empty() {
        None
    } else {
        let skill = load.skill(&row.skill)?;
        Some(Some(skill).filter(|&s| works_with(content, s, kind))?)
    };
    let pick = if row.item.is_empty() {
        ToolPick::Best
    } else {
        let item = load.item(&row.item)?;
        ToolPick::Item(Some(item).filter(|&i| is_a(content, i, kind))?)
    };
    Some((kind, skill, pick))
}

/// The picks back. One whose kind, skill or item this content lacks, or that
/// no longer go together, is dropped.
pub(crate) fn load(rows: &[ToolPickDto], load: &mut Loader<'_>) -> ToolPicks {
    let mut picks = ToolPicks::default();
    // Those for all come first: they clear every skill's own.
    let (all, mut own): (Vec<_>, Vec<_>) = rows.iter().partition(|row| row.skill.is_empty());
    // Of two skills that are one now, the pick of the one that kept its name holds.
    own.sort_by_key(|row| load.content.skills.names.get(&row.skill).is_some());
    for row in all.into_iter().chain(own) {
        if let Some((kind, skill, pick)) = read(row, load) {
            picks.put(kind, skill, Some(pick));
        }
    }
    picks
}
