//! What each made good is for, over the game's whole content (ticket 0694):
//! some work, building, road or boat takes it, it is used by itself, or it is on
//! the list of what is only sold.

use std::collections::BTreeSet;

use game::content_files;
use rules::allow::Taker;
use rules::content::kinds::action::{ActionDef, Input};
use rules::{ActionId, Content, ItemId};

/// Finds for the trader alone. A thing that gets a use leaves these lists; a new one is only
/// put on them where that is meant.
const FOUND: &[&str] = &[
    "amber",
    "antler",
    "birch_sap",
    "bog_oak",
    "driftwood",
    "flint",
    "fly_agaric",
    "great_antlers",
    "horn",
    "lost_boot",
    "mistletoe",
    "moonstone",
    "oak_bark",
    "oak_gall",
    "ochre_earth",
    "old_buckle",
    "old_ivory",
    "old_whiskers",
    "painted_cup",
    "pale_fur",
    "reed",
    "shell_plate",
    "sinew",
    "stillwood_cone",
    "sunder_shard",
    "venom",
];

/// What only goes into things that are only sold.
const PARTS: &[&str] = &[
    "baluster",
    "black_dye",
    "blue_dye",
    "brown_dye",
    "candle",
    "green_dye",
    "lantern",
    "marble_basin",
    "plank_yew",
    "raw_clay_lamp",
    "red_dye",
    "stave",
    "torch",
    "yellow_dye",
];

/// Made to be sold.
const MADE: &[&str] = &[
    "amber_clasp",
    "balustrade",
    "barrel",
    "black_bronze_vase",
    "black_cloak",
    "blue_curtain",
    "brass_comb",
    "bridle",
    "candle_wheel",
    "cask",
    "chimney",
    "circlet",
    "clay_lamp",
    "copper_kettle",
    "crown",
    "dovecote",
    "field_gate",
    "fire_basket",
    "fountain",
    "garden_arch",
    "goblet",
    "grain_sack",
    "great_door",
    "great_lantern",
    "green_blanket",
    "horseshoe",
    "knife_sheath",
    "ladder",
    "locket",
    "marble_statue",
    "milestone",
    "mill_wheel",
    "pewter_tankard",
    "plank_lanternwood",
    "roof_truss",
    "saddle",
    "silk_banner",
    "silk_robe",
    "silver_mirror",
    "small_crate",
    "stone_bench",
    "stone_planter",
    "stone_trough",
    "storm_lantern",
    "striped_rug",
    "tower_bell",
    "wall_hanging",
    "well_head",
];

/// Whether the rules use `item` by itself: it is a tool, worn, shot, eaten, burned, works
/// or stands at home, or the farm, the ranch or a wish takes it.
fn used_by_itself(content: &Content, id: ItemId) -> bool {
    let item = content.items.get(id);
    let does = item.tool.is_some()
        || item.equip.is_some()
        || item.food.is_some()
        || item.cure.is_some()
        || item.home.is_some()
        || item.fuel.is_some()
        || item.shoots.is_some()
        || item.draught.is_some();
    let bed = rules::buffs::is_bed(content, id);
    let wish = rules::rarity::pass::is_wishbone(content, id);
    let sown = content.crops.iter().any(|(_, crop)| crop.plant == id);
    let ranch = &content.tuning.ranch;
    let eaten = ranch.feeds.iter().any(|(feed, _)| *feed == id);
    let pens = ranch.built_of.is_some_and(|(_, nails, _)| nails == id);
    let farm = &content.tuning.farm;
    let plots = farm.fields.more.iter().chain(&farm.beds.more);
    let plots = plots
        .flat_map(|more| &more.inputs)
        .any(|i| takes(i, content, id));
    let others = [
        Taker::Plot,
        Taker::Pen,
        Taker::Compost,
        Taker::Trough,
        Taker::Bow,
        Taker::Hearth,
    ];
    let kind = item
        .tags
        .iter()
        .any(|&tag| others.iter().any(|t| t.takes(content, tag)));
    does || bed || wish || sown || eaten || pens || plots || kind || content.wares.contains(&id)
}

fn takes(input: &Input, content: &Content, id: ItemId) -> bool {
    match input {
        Input::Item { item, .. } => *item == id,
        Input::Tag { tag, .. } => content.items.get(id).tags.contains(tag),
    }
}

/// Whether the work `def` uses `id` up: for itself, for a piece of what it builds, or to
/// better a thing.
fn work_takes(content: &Content, (action, def): (ActionId, &ActionDef), id: ItemId) -> bool {
    let parts = def.project.map(|p| &content.projects.get(p).parts);
    let mut pieces = parts.into_iter().flatten().flat_map(|part| &part.inputs);
    let tags = &content.items.get(id).tags;
    def.uses_up(content, id)
        || pieces.any(|input| takes(input, content, id))
        || tags
            .iter()
            .any(|&tag| Taker::Action(action).takes(content, tag))
}

/// Whether the use of `def` isn't in what it makes: it builds, betters, heals or finds.
fn for_itself(def: &ActionDef) -> bool {
    def.outputs.is_empty()
}

/// Everything with a use: by itself, or in work that is for itself or makes such a thing.
fn useful(content: &Content) -> BTreeSet<ItemId> {
    let ids = || content.items.iter().map(|(id, _)| id);
    let mut useful: BTreeSet<ItemId> = ids().filter(|&id| used_by_itself(content, id)).collect();
    loop {
        let good: Vec<_> = content
            .actions
            .iter()
            .filter(|(_, def)| {
                for_itself(def) || def.outputs.iter().any(|o| useful.contains(&o.item))
            })
            .collect();
        let more = ids().filter(|id| !useful.contains(id));
        let more = more.filter(|&id| good.iter().any(|&work| work_takes(content, work, id)));
        let more: Vec<_> = more.collect();
        if more.is_empty() {
            return useful;
        }
        useful.extend(more);
    }
}

#[test]
fn every_good_has_a_use() {
    let content = match content_files::build(&game::game().bundle()) {
        Ok(content) => content,
        Err(errors) => panic!("{errors:?}"),
    };
    // The goods are in the private files.
    if content.items.find("crucible").is_none() {
        return;
    }
    let useful = useful(&content);
    let made: BTreeSet<ItemId> = content
        .actions
        .iter()
        .flat_map(|(_, def)| def.gives(&content))
        .collect();
    let none = made.difference(&useful);
    let none: BTreeSet<&str> = none.map(|&id| content.items.get(id).id.as_str()).collect();
    let lists = [FOUND, PARTS, MADE].concat();
    let listed: BTreeSet<&str> = lists.iter().copied().collect();
    assert_eq!(listed.len(), lists.len(), "one is listed twice");
    let new: Vec<_> = none.difference(&listed).collect();
    assert!(new.is_empty(), "made, and of no use but to sell: {new:?}");
    let old: Vec<_> = listed.difference(&none).collect();
    assert!(old.is_empty(), "on the list, but used or not made: {old:?}");
}

/// What stands at home in a stack counts by its best unit, and what work uses up by the
/// average (ticket 0702): nothing is both.
#[test]
fn no_stack_at_home_is_used_by_work() {
    let content = match content_files::build(&game::game().bundle()) {
        Ok(content) => content,
        Err(errors) => panic!("{errors:?}"),
    };
    for item in rules::home::stacks(&content) {
        let id = &content.items.get(item).id;
        assert!(!content.wares.contains(&item), "{id} is a ware");
        for work in content.actions.iter() {
            assert!(
                !work_takes(&content, work, item),
                "{} takes {id}",
                work.1.id
            );
        }
    }
}
