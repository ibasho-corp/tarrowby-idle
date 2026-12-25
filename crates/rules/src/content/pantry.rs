//! Which items the pantry keeps and which the bank
//! (`docs/design/economy.md` §3): worked out from the content, never saved,
//! so an item can move between the two when the content changes.
//!
//! The pantry keeps food; what the kitchen makes (the skills of a page
//! marked `pantry`); a kind of thing only its recipes ask for (any herb, any
//! fish); and any other thing only they use up. What other work uses too, a
//! branch, stays in the bank, as does what doesn't stack. Making a tool is
//! other work, whatever the skill: a quern's stones are no food. A corpse
//! ([`CORPSE`]) is kept there too, so a night's kills never fill the bank.

use std::collections::BTreeSet;

use super::Content;
use super::kinds::action::{ActionDef, Input};
use super::kinds::item::ItemDef;
use crate::ids::{ItemId, TagId};
use crate::state::ImproveStep;

/// The tag of what a kill leaves to butcher.
pub const CORPSE: &str = "corpse";

/// What some of the game's work uses up: items by name, and kinds of them.
#[derive(Default)]
struct Used {
    items: BTreeSet<ItemId>,
    kinds: BTreeSet<TagId>,
}

impl Used {
    fn add(&mut self, inputs: &[Input]) {
        for input in inputs {
            match input {
                Input::Item { item, .. } => self.items.insert(*item),
                Input::Tag { tag, .. } => self.kinds.insert(*tag),
            };
        }
    }

    /// Whether `item`, which is `def`, is used up by name or as its kind.
    fn has(&self, item: ItemId, def: &ItemDef) -> bool {
        self.items.contains(&item) || def.tags.iter().any(|t| self.kinds.contains(t))
    }
}

/// Whether the pantry keeps each item, by its id's place.
pub(super) fn of(content: &Content) -> Vec<bool> {
    let in_kitchen = |def: &ActionDef| {
        let page = content.skills.get(def.skill).page;
        page.is_some_and(|page| content.pages.get(page).pantry)
            && def.outputs.iter().all(|o| content.items.get(o.item).stack)
    };
    let (mut kitchen, mut other) = (Used::default(), Used::default());
    let mut cooked = BTreeSet::new();
    for (_, def) in content.actions.iter() {
        if in_kitchen(def) {
            kitchen.add(&def.inputs);
            cooked.extend(def.outputs.iter().map(|out| out.item));
        } else if def.herd.is_none() {
            // What shoes a horse or feeds one moves nothing out of the kitchen.
            other.add(&def.inputs);
        }
    }
    for (_, project) in content.projects.iter() {
        for part in &project.parts {
            other.add(&part.inputs);
        }
    }
    for (_, profile) in content.improve.iter() {
        other.kinds.insert(profile.restore);
        for step in &profile.steps {
            if let ImproveStep::Material(tag) = step.uses {
                other.kinds.insert(tag);
            }
        }
    }
    let kitchen_kind = |tag: &TagId| kitchen.kinds.contains(tag) && !other.kinds.contains(tag);
    let corpse = content.tags.get(CORPSE);
    let kept = |(id, def): (ItemId, &ItemDef)| {
        def.stack
            && (corpse.is_some_and(|tag| def.tags.contains(&tag))
                || def.food.is_some()
                || cooked.contains(&id)
                || def.tags.iter().any(kitchen_kind)
                || (kitchen.has(id, def) && !other.has(id, def)))
    };
    content.items.iter().map(kept).collect()
}
