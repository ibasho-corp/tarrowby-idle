//! Which pages of the sidebar each item comes from (ticket 0735), for the filter of the
//! bank while the player selects. What gives an item is the Almanac's to say.

use std::collections::{BTreeMap, BTreeSet};

use rules::content::kinds::page::PageLayout;
use rules::ids::PageId;
use rules::{Content, ItemId, Sim, farm, hunt};

use super::almanac::index::{Entry, Index, laid_out};
use crate::view::IconRef;
use crate::view::sidebar::{self, RowRef};

/// Where some of the bank comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// A page of the sidebar.
    Page(PageId),
    /// None of them: it is bought, or was there from the start.
    Other,
}

impl Source {
    /// Its icon: a page's own, as the sidebar has it, and the shop's for the rest.
    pub fn icon(self, content: &Content) -> IconRef {
        match self {
            Source::Page(page) => IconRef::new(content.pages.get(page).icon.clone()),
            Source::Other => IconRef::new("page.shop"),
        }
    }
}

/// The pages each item comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sources {
    of: BTreeMap<ItemId, BTreeSet<PageId>>,
    /// The pages in the sidebar's order.
    order: Vec<PageId>,
}

impl Sources {
    /// Those of `sim`'s content, by its Almanac's `index`.
    pub fn of(sim: &Sim, index: &Index) -> Sources {
        let rows = sidebar::rows(sim, &BTreeSet::new());
        let pages = rows.into_iter().filter_map(|row| match row {
            RowRef::Page(page) => Some(page),
            _ => None,
        });
        let order: Vec<PageId> = pages.collect();
        let mut of: BTreeMap<ItemId, BTreeSet<PageId>> = BTreeMap::new();
        for (&item, gifts) in &index.from {
            let pages = gifts.iter().filter_map(|gift| page(&sim.content, gift.at));
            let own: BTreeSet<PageId> = pages.filter(|page| order.contains(page)).collect();
            of.insert(item, own);
        }
        Sources { of, order }
    }

    /// Whether `item` comes from `source`.
    pub fn gives(&self, source: Source, item: ItemId) -> bool {
        let own = self.of.get(&item);
        match source {
            Source::Page(page) => own.is_some_and(|own| own.contains(&page)),
            Source::Other => own.is_none_or(BTreeSet::is_empty),
        }
    }

    /// Where `items` come from, as the sidebar has it, and with them those `chosen`.
    pub fn some(&self, items: &BTreeSet<ItemId>, chosen: &BTreeSet<Source>) -> Vec<Source> {
        let all = self.order.iter().map(|&page| Source::Page(page));
        all.chain([Source::Other])
            .filter(|&source| {
                let mut items = items.iter();
                chosen.contains(&source) || items.any(|&item| self.gives(source, item))
            })
            .collect()
    }
}

/// The page where `by` gives what it does; none for a shop.
fn page(content: &Content, by: Entry) -> Option<PageId> {
    let of = |skill| content.skills.get(skill).page;
    match by {
        Entry::Recipe(action) => of(content.actions.get(action).skill),
        Entry::Crop(crop) => of(farm::skill_of(content, content.crops.get(crop).garden)?),
        Entry::Animal(_) => laid_out(content, PageLayout::Pens),
        Entry::Creature(_) => laid_out(content, PageLayout::Combat),
        Entry::Casket(casket) if hunt::camps::is_chest(content, casket) => {
            laid_out(content, PageLayout::Camps)
        }
        Entry::Casket(_) => laid_out(content, PageLayout::Treasure),
        _ => None,
    }
}
