//! The game's own recipes to find (ticket 0215): hints lead to every one, and
//! there is always one within reach. The public files cook nothing: there is
//! nothing to check without the private ones.

use std::collections::BTreeSet;
use std::sync::Arc;

use rules::content::kinds::action::{ActionDef, Input};
use rules::content::kinds::shop::Give;
use rules::kitchen::{self, Larder, Supply, Vessel};
use rules::{ActionId, Content, ItemId, Pts, Sim};

/// The game's content, if it has recipes to find.
fn cookbook() -> Option<Arc<Content>> {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = ctx.game.own.clone();
    (!content.kitchen.hidden.is_empty()).then_some(content)
}

/// Whether `input` takes `item`.
fn takes(content: &Content, input: &Input, item: ItemId) -> bool {
    match input {
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => content.items.get(item).tags.contains(tag),
    }
}

/// The dishes found by following hints from `first` in `vessel` until they
/// lead nowhere.
fn follow(sim: &mut Sim, larder: &Larder, vessel: Vessel, first: ItemId) -> BTreeSet<ActionId> {
    let content = sim.content.clone();
    let mut found = BTreeSet::new();
    let mut items = vec![first];
    loop {
        let tasted = kitchen::taste(sim, larder, vessel, &items);
        if let Some(new) = tasted.new {
            sim.world.kitchen.learned.insert(new);
            found.insert(new);
        } else if let Some(hint) = tasted.hint {
            let mut leads = tasted.leads.iter().copied();
            let added = leads.find(|&i| takes(&content, &hint.input, i));
            items.push(added.unwrap_or_else(|| panic!("{hint:?} of {items:?} leads nowhere")));
        } else if items.len() > 1 {
            items.truncate(1);
        } else {
            return found;
        }
    }
}

#[test]
fn hints_lead_from_each_ingredient_to_every_dish_it_goes_in() {
    let Some(content) = cookbook() else { return };
    let new = Sim::new(content.clone(), 11);
    let larder = Larder::of(&new);
    let hidden = &content.kitchen.hidden;
    for (item, def) in content.items.iter() {
        for &vessel in &content.kitchen.vessels {
            let own = hidden.iter().copied().filter(|&id| {
                let action = content.actions.get(id);
                Vessel::of(action) == vessel && action.uses_up(&content, item)
            });
            let own: BTreeSet<ActionId> = own.collect();
            if !own.is_empty() {
                let found = follow(&mut new.clone(), &larder, vessel, item);
                assert_eq!(found, own, "from {}", def.id);
            }
        }
    }
}

/// What the trader sells for the kitchen from the first minute leads a new
/// player to a dish of the first levels that needs nothing further off.
#[test]
fn what_a_new_player_buys_leads_to_a_dish_soon() {
    let Some(content) = cookbook() else { return };
    let new = Sim::new(content.clone(), 3);
    let larder = Larder::of(&new);
    for good in ["milk", "wild_egg", "fowl", "mutton", "pepper", "raisin"] {
        let (item, _) = content.items.find(good).unwrap();
        let soon = |vessel: &Vessel| {
            let tasted = kitchen::taste(&new, &larder, *vessel, &[item]);
            let level = |id: ActionId| content.actions.get(id).difficulty.0;
            tasted.new.map_or_else(
                || tasted.hint.is_some_and(|h| h.far.0 <= Pts::points(8)),
                |id| level(id) <= Pts::points(8).0,
            )
        };
        assert!(content.kitchen.vessels.iter().any(soon), "{good}");
    }
}

/// The tabs with a dish to find that a player at `level` in everything, with
/// nothing in the bank, can cook with what can be come by, and that is at most
/// ten levels under it.
fn within_reach(content: &Arc<Content>, level: u32) -> BTreeSet<Option<String>> {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(level));
    sim.world.bank.stacks.clear();
    let larder = Larder::of(&sim);
    let near = |input: &Input| {
        let mut items = content.items.iter();
        items.any(|(i, _)| takes(content, input, i) && larder.supply(i, 1) != Supply::Far)
    };
    let hidden = content.kitchen.hidden.iter();
    let hidden = hidden.map(|&id| (id, content.actions.get(id)));
    let near = hidden.filter(|&(id, d)| {
        let new = d.difficulty.0 + Pts::points(10).0 > Pts::points(level).0;
        new && sim.unlocked(id) && d.inputs.iter().all(near)
    });
    near.map(|(_, d)| d.tab.clone()).collect()
}

#[test]
fn at_every_level_there_is_a_dish_to_find() {
    let Some(content) = cookbook() else { return };
    let of = |id: &ActionId| content.actions.get(*id).tab.clone();
    let tabs: BTreeSet<Option<String>> = content.kitchen.hidden.iter().map(of).collect();
    for level in 1..=95 {
        let near = within_reach(&content, level);
        assert!(!near.is_empty(), "{level}");
        // The grain for a first loaf is found at foraging 9: from there on
        // each tab has its own.
        assert!(level < 10 || near == tabs, "{level}: {near:?}");
    }
}

/// Four of the kitchen's tabs train one skill: each says how many dishes it
/// has to find itself.
#[test]
fn a_tab_counts_its_own_dishes_to_find() {
    let Some(content) = cookbook() else { return };
    let mut h = crate::in_the_world();
    h.show_debug("cheat_skill_50");
    h.steps(1);
    h.show_debug("click_sidebar_cooking");
    h.steps(1);
    for (n, tab) in (0..).zip(["hot_food", "baking", "beverages", "dairy", "mill"]) {
        crate::click_hit(&mut h, game::skin::widget::TAB, n);
        let shell = h.screen::<game::shell::Shell>();
        let shell = shell.unwrap_or_else(|| panic!("no shell"));
        let game::view::PageView::Workbench(bench) = &shell.view().page else {
            panic!("no recipes on {tab}");
        };
        let shown = bench.tabs.iter().find(|t| t.current);
        assert_eq!(shown.map(|t| t.id.as_str()), Some(tab));
        let hidden = content.kitchen.hidden.iter();
        let hidden = hidden.filter(|&&id| content.actions.get(id).tab.as_deref() == Some(tab));
        let left = hidden.count();
        let words = (left > 0).then(|| format!("{left} to find"));
        assert_eq!(bench.to_find, words, "{tab}");
    }
}

#[test]
fn what_other_dishes_are_made_from_is_known() {
    let Some(content) = cookbook() else { return };
    let given = |item: ItemId| {
        let mut makers = content.actions.iter();
        let known = makers.any(|(_, d)| !d.hidden && d.gives(&content).any(|i| i == item));
        let mut offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
        let sold = |give: &Give| matches!(give, Give::Item { item: i, .. } if *i == item);
        let mut loot = content.loot.iter();
        let dropped = loot.any(|(_, t)| {
            let mut rows = t.always.iter().chain(&t.entries);
            rows.any(|row| row.item == item)
        });
        let grown = |d: &ActionDef| d.tree.as_ref().is_some_and(|t| t.heart == Some(item));
        let grown = content.actions.iter().any(|(_, d)| grown(d));
        known || dropped || grown || offers.any(|o| sold(&o.give))
    };
    for (_, def) in content.actions.iter() {
        for input in &def.inputs {
            if let Input::Item { item, .. } = input {
                let name = &content.items.get(*item).id;
                assert!(given(*item), "{} takes {name}, a dish to find", def.id);
            }
        }
    }
}
