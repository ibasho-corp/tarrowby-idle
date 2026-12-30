//! The content of cloth, leather and alchemy (tickets 0340 to 0343),
//! as the game builds it: what it costs, what it gives, and what it leaves
//! alone. Without the private files there is none of it, and nothing to say.

use std::collections::BTreeSet;
use std::sync::Arc;

use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::creature::DmgKind;
use rules::ids::Table;
use rules::units::{Mult, Ql};
use rules::{Content, ItemId, Sim, gear, improve, wardrobe};

const SKILLS: [&str; 4] = ["cloth_tailoring", "leatherworking", "alchemy", "healing"];
/// What only a fight brings, and what is bought or grown elsewhere.
const FROM_FIGHTS: [&str; 4] = ["spider_silk", "scaled_hide", "thick_hide", "hide"];

/// The game's content, or none on the public files.
fn content() -> Option<Arc<Content>> {
    let content = game::content_files::build(&game::game().bundle());
    let content = content.unwrap_or_else(|e| panic!("{e:?}"));
    let there = content.actions.find("twist_string").is_some();
    there.then(|| Arc::new(content))
}

fn ours(content: &Content, def: &ActionDef) -> bool {
    SKILLS.contains(&content.skills.get(def.skill).id.as_str())
}

fn cost(content: &Content, def: &ActionDef) -> u64 {
    let of = |input: &Input| match *input {
        Input::Item { item, count, .. } => content.items.get(item).value.0 * u64::from(count),
        Input::Tag { tag, count, .. } => {
            let items = content.items_with_tag[&tag].iter();
            let least = items.map(|&i| content.items.get(i).value.0).min();
            least.unwrap_or(0) * u64::from(count)
        }
    };
    def.inputs.iter().map(of).sum()
}

#[test]
fn every_recipe_makes_more_than_it_takes() {
    let Some(content) = content() else { return };
    let mut n = 0;
    for (_, def) in content.actions.iter() {
        if !ours(&content, def) || def.kind == ActionKind::Improve {
            continue;
        }
        n += 1;
        let made = def.outputs.iter().map(|o| {
            let (lo, hi) = o.count;
            content.items.get(o.item).value.0 * u64::from(lo + hi)
        });
        // Coins are what a thing sells for, which is a share of its value.
        let share = u64::from(content.tuning.core.sell_ratio.0);
        let paid = def.pays.map_or(0, |(least, most)| {
            (least.0 + most.0) * u64::from(Mult::SCALE) / share
        });
        let made: u64 = made.sum::<u64>().midpoint(paid);
        assert!(made > cost(&content, def), "{}: {made}", def.id);
        // A miss keeps three quarters, and never takes a single thing: nor any of
        // what a great beast leaves.
        if def.kind == ActionKind::Make {
            let dear = def.id.contains("dragonhide") || def.id.contains("draught");
            let lost = if dear { Mult::ZERO } else { Mult(2_500) };
            assert_eq!(def.fail_consumes, lost, "{}", def.id);
        }
    }
    assert!(n > 100, "{n}");
}

#[test]
fn a_trade_has_something_new_every_few_levels() {
    let Some(content) = content() else { return };
    for (id, most) in [
        ("cloth_tailoring", 11),
        ("leatherworking", 6),
        ("alchemy", 9),
        ("healing", 9),
    ] {
        let (skill, _) = content.skills.find(id).unwrap();
        let mut levels: Vec<u8> = content.actions_of_skill[&skill]
            .iter()
            .map(|&a| {
                let needs = &content.actions.get(a).requires;
                let own = needs.iter().filter_map(|r| match r {
                    Req::Skill(s, at) if *s == skill => Some(at.whole()),
                    _ => None,
                });
                own.max().unwrap_or(1)
            })
            .collect();
        levels.sort_unstable();
        assert_eq!(levels[0], 1, "{id}");
        let gap = levels.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert!(gap <= most, "{id}: {gap}");
    }
}

#[test]
fn it_all_starts_from_things_the_player_can_get() {
    let Some(content) = content() else { return };
    // Everything a shop sells or other work gives, then what comes of it.
    let mut had: BTreeSet<ItemId> = BTreeSet::new();
    for (_, def) in content.actions.iter() {
        if !ours(&content, def) {
            had.extend(def.gives(&content));
        }
    }
    let shops = content.shops.iter().flat_map(|(_, s)| &s.offers);
    had.extend(shops.filter_map(|o| match o.give {
        rules::content::kinds::shop::Give::Item { item, .. } => Some(item),
        _ => None,
    }));
    had.retain(|&i| !FROM_FIGHTS.contains(&content.items.get(i).id.as_str()));
    let before = had.len();
    loop {
        let more: Vec<ItemId> = content
            .actions
            .iter()
            .filter(|(_, def)| {
                def.inputs.iter().all(|input| match input {
                    Input::Item { item, .. } => had.contains(item),
                    Input::Tag { tag, .. } => {
                        content.items_with_tag[tag].iter().any(|i| had.contains(i))
                    }
                })
            })
            .flat_map(|(_, def)| def.outputs.iter().map(|o| o.item))
            .filter(|i| !had.contains(i))
            .collect();
        if more.is_empty() {
            break;
        }
        had.extend(more);
    }
    assert!(had.len() > before + 50, "{} to {}", before, had.len());
    for id in [
        "leather_jerkin",
        "wool_jacket",
        "honey_dressing",
        "strong_salve",
        "rope",
    ] {
        let (item, _) = content.items.find(id).unwrap();
        assert!(had.contains(&item), "{id} without a fight");
    }
}

