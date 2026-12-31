//! The free tools, of stone and wood (ticket 0709), over the game's own content: work is
//! slower with them, any other is used before them, and each leads to a better one.

use std::collections::BTreeMap;
use std::sync::Arc;

use game::pages::rough::better;
use rules::content::kinds::action::Req;
use rules::content::kinds::shop::Give;
use rules::gear::{ToolPick, rough};
use rules::in_use::works_with;
use rules::settings::SettingCmd;
use rules::{ActionId, Command, Content, ItemId, Pts, Ql, Sim, rarity};
use shuyi::core::TurnRules;

fn content() -> Arc<Content> {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    ctx.game.own.clone()
}

/// What the Trader gives for nothing that work or a fight uses.
fn free(content: &Content) -> Vec<ItemId> {
    let offers = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
    let free = offers.filter(|offer| offer.price.0 == 0);
    let items = free.filter_map(|offer| match offer.give {
        Give::Item { item, .. } => Some(item),
        _ => None,
    });
    items.collect()
}

/// A player at level 50 of everything with `held`, each at its quality.
fn with(content: &Arc<Content>, held: &[(ItemId, u32)]) -> Sim {
    let mut sim = Sim::new(Arc::clone(content), 7);
    sim.world.bank.instances.clear();
    for skill in &mut sim.world.skills {
        *skill = Pts::points(50);
    }
    for &(item, ql) in held {
        sim.world.grant(content, item, 1, Ql(ql * Ql::SCALE));
    }
    sim
}

/// What `sim` does `action` with, and how long an attempt takes.
fn plan(sim: &Sim, action: ActionId) -> Option<(ItemId, u32)> {
    let plan = sim.plan(action, None).ok()?;
    let tool = sim.world.bank.instances.get(&plan.tool?)?.item;
    Some((tool, plan.steps))
}

#[test]
fn every_free_thing_is_rough_and_leads_to_a_better_one() {
    let content = content();
    let free = free(&content);
    assert!(free.len() >= 15, "{}", free.len());
    let sim = with(&content, &[]);
    for item in free {
        let id = &content.items.get(item).id;
        assert!(rough(&content, item), "{id}");
        let made = better(&sim, item);
        // Some of the better ones are in the private files.
        if made.is_none() && !game::has_private_files() {
            continue;
        }
        let made = made.unwrap_or_else(|| panic!("{id} leads nowhere"));
        assert!(!rough(&content, made), "{id}");
    }
}

#[test]
fn a_made_tool_is_used_first_at_any_quality_and_is_faster() {
    let content = content();
    let mut seen = BTreeMap::new();
    for stone in free(&content) {
        let Some(tool) = &content.items.get(stone).tool else {
            continue;
        };
        let sim = with(&content, &[]);
        let made = better(&sim, stone);
        if made.is_none() && !game::has_private_files() {
            continue;
        }
        let made = made.unwrap_or_else(|| panic!("nothing better"));
        let both = with(&content, &[(stone, 5), (made, 1)]);
        let alone = with(&content, &[(stone, 5)]);
        for (action, def) in content.actions.iter() {
            let open = def.requires.iter().all(|r| matches!(r, Req::Skill(..)));
            if !open || !works_with(&content, action, tool.kind) {
                continue;
            }
            let (Some(iron), Some(rough)) = (plan(&both, action), plan(&alone, action)) else {
                continue;
            };
            assert_eq!((iron.0, rough.0), (made, stone), "{}", def.id);
            assert!(iron.1 <= rough.1, "{}: {iron:?}, {rough:?}", def.id);
            if iron.1 < rough.1 {
                *seen.entry(tool.kind).or_insert(0) += 1;
            }
        }
        // The player's own pick still goes first.
        let mut picks = both;
        let pick = SettingCmd::Tool {
            kind: tool.kind,
            skill: None,
            pick: Some(ToolPick::Item(stone)),
        };
        picks
            .apply(&Command::Setting(pick))
            .unwrap_or_else(|e| panic!("{e:?}"));
        let mut work = content.actions.iter().map(|(action, _)| action);
        let used = work.find_map(|a| {
            let fits = works_with(&content, a, tool.kind);
            fits.then(|| plan(&picks, a)).flatten()
        });
        assert!(used.is_none_or(|(item, _)| item == stone), "{used:?}");
    }
    assert!(seen.len() >= 10 || !game::has_private_files(), "{seen:?}");
}

#[test]
fn a_made_sword_and_shield_go_before_the_free_ones() {
    let content = content();
    for item in free(&content) {
        if content.items.get(item).tool.is_some() {
            continue;
        }
        let sim = with(&content, &[]);
        let made = better(&sim, item).unwrap_or_else(|| panic!("nothing better"));
        let both = with(&content, &[(item, 5), (made, 1)]);
        let best = both
            .world
            .bank
            .instances
            .values()
            .max_by_key(|held| rarity::rank(&content, held));
        assert_eq!(best.map(|held| held.item), Some(made));
    }
}
