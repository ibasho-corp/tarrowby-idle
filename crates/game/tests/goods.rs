//! What each made good is for, over the game's whole content (ticket 0694):
//! some work, building, road or boat takes it, it is used by itself, or it is on
//! the list of what is only sold.

use std::collections::BTreeSet;

use game::content_files;
use rules::content::kinds::action::ActionDef;
use rules::content::taken::{Taken, used_by_itself};
use rules::{Content, ItemId};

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
    "star_sapphire",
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
    "cut_star_sapphire",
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

/// What patients pay in, which is there to be sold (ticket 0770).
const PAY: &[&str] = &[
    "carved_button",
    "pewter_mug",
    "silver_thimble",
    "wooden_comb",
];

/// Whether the use of `def` isn't in what it makes: it builds, betters, heals or finds.
fn for_itself(def: &ActionDef) -> bool {
    def.outputs.is_empty()
}

/// Everything with a use: by itself, or in work that is for itself or makes such a thing.
fn useful(content: &Content) -> BTreeSet<ItemId> {
    let ids = || content.items.iter().map(|(id, _)| id);
    let mut useful: BTreeSet<ItemId> = ids().filter(|&id| used_by_itself(content, id)).collect();
    let work = content.actions.iter();
    let work: Vec<_> = work
        .map(|(id, def)| (def, Taken::by_work(content, id)))
        .collect();
    loop {
        let good = work.iter().filter(|(def, _)| {
            for_itself(def) || def.outputs.iter().any(|o| useful.contains(&o.item))
        });
        let good: Vec<&Taken> = good.map(|(_, taken)| taken).collect();
        let more = ids().filter(|id| !useful.contains(id));
        let more = more.filter(|&id| good.iter().any(|taken| taken.has(content, id)));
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
    let lists = [FOUND, PARTS, MADE, PAY].concat();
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
        for (work, def) in content.actions.iter() {
            let taken = Taken::by_work(&content, work);
            assert!(!taken.has(&content, item), "{} takes {id}", def.id);
        }
    }
}

/// What the bank's filter calls only for selling is told of to be sold in one go: nothing
/// that goes into anything is of it, nor what is kept however poor it is (ticket 0735).
#[test]
fn only_what_nothing_takes_is_only_for_selling() {
    let content = match content_files::build(&game::game().bundle()) {
        Ok(content) => content,
        Err(errors) => panic!("{errors:?}"),
    };
    let only = &content.only_sold;
    let id = |item: ItemId| content.items.get(item).id.as_str();
    for &item in only {
        assert!(!content.in_pantry(item), "{} is an ingredient", id(item));
    }
    let useful = useful(&content);
    assert!(only.is_disjoint(&useful));
    let kept = content.items.iter().filter(|(item, def)| {
        let sown = content.crops.iter();
        let mut sown = sown.flat_map(|(_, crop)| [crop.plant, crop.item]);
        def.tool.is_some() || def.equip.is_some() || def.food.is_some() || sown.any(|i| i == *item)
    });
    for (item, _) in kept {
        assert!(!only.contains(&item), "{} is of use", id(item));
    }
    // The goods are in the private files.
    if content.items.find("crucible").is_none() {
        return;
    }
    let is = |name: &str| {
        let item = content.items.find(name);
        let item = item.unwrap_or_else(|| panic!("no {name}")).0;
        only.contains(&item)
    };
    assert!(is("old_buckle") && PAY.iter().all(|name| is(name)));
    for name in ["dirt", "clay", "nails", "log_birch", "red_dye", "amber"] {
        assert!(!is(name), "{name} is of use");
    }
}
