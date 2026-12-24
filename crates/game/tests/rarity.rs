//! What rarity comes to with the game's own content (tickets 0232 to 0234):
//! every kind of work can give a rare thing, and selling what comes is a small
//! part of what any work earns.

use rules::content::kinds::action::{ActionDef, ActionKind};
use rules::rarity::{self, gives};
use rules::state::Rarity;
use rules::{Chance, Content, ItemId, Mult};

fn content() -> Content {
    game::content_files::build(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// What a success of `def` brings on average, in thousandths of a unit.
fn brings(content: &Content, def: &ActionDef) -> Vec<(ItemId, u64)> {
    let mean = |(lo, hi): (u32, u32)| u64::from(lo + hi) * 500;
    let mut out: Vec<(ItemId, u64)> = def
        .outputs
        .iter()
        .map(|o| {
            let chance = u64::from(o.chance.0) / 1_000;
            (o.item, mean(o.count) * chance / 1_000_000)
        })
        .collect();
    if let Some(table) = def.extra.map(|t| content.loot.get(t)) {
        let weights = table.entries.iter().map(|r| u64::from(r.weight));
        let all = (weights.sum::<u64>() + u64::from(table.nothing)).max(1);
        out.extend(table.always.iter().map(|r| (r.item, mean(r.count))));
        let rows = table.entries.iter();
        out.extend(rows.map(|r| {
            let share = u64::from(r.weight) * u64::from(table.rolls);
            (r.item, mean(r.count) * share / all)
        }));
    }
    out
}

/// How many times its plain price a lucky unit of `item` sells for on average,
/// in thousandths.
fn lucky_price(content: &Content, item: ItemId) -> u64 {
    // A job that never fails: the plainest tiers, the least Rare of all.
    let draws = (0..4_000u32).map(|n| n * (u32::MAX / 4_000));
    let tiers = draws.map(|x| rarity::tier(content, Chance::ONE, x));
    let all: u64 = tiers
        .map(|tier| u64::from(gives::price(content, item, tier).0))
        .sum();
    all * 1_000 / u64::from(Mult::SCALE) / 4_000
}

/// What the one rare unit of a lucky job of `def` is worth on average, in
/// thousandths of a copper: the dearest of its outputs, or a dearer find.
fn lucky_worth(content: &Content, def: &ActionDef) -> u64 {
    let worth = |item| content.items.get(item).value.0 * lucky_price(content, item);
    let sure = def.outputs.iter().map(|o| worth(o.item)).max().unwrap_or(0);
    let Some(table) = def.extra.map(|t| content.loot.get(t)) else {
        return sure;
    };
    let always = table.always.iter().map(|r| worth(r.item)).max();
    let sure = sure.max(always.unwrap_or(0));
    let weights = table.entries.iter().map(|r| u64::from(r.weight));
    let all = (weights.sum::<u64>() + u64::from(table.nothing)).max(1);
    let more = table.entries.iter().map(|r| {
        let rolls = u64::from(r.weight) * u64::from(table.rolls);
        worth(r.item).saturating_sub(sure) * rolls / all
    });
    sure + more.sum::<u64>()
}

#[test]
fn selling_what_luck_brings_is_a_small_part_of_any_work() {
    let content = content();
    let hour = 3_600 * 60;
    let mut worst = (0, String::new());
    for (_, def) in content.actions.iter() {
        if !matches!(def.kind, ActionKind::Gather | ActionKind::Make) {
            continue;
        }
        let value = |item: ItemId| content.items.get(item).value.0;
        let made = brings(&content, def);
        let each: u64 = made.iter().map(|&(item, n)| value(item) * n).sum();
        if each == 0 {
            continue;
        }
        // Six hours of it, one moment in them, both as likely to work.
        let plain = each * (6 * hour / u64::from(def.time.max(1)));
        let lucky = lucky_worth(&content, def);
        let percent = lucky * 100 / plain;
        if percent > worst.0 {
            worst = (percent, def.id.clone());
        }
        assert!(
            percent <= 10,
            "{}: rare ones add {percent}% to its coins: what it brings needs a lower `rare_sells`",
            def.id
        );
    }
    assert!(worst.0 > 0, "nothing was measured");
}

#[test]
fn every_kind_of_work_can_give_a_rare_thing() {
    let content = content();
    let none = content
        .actions
        .iter()
        .filter(|(_, def)| !rarity::gives_rare(def));
    let none: Vec<&str> = none
        .filter(|(_, def)| def.project.is_none())
        // A search and a round of the grove bring nothing by themselves.
        .filter(|(_, def)| !def.outputs.is_empty() || def.extra.is_some())
        .map(|(_, def)| def.id.as_str())
        .collect();
    assert_eq!(none, [""; 0], "work that opts out");
    // A part whose rarity a thing keeps is a part of it: that is what makes
    // the chance of passing on high.
    for (_, item) in content.items.iter() {
        let Some(part) = item.keeps_rarity_of else {
            continue;
        };
        let mut makers = content.actions.iter().filter(|(_, def)| {
            let mut outputs = def.outputs.iter();
            outputs.any(|o| content.items.get(o.item).id == item.id)
        });
        assert!(
            makers.any(|(_, def)| rarity::pass::fitted(&content, def)),
            "{} keeps the rarity of {}, which nothing makes it of",
            item.id,
            content.items.get(part).id
        );
    }
}

#[test]
fn a_tier_is_worth_more_than_the_one_under_it() {
    let content = content();
    for (id, _) in content.items.iter() {
        let price = |tier| gives::price(&content, id, tier).0;
        assert!(price(Rarity::Common) < price(Rarity::Rare));
        assert!(price(Rarity::Rare) < price(Rarity::Supreme));
        assert!(price(Rarity::Supreme) < price(Rarity::Fantastic));
    }
}
