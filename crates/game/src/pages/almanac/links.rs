//! The ways into the Almanac from the rest of the game (ticket 0734): which
//! page the small book on a thing's picture opens. A dish to discover has no
//! book, so nothing gives it away.
//!
//! These are asked of what a frame shows, so they go by the content and not by
//! an [`Index`], which takes a while to make.

use rules::content::kinds::action::ActionDef;
use rules::ids::{ActionId, ItemId};
use rules::{Sim, kitchen};

use super::{Entry, Index, makes};
use crate::view::IconRef;

/// Whether `item` is a dish the player hasn't discovered: only hidden recipes
/// make it, and none of them is known. As [`Almanac::secret`] has it.
///
/// [`Almanac::secret`]: super::Almanac::secret
fn is_secret(sim: &Sim, item: ItemId) -> bool {
    let content = &*sim.content;
    let first = |def: &ActionDef| def.outputs.first().is_some_and(|o| o.item == item);
    let hidden = content.kitchen.hidden.iter().copied();
    let mut own = hidden.filter(|a| first(content.actions.get(*a)));
    let Some(one) = own.next() else {
        return false;
    };
    let knows = |a| kitchen::knows(content, &sim.world, a);
    if knows(one) || own.any(knows) {
        return false;
    }
    let mut all = content.actions.iter();
    !all.any(|(_, def)| !def.hidden && first(def))
}

/// The page of `item`.
pub fn item(sim: &Sim, item: ItemId) -> Option<Entry> {
    (!is_secret(sim, item)).then_some(Entry::Item(item))
}

/// The page of what `action` is there for: the building it builds, the thing
/// it makes, else the work itself.
pub fn work(sim: &Sim, action: ActionId) -> Option<Entry> {
    let def = sim.content.actions.get(action);
    if let Some((project, _)) = def.upgrades {
        return Some(Entry::Project(project));
    }
    if !Index::is_work(def) || !kitchen::knows(&sim.content, &sim.world, action) {
        return None;
    }
    if let Some(project) = def.project {
        return Some(Entry::Project(project));
    }
    match def.outputs.first() {
        Some(made) if makes(def) => item(sim, made.item),
        _ => Some(Entry::Recipe(action)),
    }
}

/// The picture of `item` with its book.
pub fn item_icon(sim: &Sim, of: ItemId) -> IconRef {
    let icon = IconRef::new(sim.content.items.get(of).icon.clone());
    icon.with_book(item(sim, of))
}

/// The picture of `action` with its book.
pub fn work_icon(sim: &Sim, action: ActionId) -> IconRef {
    let icon = super::action_icon(&sim.content, sim.content.actions.get(action));
    icon.with_book(work(sim, action))
}
