//! What takes each item (ticket 0735): whether the rules use one by itself, what each
//! piece of work uses up, and so which items are good for nothing but selling. An item
//! that is only not of use yet has a use.

use std::collections::BTreeSet;

use super::Content;
use super::kinds::action::{ActionKind, Input, Req};
use crate::allow::Taker;
use crate::ids::{ActionId, ItemId, TagId};

/// What some work uses up, by name and by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    items: BTreeSet<ItemId>,
    tags: BTreeSet<TagId>,
}

impl Taken {
    /// What `action` uses up: for itself, for a piece of what it builds, or to better a
    /// thing.
    #[must_use]
    pub fn by_work(content: &Content, action: ActionId) -> Taken {
        let def = content.actions.get(action);
        let mut taken = Taken::default();
        taken.add(&def.inputs);
        let parts = def.project.map(|p| &content.projects.get(p).parts);
        for part in parts.into_iter().flatten() {
            taken.add(&part.inputs);
        }
        if def.kind == ActionKind::Improve {
            let betters = crate::improve::every_material(content, action);
            taken.tags.extend(betters);
        }
        taken
    }

    fn add(&mut self, inputs: &[Input]) {
        for input in inputs {
            match input {
                Input::Item { item, .. } => self.items.insert(*item),
                Input::Tag { tag, .. } => self.tags.insert(*tag),
            };
        }
    }

    /// Whether `item` is of it.
    #[must_use]
    pub fn has(&self, content: &Content, item: ItemId) -> bool {
        let mut tags = content.items.get(item).tags.iter();
        self.items.contains(&item) || tags.any(|tag| self.tags.contains(tag))
    }
}

/// Whether the rules use `id` by itself: it is a tool, worn, shot, eaten, burned, works
/// or stands at home, opens some work by being had, or the farm, the ranch or a wish
/// takes it, or it stands for other materials.
#[must_use]
pub fn used_by_itself(content: &Content, id: ItemId) -> bool {
    let item = content.items.get(id);
    let does = item.tool.is_some()
        || item.equip.is_some()
        || item.food.is_some()
        || item.cure.is_some()
        || item.home.is_some()
        || item.fuel.is_some()
        || item.shoots.is_some()
        || item.trap.is_some()
        || item.draught.is_some();
    let bed = crate::buffs::is_bed(content, id);
    let wish = crate::rarity::pass::is_wishbone(content, id);
    let sure = crate::rarity::sure::is_sure(content, id);
    let sown = content.crops.iter().any(|(_, crop)| crop.plant == id);
    let ranch = &content.tuning.ranch;
    let eaten = ranch.feeds.iter().any(|(feed, _)| *feed == id);
    let pens = ranch.built_of.is_some_and(|(_, nails, _)| nails == id);
    let farm = &content.tuning.farm;
    let mut plots = Taken::default();
    for more in farm.fields.more.iter().chain(&farm.beds.more) {
        plots.add(&more.inputs);
    }
    let others = [
        Taker::Plot,
        Taker::Pen,
        Taker::Compost,
        Taker::Trough,
        Taker::Bow,
        Taker::Hearth,
    ];
    let mut tags = item.tags.iter();
    let kind = tags.any(|&tag| others.iter().any(|t| t.takes(content, tag)));
    let mut work = content.actions.iter().map(|(_, def)| def);
    let opens = work.any(|def| def.requires.contains(&Req::Item(id)) || def.ware == Some(id));
    does || bed || wish || sure || sown || eaten || pens || plots.has(content, id) || kind || opens
}

/// The items of `content` that are only for selling: neither used by themselves nor taken
/// by any work, also work for what is only sold itself.
pub(super) fn only_sold(content: &Content) -> BTreeSet<ItemId> {
    let mut taken = Taken::default();
    for (action, _) in content.actions.iter() {
        let mut own = Taken::by_work(content, action);
        taken.items.append(&mut own.items);
        taken.tags.append(&mut own.tags);
    }
    for (_, project) in content.projects.iter() {
        for part in &project.parts {
            taken.add(&part.inputs);
        }
    }
    let ids = content.items.names.ids();
    ids.filter(|&id| !taken.has(content, id) && !used_by_itself(content, id))
        .collect()
}
