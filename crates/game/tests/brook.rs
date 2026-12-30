//! The Brook, the first water, takes a fishing rod as the others do (ticket 0726): a new
//! player has one, and a save at work there from before goes on, or says what is missing.

use std::sync::Arc;

use game::content_files;
use game::pages::need::Want;
use rules::content::kinds::action::Need;
use rules::content::kinds::shop::Give;
use rules::event::{Event, StopReason};
use rules::state::{Activity, Until};
use rules::{ActionId, Command, Content, Sim, Steps, ToolKind, save};
use shuyi::core::TurnRules;

/// The game's content with the Brook and the rods' kind; `None` on the public files.
fn brook() -> Option<(Arc<Content>, ActionId, ToolKind)> {
    let content = content_files::build(&game::game().bundle());
    let content = Arc::new(content.unwrap_or_else(|errors| panic!("{errors:?}")));
    // Its id is from when it took no rod.
    let action = content.actions.find("fish_brook_by_hand")?.0;
    let rod = content.tool_kinds.get("fishing_rod")?;
    Some((content, action, rod))
}

/// Whether `item` is a rod.
fn is_rod(content: &Content, item: rules::ItemId, rod: ToolKind) -> bool {
    let tool = content.items.get(item).tool.as_ref();
    tool.is_some_and(|t| t.kind == rod)
}

/// A new game, at work at the Brook.
fn at_work(content: &Arc<Content>, action: ActionId) -> Sim {
    let mut sim = Sim::new(content.clone(), 7);
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap_or_else(|e| panic!("{e:?}"));
    sim
}

/// Saved, loaded and played for a minute: why the work stopped, if it did.
fn after_a_load(content: &Arc<Content>, sim: &Sim) -> (Sim, Option<StopReason>) {
    let text = save::to_text(sim, &game::made(), &save::SaveMeta::default());
    let (mut sim, ..) = save::from_text(content.clone(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    let steps = u32::try_from(Steps::secs(60).0).unwrap_or(u32::MAX);
    let events = sim.apply(&Command::Advance { steps });
    let events = events.unwrap_or_else(|e| panic!("{e:?}"));
    let why = events.into_iter().find_map(|event| match event {
        Event::Stopped { why } => Some(why),
        _ => None,
    });
    (sim, why)
}

#[test]
fn a_new_player_has_a_rod_for_the_brook_and_the_shop_gives_one() {
    let Some((content, action, rod)) = brook() else {
        return;
    };
    let tool = content.actions.get(action).tool.as_ref();
    let tool = tool.unwrap_or_else(|| panic!("the Brook takes no tool"));
    assert!(tool.kind == rod && tool.need == Need::Required);
    let sim = Sim::new(content.clone(), 7);
    let mut held = sim.world.bank.instances.values();
    assert!(
        held.any(|i| is_rod(&content, i.item, rod)),
        "none at the start"
    );
    let offers = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
    let mut free = offers.filter(|offer| offer.price.0 == 0);
    let gives =
        |give: &Give| matches!(give, Give::Item { item, .. } if is_rod(&content, *item, rod));
    assert!(free.any(|offer| gives(&offer.give)), "none is free");
}

#[test]
fn a_save_at_the_brook_goes_on_or_says_that_the_rod_is_missing() {
    let Some((content, action, rod)) = brook() else {
        return;
    };
    let mut sim = at_work(&content, action);
    let (after, why) = after_a_load(&content, &sim);
    assert_eq!(why, None, "with a rod it goes on");
    assert!(matches!(after.world.activity, Activity::Working(_)));
    let instances = &mut sim.world.bank.instances;
    instances.retain(|_, i| !is_rod(&content, i.item, rod));
    let (after, why) = after_a_load(&content, &sim);
    assert_eq!(why, Some(StopReason::NoTool(rod)));
    // The note's click goes to where one is had.
    assert!(Want::Tool(rod).source(&after).is_some());
}