/// The kitchen's things stay in the pantry though cloth and alchemy take
/// some of them too.
#[test]
fn nothing_leaves_the_pantry_for_it() {
    let Some(content) = content() else { return };
    let mut without = (*content).clone();
    let kept = content
        .actions
        .iter()
        .filter(|(_, def)| !ours(&content, def));
    let kept = kept.filter(|(_, def)| !def.id.contains("spindle") && !def.id.contains("needle"));
    without.actions = Table::new(kept.map(|(_, def)| (def.id.clone(), def.clone())));
    without.index();
    let moved: Vec<&str> = content
        .items
        .iter()
        .filter(|(id, _)| without.in_pantry(*id) && !content.in_pantry(*id))
        .map(|(_, def)| def.id.as_str())
        .collect();
    assert_eq!(moved, Vec::<&str>::new());
}

#[test]
fn every_piece_is_kept_up_and_a_whole_set_takes_what_the_design_says() {
    let Some(content) = content() else { return };
    let mut sim = Sim::new(Arc::clone(&content), 1);
    let mut set = |pieces: &[&str], ql: u32| {
        sim.world.bank.instances.clear();
        sim.world.equipped.clear();
        for id in pieces {
            let (item, def) = content.items.find(id).unwrap_or_else(|| panic!("{id}"));
            assert!(improve::action_for(&content, item).is_some(), "{id}");
            let at = rules::InstanceId(sim.world.next_instance);
            sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
            let slot = def.equip.as_ref().unwrap().slot;
            sim.world.equipped.insert(slot, at);
        }
        let kinds = [
            DmgKind::Crush,
            DmgKind::Slash,
            DmgKind::Pierce,
            DmgKind::Bite,
        ];
        let of = kinds.map(|k| gear::armour(&content, &sim.world, k).0);
        of.iter().sum::<u32>() / 4
    };
    // The best of both trades at each age, at the quality of its makers.
    let low = set(
        &[
            "leather_boots",
            "leather_cap",
            "leather_bracers",
            "leather_leggings",
            "leather_jerkin",
            "nettle_mitts",
        ],
        20,
    );
    let mid = set(
        &[
            "boiled_boots",
            "boiled_cap",
            "boiled_bracers",
            "boiled_leggings",
            "boiled_jerkin",
            "wool_mitts",
        ],
        45,
    );
    let high = set(
        &[
            "thick_boots",
            "thick_cap",
            "thick_bracers",
            "thick_leggings",
            "thick_jerkin",
            "silk_mitts",
        ],
        90,
    );
    assert!((400..900).contains(&low), "{low}");
    assert!((900..1_500).contains(&mid), "{mid}");
    assert!((2_200..3_200).contains(&high), "{high}");
    // Work clothes each help something there is to do.
    let mut n = 0;
    for (item, _) in content.items.iter() {
        if !wardrobe::is_for_work(&content, item) {
            continue;
        }
        n += 1;
        let mut bare = Sim::new(Arc::clone(&content), 1);
        bare.world.grant(&content, item, 1, Ql(50 * Ql::SCALE));
        let mut actions = content.actions.iter();
        let helps = actions.any(|(_, def)| !wardrobe::worn(&content, &bare.world, def).is_empty());
        assert!(helps, "{}", content.items.get(item).id);
    }
    assert_eq!(n, 13);
}

/// How many `item` one go of the recipe `id` takes.
fn takes(content: &Content, id: &str, item: &str) -> u32 {
    let there = (content.actions.find(id), content.items.find(item));
    let (Some((_, def)), Some((item, _))) = there else {
        panic!("no {id} or no {item}");
    };
    let count = def.inputs.iter().find_map(|input| match *input {
        Input::Item { item: i, count, .. } if i == item => Some(count),
        _ => None,
    });
    count.unwrap_or(0)
}

/// A nettle is a thread, a thread is a cloth, and a cloth is eight bandages or more: what a
/// night's fights use is a few minutes of picking (ticket 0726).
#[test]
fn a_nettle_is_a_cloth_and_a_cloth_is_many_bandages() {
    let Some(content) = content() else { return };
    let gives = |id: &str| content.actions.find(id).unwrap().1.outputs[0].count;
    assert_eq!(takes(&content, "spin_nettle", "nettles"), 1);
    assert_eq!(gives("spin_nettle"), (1, 1));
    assert_eq!(takes(&content, "weave_nettle", "thread_nettle"), 1);
    assert_eq!(takes(&content, "cut_bandages", "cloth_nettle"), 1);
    assert_eq!(gives("cut_bandages"), (8, 10));
    assert_eq!(takes(&content, "twist_string", "nettles"), 1);
    assert_eq!(takes(&content, "boil_nettle_salve", "nettles"), 2);
    assert_eq!(takes(&content, "boil_green_dye", "nettles"), 3);
}

/// Whoever goes on from the first place to forage finds nettles at the next two.
#[test]
fn nettles_grow_at_the_first_three_places() {
    let Some(content) = content() else { return };
    let (nettles, _) = content.items.find("nettles").unwrap();
    for id in [
        "forage_hedgerow",
        "forage_damp_meadow",
        "forage_fallow_fields",
    ] {
        let (_, def) = content.actions.find(id).unwrap();
        assert!(def.gives(&content).any(|i| i == nettles), "{id}");
    }
}
