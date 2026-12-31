//! What is in use is told of on every page, for every kind of thing the game
//! picks by itself, new content included (tickets 0651 to 0653): the best has the
//! mark in the bank and the next says that a better one is used, each page whose
//! work takes a tool shows it at its head, and one that takes over is told of
//! once, live and away alike. The kinds, the pages and the works are walked, not
//! listed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::bank::{self, BankLayout, BankView, SlotMark};
use game::pages::need::Want;
use game::pages::{self, in_use};
use game::session::Session;
use game::shell::intent::{Intent, PageRef, page_view};
use game::shell::layout::Head;
use game::shell::state::UiState;
use game::shell::toasts;
use game::shell::{Shell, cheats, guide, modal};
use game::text::Text;
use game::view::PageView;
use game::view::overlay::ModalBody;
use rules::away::AwayReport;
use rules::bank_cmd::{self, BankCmd};
use rules::cheat::CheatCmd;
use rules::content::kinds::action::ActionKind;
use rules::content::kinds::shop::Give;
use rules::gear::{self, GearCmd, ToolPick, Work};
use rules::ids::{Table, ToolKind};
use rules::in_use::{InUse, Role, Than, roles, works};
use rules::rarity::RareCmd;
use rules::settings::SettingCmd;
use rules::shop::ShopCmd;
use rules::state::singles::{FIRST_COPY, turn};
use rules::state::{Pick, Rarity, StackKey, Until};
use rules::units::Coins;
use rules::{
    Command, Content, Event, Holding, InstanceId, ItemId, Pts, Ql, Sim, Steps, bundle, trade,
};
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

/// The game, with nothing under way.
fn game() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// `content` with every thing dear enough to sell one by one, not only in bundles.
fn dear(content: &Content) -> Arc<Content> {
    let mut content = content.clone();
    let items = content.items.iter().map(|(id, item)| {
        let mut item = item.clone();
        item.value.0 *= 1_000;
        (content.items.names.name(id).to_owned(), item)
    });
    content.items = Table::new(items.collect::<Vec<_>>());
    Arc::new(content)
}

/// A world of `content` with every skill at 100 and nothing in its bank.
fn bare(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    for skill in &mut sim.world.skills {
        *skill = Pts::points(100);
    }
    sim.world.bank.instances.clear();
    sim.world.bank.stacks.clear();
    sim.world.equipped.clear();
    sim.world.bank.slots = 5_000;
    sim.world.coins = Coins(1_000_000_000);
    sim
}

/// `item` of quality `ql` comes in; what is said of it.
fn grant(sim: &mut Sim, item: ItemId, ql: u32) -> Vec<Event> {
    let ql = Ql(ql * Ql::SCALE);
    let grant = CheatCmd::Grant { item, count: 1, ql };
    let done = sim.apply(&Command::Cheat(grant));
    done.unwrap_or_else(|why| panic!("{why:?}"))
}

/// The newest single thing of `sim`'s bank that isn't counted yet, as no command ran
/// since it came in.
fn newest(sim: &Sim) -> InstanceId {
    let last = sim.world.bank.instances.own().keys().next_back();
    *last.unwrap_or_else(|| panic!("nothing there"))
}

/// The `item` of quality `ql` in `sim`'s bank, any of those alike.
fn the(sim: &Sim, item: ItemId, ql: u32) -> InstanceId {
    let mut held = sim.world.bank.instances.of(item);
    let found = held.find(|(_, held)| held.ql == Ql(ql * Ql::SCALE));
    found.unwrap_or_else(|| panic!("nothing there")).0
}

/// How many units of a stack [`bring`] brings.
const BROUGHT: u32 = 3;

/// Brings `item` in, a single one or a stack, and says where it is. Of what
/// stacks, `better` ones are Rare: they lie in a stack of their own.
fn bring(sim: &mut Sim, item: ItemId, ql: u32, better: bool) -> Holding {
    if !sim.content.items.get(item).stack {
        grant(sim, item, ql);
        return Holding::Instance(the(sim, item, ql));
    }
    let rarity = if better { Rarity::Rare } else { Rarity::Common };
    let ql = Ql(ql * Ql::SCALE);
    let stock = CheatCmd::Stock {
        item,
        rarity,
        count: BROUGHT,
        ql,
        best: ql,
    };
    assert!(sim.apply(&Command::Cheat(stock)).is_ok());
    Holding::Stack(StackKey {
        rarity,
        ..StackKey::common(item)
    })
}

/// Those of `events` that say that something took over.
fn told(events: &[Event]) -> Vec<&Event> {
    let own = events.iter();
    own.filter(|e| matches!(e, Event::TookOver { .. }))
        .collect()
}

/// The bank page of `sim`, with `picked` on its sheet.
fn bank_of(ctx: &Ctx<Data>, sim: &Sim, picked: Holding) -> BankView {
    let text = Text::over(ctx, &sim.content.text);
    let pantry = match picked {
        Holding::Stack(key) => sim.content.in_pantry(key.item),
        Holding::Instance(_) => false,
    };
    let page = if pantry {
        PageRef::Pantry
    } else {
        PageRef::Bank
    };
    let mut ui = UiState::on(page);
    let layout = BankLayout::of(&Shell::layout(ctx, Head::Plain).page);
    // As a link does it: a spare lies in the tray of those alike.
    bank::show(&mut ui, sim, picked, layout.cols(), &text);
    bank::build(sim, &ui, &text, &Fmt::of(ctx), &layout)
}

/// The first item of each role, but for clothes, which have a role for each skill
/// they help: those are looked at by the slot.
fn kinds(content: &Content) -> BTreeMap<String, (Role, ItemId)> {
    let mut all = BTreeMap::new();
    for (item, _) in content.items.iter() {
        for role in roles(content, item) {
            let id = match &role {
                Role::Clothes(at, _) => format!("clothes.{at}"),
                role => role.id(content),
            };
            all.entry(id).or_insert((role, item));
        }
    }
    all
}

/// Of two of every kind of thing the game picks by itself, the better has the
/// mark, on its tile and its sheet, and the other's sheet names it.
#[test]
fn the_best_of_every_kind_is_marked_and_the_next_is_a_spare() {
    let mut ctx = game();
    ctx.game.own = dear(&ctx.game.own);
    let content = &ctx.game.own;
    let fmt = Fmt::of(&ctx);
    let text = Text::over(&ctx, &content.text);
    let kinds = kinds(content);
    assert!(kinds.len() > 3, "{:?}", kinds.keys());
    let mut wrong = Vec::new();
    for (id, (role, item)) in &kinds {
        // What is used up is told of by the stack; eight chests hold at once.
        if matches!(
            role,
            Role::Arrow | Role::Trap | Role::Cure(_) | Role::Ware(_)
        ) {
            continue;
        }
        let mut sim = bare(content);
        let full = match role {
            Role::Home(spot) if spot == rules::home::CHEST => rules::home::CHESTS,
            _ => 1,
        };
        let mut best = Vec::new();
        // A bow is of use with an arrow to shoot.
        if let (Role::Bow, Some((_, arrow))) = (role, kinds.get("arrow")) {
            grant(&mut sim, *arrow, 60);
        }
        let spare = bring(&mut sim, *item, 20, false);
        for _ in 0..full {
            best.push(bring(&mut sim, *item, 60, true));
        }
        if let (Role::Worn(_) | Role::Weapon | Role::Shield, Holding::Instance(one)) =
            (role, best[0])
        {
            let wear = Command::Gear(GearCmd::Wear(one));
            assert!(sim.apply(&wear).is_ok(), "{id}");
            // Worn, it is no more any one of those alike.
            let own = sim.world.bank.instances.own().iter();
            let worn = own.map(|(id, _)| *id).find(|id| {
                let mut worn = sim.world.equipped.values();
                worn.any(|worn| worn == id)
            });
            best[0] = Holding::Instance(worn.unwrap_or_else(|| panic!("{id}: not worn")));
        }
        // A ring goes on both hands.
        let two = content.items.get(*item).equip.as_ref();
        if two.is_some_and(|e| e.also.is_some()) {
            sim.world
                .equipped
                .retain(|_, on| Holding::Instance(*on) == best[0]);
        }
        for &one in &best {
            let view = bank_of(&ctx, &sim, one);
            let mark = view.picked.is_some_and(|s| s.has(SlotMark::InUse));
            let used = view.detail.and_then(|d| d.used);
            if !mark || !used.as_ref().is_some_and(|u| u.used && !u.words.is_empty()) {
                wrong.push(format!("{id}: the best says {used:?}, marked: {mark}"));
            }
        }
        let view = bank_of(&ctx, &sim, spare);
        let mark = view.picked.is_some_and(|s| s.has(SlotMark::InUse));
        let used = view.detail.and_then(|d| d.used);
        let there = rules::in_use::Thing::of(&sim.world, best[0]);
        let name = there.map(|t| in_use::thing(&sim, &t, &text, &fmt));
        let name = name.unwrap_or_default();
        let names = |u: &in_use::UseView| !u.used && u.words.contains(&name) && u.other.is_some();
        if mark || !used.as_ref().is_some_and(names) {
            wrong.push(format!("{id}: the spare says {used:?}, marked: {mark}"));
        }
        // It is safe to sell all of lower quality: what is used stays.
        let all = BankCmd::SellBelow {
            item: None,
            below: Ql::MAX,
        };
        let _ = sim.apply(&Command::Bank(all));
        let left = |what: &Holding| match what {
            Holding::Stack(key) => sim.world.bank.count(*key),
            Holding::Instance(id) => u64::from(sim.world.bank.instances.contains_key(id)),
        };
        // Of a stack every unit stays.
        let whole = |what: &Holding| match what {
            Holding::Stack(_) => left(what) == u64::from(BROUGHT),
            Holding::Instance(_) => left(what) == 1,
        };
        if left(&spare) > 0 || !best.iter().all(whole) {
            wrong.push(format!("{id}: selling the lower ones took another"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A bow with no arrow the character may shoot opens no fight, and nothing is said of
/// it; the first arrows put it to use again. It stays the best tool of its kind.
#[test]
fn a_bow_opens_fights_while_there_are_arrows() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let kinds = kinds(content);
    let (Some((_, bow)), Some((_, arrow))) = (kinds.get("bow"), kinds.get("arrow")) else {
        return;
    };
    let mut sim = bare(content);
    grant(&mut sim, *bow, 20);
    let events = grant(&mut sim, *bow, 60);
    let fights = |e: &&Event| {
        matches!(
            e,
            Event::TookOver {
                role: Role::Bow,
                ..
            }
        )
    };
    let told = told(&events);
    assert!(!told.iter().copied().any(|e| fights(&e)), "{told:?}");
    let own = Holding::Instance(the(&sim, *bow, 60));
    let opens = |sim: &Sim| {
        let used = InUse::of(sim).about(own).used;
        let view = bank_of(&ctx, sim, own);
        let mark = view.picked.is_some_and(|s| s.has(SlotMark::InUse));
        assert_eq!(mark, !used.is_empty());
        let words = view.detail.and_then(|d| d.used).map(|u| u.words);
        let opens = words.is_some_and(|w| w.contains(&text.get("use.bow")));
        assert_eq!(opens, used.contains(&Role::Bow));
        opens
    };
    assert!(!opens(&sim), "no arrows");
    grant(&mut sim, *arrow, 50);
    assert!(opens(&sim), "arrows");
    let key = StackKey::common(*arrow);
    let stack = sim.world.bank.stacks.get_mut(&key);
    stack.unwrap_or_else(|| panic!("no arrow")).locked = true;
    assert!(!opens(&sim), "the arrows are locked");
}

/// Arrows, cures and wares come in stacks: the one that is used, first or for good, has the mark.
#[test]
fn what_is_used_up_first_is_marked() {
    let ctx = game();
    let content = &ctx.game.own;
    for (id, (role, item)) in kinds(content) {
        if !matches!(
            role,
            Role::Arrow | Role::Trap | Role::Cure(_) | Role::Ware(_)
        ) {
            continue;
        }
        let mut sim = bare(content);
        if let Some((_, bow)) = kinds(content).get("bow") {
            grant(&mut sim, *bow, 50);
        }
        if let Role::Cure(kind) = role {
            let pick = rules::medicine::Pick::Best;
            sim.world.medicine.picks.insert(kind, pick);
        }
        if role == Role::Trap {
            sim.world.hunt.traps.item = Some(item);
        }
        let own = content.items.iter();
        let own: Vec<ItemId> = own
            .filter(|(item, _)| roles(content, *item).contains(&role))
            .map(|(item, _)| item)
            .collect();
        for &item in &own {
            grant(&mut sim, item, 50);
        }
        let marked: Vec<ItemId> = own
            .iter()
            .copied()
            .filter(|&item| {
                let stack = Holding::Stack(StackKey::common(item));
                let view = bank_of(&ctx, &sim, stack);
                view.picked.is_some_and(|s| s.has(SlotMark::InUse))
            })
            .collect();
        assert_eq!(marked.len(), 1, "{id}: {marked:?}");
        let about = |item| InUse::of(&sim).about(Holding::Stack(StackKey::common(item)));
        for item in own.into_iter().filter(|item| *item != marked[0]) {
            let about = about(item);
            let than = about.instead().map(|other| other.than);
            // A trap is the player's own choice.
            let first = if role == Role::Trap {
                Than::Chosen
            } else {
                Than::First
            };
            assert_eq!(than, Some(first), "{id}");
        }
    }
}

/// What a page's head says of its tool, for `ui` in `sim`'s world.
fn head(ctx: &Ctx<Data>, sim: &Sim, ui: &UiState) -> (PageView, Option<in_use::ToolHead>) {
    let text = Text::over(ctx, &sim.content.text);
    let page = page_view(&ui.page, &text, sim, ui);
    let tool = in_use::tool(sim, ui, &page, &text, &Fmt::of(ctx));
    (page, tool)
}

/// Which tool of `sim`'s bank the head `tool` shows, by its link; or where the
/// click picks another, by its name and quality, which is the one marked as used
/// in the window it opens.
fn shown(ctx: &Ctx<Data>, sim: &Sim, tool: &in_use::ToolHead) -> Option<InstanceId> {
    let text = Text::over(ctx, &sim.content.text);
    let fmt = Fmt::of(ctx);
    match Want::from_hit(tool.need.hit)? {
        Want::Thing(Holding::Instance(id)) | Want::Kit(id) => return Some(id),
        Want::Pick(..) => {}
        _ => return None,
    }
    let Some(Intent::Modal(open)) = pages::need::go(sim, tool.need.hit) else {
        panic!("no window: {tool:?}");
    };
    let ModalBody::Allow(list) = modal::build(&open, sim, &text, &fmt).body else {
        panic!("another window: {tool:?}");
    };
    let used: Vec<_> = list.rows.iter().filter(|row| row.used).collect();
    assert_eq!(used.len(), 1, "one is used: {used:?}");
    let ql = used[0].ql.as_ref().map(|(ql, _)| ql.as_str());
    assert_eq!(
        (&used[0].name, ql),
        (&tool.need.name, Some(&*tool.need.count))
    );
    let mut all = sim.world.bank.instances.keys().copied();
    all.find(|&id| {
        let own = in_use::named(sim, Holding::Instance(id), &text, &fmt);
        own.is_some_and(|own| {
            (own.name, own.count) == (tool.need.name.clone(), tool.need.count.clone())
        })
    })
}

/// Every work that takes a tool shows it at its page's head, picked or running:
/// the best one owned, a click away; and with none owned the one it needs, which
/// leads to its source.
#[test]
fn every_page_whose_work_takes_a_tool_shows_it() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut without = bare(content);
    let mut with = bare(content);
    // Of each kind of tool a poor one and a good one, the good one last.
    let mut best: BTreeMap<_, InstanceId> = BTreeMap::new();
    for ql in [10, 70] {
        let mut seen = BTreeSet::new();
        for (item, def) in content.items.iter() {
            if let Some(tool) = &def.tool
                && seen.insert(tool.kind)
            {
                grant(&mut with, item, ql);
                best.insert(tool.kind, the(&with, item, ql));
            }
        }
    }
    for sim in [&mut with, &mut without] {
        for id in content.projects.names.ids() {
            sim.world.projects.built.insert(id, Ql(500_000));
        }
    }
    let mut wrong = Vec::new();
    let mut looked = BTreeSet::new();
    for (_, page) in content.pages.iter() {
        for (tab, (_, actions)) in (0u8..).zip(pages::tabs(&with, page)) {
            for action in actions {
                let def = content.actions.get(action);
                let Some(tool) = &def.tool else { continue };
                // The farm's go by the plot; upgrading has a thing of its own.
                if def.kind == ActionKind::Improve || rules::farm::plans(content, action) {
                    continue;
                }
                let at = format!("{}: {}", page.id, def.id);
                let place = pages::Place {
                    page: page.id.clone(),
                    tab,
                    action: def.id.clone(),
                };
                for (sim, held) in [(&with, best.get(&tool.kind)), (&without, None)] {
                    let mut ui = UiState::on(PageRef::Bank);
                    guide::go_to(&mut ui, sim, &place);
                    // A card is pointed at.
                    let (view, _) = head(&ctx, sim, &ui);
                    if let Some((on, _)) = view.find(&def.id) {
                        ui.hover = Some(on);
                    }
                    if matches!(view, PageView::Closed(_)) {
                        continue;
                    }
                    let (view, tool) = head(&ctx, sim, &ui);
                    // A road page shows the stretch that is next.
                    if matches!(view, PageView::Roads(_)) && tool.is_some() {
                        looked.insert(page.id.clone());
                        continue;
                    }
                    let hit = tool.as_ref().map(|t| Want::from_hit(t.need.hit));
                    let want = match held {
                        Some(&id) => Want::Kit(id),
                        None => Want::Tool(
                            def.tool
                                .as_ref()
                                .map_or_else(|| panic!("{at} takes no tool"), |own| own.kind),
                        ),
                    };
                    let leads = tool.as_ref().is_some_and(|t| t.need.source.is_some());
                    if hit != Some(Some(want)) || !leads {
                        wrong.push(format!("{at}: {want:?}, not {tool:?}"));
                    }
                    looked.insert(page.id.clone());
                }
            }
        }
    }
    wrong.truncate(20);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Each page some work of which takes a tool was looked at.
    let takes = content.pages.iter().filter(|(_, page)| {
        let mut works = pages::works_of(content, page);
        works.any(|w| w.tool.is_some() && w.kind != ActionKind::Improve)
    });
    let sheet = |p: &str| {
        content
            .pages
            .find(p)
            .is_some_and(|(_, p)| p.tabs.is_empty())
    };
    for (_, page) in takes {
        let farm = rules::farm::work_of(content, false);
        let farm = farm.is_some_and(|a| page.hosts.contains(&content.actions.get(a).skill));
        assert!(
            looked.contains(&page.id) || farm || sheet(&page.id),
            "{} was not looked at",
            page.id
        );
    }
}

/// A poorer tool the player picked for one skill is the one its plans take, its
/// pages show at their heads and the bank names, and no other skill's.
#[test]
fn a_tool_picked_for_a_skill_is_named_everywhere() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let places = |sim: &Sim| {
        let mut all = Vec::new();
        for (_, page) in content.pages.iter() {
            for (tab, (_, actions)) in (0u8..).zip(pages::tabs(sim, page)) {
                all.extend(actions.into_iter().map(|a| (page.id.clone(), tab, a)));
            }
        }
        all
    };
    let (mut heads, mut plans, mut wrong) = (0, 0, Vec::new());
    for kind in content.tool_kinds.ids() {
        let of_kind = |item: &ItemId| {
            let tool = content.items.get(*item).tool.as_ref();
            tool.is_some_and(|t| t.kind == kind)
        };
        let mut items: Vec<ItemId> = content.items.names.ids().filter(of_kind).collect();
        // The free one is never the good one.
        if items.len() > 1 && rules::gear::rough(content, items[0]) {
            items.swap(0, 1);
        }
        let [good, poor, ..] = items[..] else {
            continue;
        };
        let mut sim = bare(content);
        for id in content.projects.names.ids() {
            sim.world.projects.built.insert(id, Ql(500_000));
        }
        grant(&mut sim, good, 70);
        let best = the(&sim, good, 70);
        grant(&mut sim, poor, 10);
        let picked = the(&sim, poor, 10);
        for skill in works(content, &Role::Tool(kind)) {
            let mut sim = sim.clone();
            let pick = |skill| {
                let pick = Some(ToolPick::Item(poor));
                Command::Setting(SettingCmd::Tool { kind, skill, pick })
            };
            let done = sim.apply(&pick(Some(skill)));
            assert_eq!(done, Ok(vec![]), "nothing is told of the player's own pick");
            let name = text.get(&format!("skill.{}", content.skills.get(skill).id));
            let used = |id| {
                let view = bank_of(&ctx, &sim, Holding::Instance(id));
                view.detail.and_then(|d| d.used).unwrap_or_default()
            };
            let said = used(picked);
            if !said.used || said.words != format!("Used for {name}.") {
                wrong.push(format!("{name}: {said:?}"));
            }
            assert!(!used(best).words.contains(&name) || !used(best).used);
            for (page, tab, action) in places(&sim) {
                let def = content.actions.get(action);
                let takes = def.tool.as_ref().is_some_and(|t| t.kind == kind);
                let tended = matches!(def.kind, ActionKind::Improve | ActionKind::Tend);
                if !takes || tended {
                    continue;
                }
                let own = if def.skill == skill { picked } else { best };
                if let Ok(plan) = sim.plan(action, None) {
                    plans += 1;
                    if plan.tool != Some(own) {
                        wrong.push(format!("{}: the plan has {:?}", def.id, plan.tool));
                    }
                }
                let action = def.id.clone();
                let mut ui = UiState::on(PageRef::Bank);
                guide::go_to(&mut ui, &sim, &pages::Place { page, tab, action });
                let (view, _) = head(&ctx, &sim, &ui);
                if let Some((on, _)) = view.find(&def.id) {
                    ui.hover = Some(on);
                }
                let (view, tool) = head(&ctx, &sim, &ui);
                if matches!(
                    view,
                    PageView::Closed(_) | PageView::Roads(_) | PageView::Kitchen(_)
                ) {
                    continue;
                }
                heads += 1;
                let hit = tool.as_ref().and_then(|t| shown(&ctx, &sim, t));
                if hit != Some(own) {
                    wrong.push(format!("{}: the head has {hit:?}", def.id));
                }
            }
            // For all work, the best one is the one not picked.
            assert_eq!(sim.apply(&pick(None)), Ok(vec![]));
            let spare = bank_of(&ctx, &sim, Holding::Instance(best));
            let spare = spare.detail.and_then(|d| d.used).unwrap_or_default();
            let other = Holding::Instance(picked);
            // A hatchet left for no work is still one to fight with.
            let fights = spare.used && spare.words == text.get("use.fights");
            let picked = spare.words.starts_with("You picked another: ");
            let named = spare.other == Some(other) && picked;
            if !(fights || named) {
                wrong.push(format!("{name}: the spare says {spare:?}"));
            }
        }
    }
    wrong.truncate(20);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(heads > 0 && plans > 0, "{heads} heads, {plans} plans");
}

/// The Discover tab's head has the pan or pot of the cook whose dish it is: other
/// skills use a pan and a pot too, and may have picked another.
#[test]
fn the_discover_tab_shows_the_cooks_own_pan_and_pot() {
    let ctx = game();
    let content = &ctx.game.own;
    let kitchen = &content.kitchen;
    let page = content
        .pages
        .iter()
        .find(|(_, p)| p.id == "cooking")
        .map(|(_, p)| p);
    let mut looked = 0;
    for (at, vessel) in kitchen.vessels.iter().enumerate() {
        let (Some(kind), Some(page)) = (vessel.tool, page) else {
            continue;
        };
        let of_kind = |item: &ItemId| {
            let tool = content.items.get(*item).tool.as_ref();
            tool.is_some_and(|t| t.kind == kind)
        };
        let mut items: Vec<ItemId> = content.items.names.ids().filter(of_kind).collect();
        // The free one is never the good one.
        if items.len() > 1 && rules::gear::rough(content, items[0]) {
            items.swap(0, 1);
        }
        let [good, poor, ..] = items[..] else {
            continue;
        };
        let mut sim = bare(content);
        for id in content.projects.names.ids() {
            sim.world.projects.built.insert(id, Ql(500_000));
        }
        grant(&mut sim, good, 70);
        let best = the(&sim, good, 70);
        grant(&mut sim, poor, 10);
        let picked = the(&sim, poor, 10);
        let dishes = kitchen.hidden.iter().map(|&id| content.actions.get(id));
        let dishes = dishes.filter(|d| rules::kitchen::Vessel::of(d) == *vessel);
        let mut skills: Vec<_> = dishes.map(|d| d.skill).collect();
        skills.sort_unstable();
        let count = |skill| skills.iter().filter(|&&s| s == skill).count();
        let cook = *skills.iter().max_by_key(|&&s| count(s)).unwrap();
        for skill in works(content, &Role::Tool(kind)) {
            let mut sim = sim.clone();
            let pick = Some(ToolPick::Item(poor));
            let skill_only = Some(skill);
            let pick = SettingCmd::Tool {
                kind,
                skill: skill_only,
                pick,
            };
            assert_eq!(sim.apply(&Command::Setting(pick)), Ok(vec![]));
            let place = pages::Place {
                page: page.id.clone(),
                tab: pages::kitchen::tab(&sim, page).unwrap(),
                action: String::new(),
            };
            let mut ui = UiState::on(PageRef::Bank);
            guide::go_to(&mut ui, &sim, &place);
            ui.kitchen.vessel = Some(at);
            let (view, tool) = head(&ctx, &sim, &ui);
            assert!(matches!(view, PageView::Kitchen(_)), "{view:?}");
            let own = if skill == cook { picked } else { best };
            let hit = tool.as_ref().and_then(|t| shown(&ctx, &sim, t));
            let name = &content.skills.get(skill).id;
            assert_eq!(
                hit,
                Some(own),
                "{} with {name}'s own pick",
                content.tool_kinds.name(kind)
            );
            looked += 1;
        }
    }
    assert!(looked > 0 || kitchen.vessels.iter().all(|v| v.tool.is_none()));
}

/// Which tool is used is the rules' to say, in one place: nothing else holds two of a
/// kind against each other.
#[test]
fn only_the_rule_compares_tools() {
    /// Those that hold things against each other by their quality, and what.
    const KNOWN: [(&str, &str); 7] = [
        ("rules/src/gear/", "the rule itself"),
        ("rules/src/gear.rs", "weapons and shields"),
        ("rules/src/in_use.rs", "how a spare stands to what is used"),
        ("rules/src/buffs.rs", "beds"),
        ("rules/src/rarity/gives.rs", "what a tier counts for"),
        ("game/src/pages/sheet.rs", "the best held, used or not"),
        (
            "game/src/pages/tool_pick.rs",
            "the order of those to pick from",
        ),
    ];
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut folders = vec![crates.join("rules/src"), crates.join("game/src")];
    let (mut bad, mut seen) = (Vec::new(), BTreeSet::new());
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&crates).unwrap().to_string_lossy();
            let name = name.replace('\\', "/");
            let text = std::fs::read_to_string(&path).unwrap();
            let ways = ["rarity::rank", "tool_rank", "rarity::{rank", "gives::rank"];
            if !ways.iter().any(|way| text.contains(way)) {
                continue;
            }
            match KNOWN.iter().find(|(own, _)| name.starts_with(own)) {
                Some((own, _)) => _ = seen.insert(*own),
                None => bad.push(name),
            }
        }
    }
    assert!(
        bad.is_empty(),
        "which tool is used is `gear::best_tool`'s to say: {bad:?}"
    );
    assert!(seen.len() >= 4, "{seen:?}");
}

/// The farm's head has the tool of the plot picked: a scythe for ripe grain, what
/// the soil is worked with for an empty field.
#[test]
fn the_farms_head_goes_by_the_plot_picked() {
    let ctx = game();
    let content = &ctx.game.own;
    let Some(work) = rules::farm::work_of(content, false) else {
        return;
    };
    let sim = bare(content);
    let own = content.actions.get(work).tool.as_ref().map(|t| t.kind);
    assert_eq!(rules::farm::tool(&sim, work, Some(0)), own);
    let mut session = Session::new_game(content.clone(), 1);
    cheats::run(&mut session, cheats::FARM);
    let sim = session.sim;
    let plots = rules::farm::plots(content, &sim.world);
    let mut looked = 0;
    for (at, plot) in (0u8..).zip(plots.iter()) {
        let Some(grows) = &plot.grows else { continue };
        let crop = content.crops.get(grows.crop).tool;
        let action = rules::farm::work_of(content, plot.garden);
        let action = action.unwrap_or_else(|| panic!("no work"));
        looked += 1;
        let own = content.actions.get(action).tool.as_ref().map(|t| t.kind);
        let wants = rules::farm::wants(content, &sim.world, plot);
        let expected = match wants {
            Ok(Some(rules::farm::Do::Harvest)) => crop,
            Ok(Some(_)) => own,
            _ => crop.or(own),
        };
        assert_eq!(rules::farm::tool(&sim, action, Some(at)), expected);
    }
    assert!(looked > 0, "nothing grows");
}

/// One thing that takes over, however it is had.
struct Way {
    name: &'static str,
    /// What is done.
    does: Vec<Command>,
    /// Whether it takes time, so that it can be done away too.
    time: bool,
}

/// Does `way` in a copy of `sim`: all it says.
fn live(sim: &Sim, way: &Way) -> Vec<Event> {
    let mut sim = sim.clone();
    let mut all = Vec::new();
    for command in &way.does {
        let done = sim.apply(command);
        all.extend(done.unwrap_or_else(|why| panic!("{}: {why:?}", way.name)));
    }
    for _ in 0..if way.time { 240 } else { 0 } {
        let time = Command::Advance { steps: 600 };
        all.extend(sim.apply(&time).unwrap_or_else(|why| panic!("{why:?}")));
    }
    all
}

/// Every station, a lot of all that stacks, and one of each kind of tool but `item`'s.
fn stocked(content: &Arc<Content>, item: ItemId) -> Sim {
    let tool = |item: ItemId| content.items.get(item).tool.as_ref().map(|t| t.kind);
    let mut sim = bare(content);
    for id in content.projects.names.ids() {
        sim.world.projects.built.insert(id, Ql(500_000));
    }
    for (other, def) in content.items.iter() {
        if def.stack {
            sim.world.grant(content, other, 500, Ql(900_000));
        } else if def.tool.is_some() && tool(other) != tool(item) {
            sim.world.grant(content, other, 1, Ql(900_000));
        }
    }
    sim
}

/// Whether `item` is a tool some work takes.
fn is_tool(content: &Content, item: ItemId) -> bool {
    let all = roles(content, item);
    all.iter().any(|role| matches!(role, Role::Tool(_)))
}

/// A better tool made, and a spare upgraded past the one in use.
fn worked(content: &Arc<Content>) -> Vec<(Sim, Way)> {
    let mut all = Vec::new();
    let time = true;
    for (action, def) in content.actions.iter() {
        let [out] = &def.outputs[..] else { continue };
        if !is_tool(content, out.item) {
            continue;
        }
        let mut sim = stocked(content, out.item);
        let open = sim.plan(action, None).is_ok_and(|p| p.missing.is_empty());
        if open {
            sim.world.grant(content, out.item, 1, Ql(10_000));
            let does = vec![Command::Start {
                action,
                target: None,
                until: Until::Count(1),
            }];
            let name = "made";
            all.push((sim, Way { name, does, time }));
            break;
        }
    }
    let spare = content.items.iter().find_map(|(item, _)| {
        let action = rules::improve::action_for(content, item)?;
        let steps = rules::improve::profile(content, content.actions.get(action), item)?;
        (is_tool(content, item) && !steps.steps.is_empty()).then_some((item, action))
    });
    if let Some((item, action)) = spare {
        let mut sim = stocked(content, item);
        sim.world.grant(content, item, 1, Ql(110_000));
        sim.world.grant(content, item, 1, Ql(100_000));
        let does = vec![Command::Start {
            action,
            target: Some(newest(&sim)),
            until: Until::QlAtLeast(Ql(200_000)),
        }];
        let name = "upgraded";
        all.push((sim, Way { name, does, time }));
    }
    all
}

/// The first tool a shop sells that is better than a poor one.
fn bought(content: &Arc<Content>) -> Option<(Sim, Way)> {
    let offers = content.shops.iter().flat_map(|(shop, def)| {
        let all = (0u16..).zip(&def.offers);
        all.map(move |(n, offer)| (shop, n, offer))
    });
    for (shop, offer, def) in offers {
        let Give::Item { item, ql } = def.give else {
            continue;
        };
        if !is_tool(content, item) || ql <= Ql(10_000) {
            continue;
        }
        let mut sim = bare(content);
        sim.world.grant(content, item, 1, Ql(10_000));
        let count = 1;
        let buy = Command::Shop(ShopCmd::Buy { shop, offer, count });
        if sim.clone().apply(&buy).is_ok() {
            let (name, does, time) = ("bought", vec![buy], false);
            return Some((sim, Way { name, does, time }));
        }
    }
    None
}

/// A better tool as a gift, three at once, and a wish on a spare.
fn given(content: &Arc<Content>) -> Vec<(Sim, Way)> {
    let mut all = Vec::new();
    let time = false;
    let mut tools = content.items.iter().map(|(item, _)| item);
    let Some(item) = tools.find(|&item| is_tool(content, item)) else {
        return all;
    };
    let mut sim = bare(content);
    sim.world.grant(content, item, 1, Ql(200_000));
    for (name, count) in [("a gift", 1), ("three at once", 3)] {
        let ql = Ql(300_000);
        let does = vec![Command::Cheat(CheatCmd::Grant { item, count, ql })];
        all.push((sim.clone(), Way { name, does, time }));
    }
    if let Some((bone, _)) = content.items.find("wishbone") {
        sim.world.grant(content, item, 1, Ql(199_900));
        sim.world.grant(content, bone, 1, Ql(500_000));
        let does = vec![Command::Rare(RareCmd::Raise(newest(&sim)))];
        let name = "a wish";
        all.push((sim, Way { name, does, time }));
    }
    all
}

/// The report of `way` done in a copy of `sim` while away, in slices of `slice`.
fn away(sim: &Sim, way: &Way, slice: u32) -> (Sim, Box<AwayReport>) {
    let mut sim = sim.clone();
    for command in &way.does {
        assert!(sim.apply(command).is_ok(), "{}", way.name);
    }
    assert!(sim.apply(&Command::Away { seconds: 2_400 }).is_ok());
    loop {
        let more = sim.apply(&Command::CatchUp { steps: slice });
        let more = more.unwrap_or_else(|why| panic!("{}: {why:?}", way.name));
        for event in more {
            if let Event::AwayOver(report) = event {
                return (sim, report);
            }
        }
    }
}

/// One made, upgraded, bought, given or wished for that takes over is told of
/// once: a toast that leads to it, a line of the log, a row of the away report.
#[test]
fn one_that_takes_over_is_told_of_once_however_it_is_had() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let fmt = Fmt::of(&ctx);
    let mut worlds = worked(content);
    worlds.extend(bought(content));
    worlds.extend(given(content));
    assert!(worlds.len() >= 3, "{}", worlds.len());
    // With the private files, every way there is.
    assert!(
        content.crops.is_empty() || worlds.len() == 6,
        "{}",
        worlds.len()
    );
    for (sim, way) in worlds {
        let name = way.name;
        let events = live(&sim, &way);
        let news = told(&events);
        assert_eq!(news.len(), 1, "{name}: {news:?}");
        let Event::TookOver { role, from, to } = news[0] else {
            panic!("{name}");
        };
        assert!(from.what != to.what, "{name}");
        let mut shown = toasts::Toasts::default();
        shown.events(&events, false, &sim, &text, &fmt);
        let says = in_use::took_over(&sim, role, (from, to), &text, &fmt);
        let rows = shown.log_rows(&game::view::overlay::ToastKind::ALL, &text, &fmt);
        let rows = rows.iter().filter(|r| r.text.starts_with(&says[0]));
        assert_eq!(rows.count(), 1, "{name}");
        let all = shown.shown.iter().chain(&shown.waiting);
        let mine = all.filter(|t| matches!(t.part, toasts::Part::TookOver(_)));
        assert_eq!(mine.count(), 1, "{name}");
        // Away, all at once and in slices: the report has the same.
        for slice in [u32::MAX, 777].into_iter().filter(|_| way.time) {
            let (sim, report) = away(&sim, &way, slice);
            assert_eq!(report.took_over.len(), 1, "{name}");
            let row = report.took_over.get(role);
            let row = row.unwrap_or_else(|| panic!("{name}: {:?}", report.took_over));
            assert_eq!((row.0.what, row.1.what), (from.what, to.what), "{name}");
            let view = modal::away_view(&report, &sim, &text, &fmt);
            // check-text: not player text, a list's id
            let list = view.sections.iter().find(|s| s.id == "in_use");
            let list = list.unwrap_or_else(|| panic!("{name}: no list"));
            let lead = list.rows[0].lack.as_ref().and_then(|n| n.source.as_ref());
            assert!(lead.is_some(), "{name}");
        }
    }
}

/// Whatever comes out of the caskets, the camps' chests and the shops, each kind
/// of tool, bow, bed and home thing that is another one after than before is told
/// of, once.
#[test]
fn what_comes_out_of_a_casket_is_told_of_when_it_takes_over() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut opened = 0;
    let mut news = 0;
    for (casket, _) in content.caskets.iter() {
        for seed in 1..12 {
            let mut sim = bare(content);
            sim.world.rng = Sim::new(content.clone(), seed).world.rng;
            // One of all that has a role, poor.
            for (item, def) in content.items.iter() {
                if !def.stack && !roles(content, item).is_empty() {
                    sim.world.grant(content, item, 1, Ql(10_000));
                }
            }
            sim.world.veins.caskets.held.insert(casket, 1);
            // The first command counts those alike.
            let kept_up = Command::Setting(SettingCmd::Upkeep(true));
            let _ = sim.apply(&kept_up);
            let before = sim.clone();
            let open = Command::Bank(BankCmd::Open(casket));
            let events = sim.apply(&open).unwrap_or_else(|why| panic!("{why:?}"));
            opened += 1;
            let (was, is) = (InUse::of(&before), InUse::of(&sim));
            // Everything new that is in use took the place of a poor one.
            let took = |id: InstanceId, item: ItemId| {
                let what = Holding::Instance(id);
                let own = roles(content, item);
                own.iter().any(|role| {
                    let (was, is) = (was.filling(role), is.filling(role));
                    is.contains(&what) && was.iter().any(|old| !is.contains(old))
                })
            };
            let had = &before.world.bank.instances;
            let all = sim.world.bank.instances.entries();
            let new = all.filter(|&(id, _, n)| n > had.count(id));
            let wanted = new.filter(|(id, held, _)| took(*id, held.item)).count();
            assert_eq!(told(&events).len(), wanted, "{casket:?}, seed {seed}");
            news += wanted;
        }
    }
    assert!(opened == 0 || news > 0, "no casket had anything better");
}

/// Nothing is said of the first of its kind, of a poorer one, of the one in use
/// that gets better, nor of a sale.
#[test]
fn no_news_is_said_when_nothing_takes_over() {
    let ctx = game();
    let content = &dear(&ctx.game.own);
    let mut tools = content.items.iter();
    let Some((item, _)) = tools.find(|(_, d)| d.tool.is_some() && d.improve.is_some()) else {
        panic!("no tool");
    };
    let mut sim = bare(content);
    assert!(told(&grant(&mut sim, item, 20)).is_empty(), "the first");
    let first = the(&sim, item, 20);
    assert!(told(&grant(&mut sim, item, 10)).is_empty(), "a poorer one");
    assert!(told(&grant(&mut sim, item, 20)).is_empty(), "one as good");
    let news = grant(&mut sim, item, 30);
    assert_eq!(told(&news).len(), 1, "a better one");
    let better = Holding::Instance(the(&sim, item, 30));
    // The one in use gets better, and rarer.
    let rarer = CheatCmd::Stock {
        item,
        rarity: Rarity::Common,
        count: 1,
        ql: Ql(10_000),
        best: Ql(10_000),
    };
    let events = sim.apply(&Command::Cheat(rarer)).unwrap_or_default();
    assert!(told(&events).is_empty(), "a poor one with a past");
    let sale = BankCmd::Sell {
        what: better,
        count: 1,
    };
    let events = sim.apply(&Command::Bank(sale));
    let events = events.unwrap_or_else(|why| panic!("{why:?}"));
    assert!(told(&events).is_empty(), "the one in use is sold");
    assert!(InUse::of(&sim).uses(Holding::Instance(first)));
}

/// Nor by time alone: the one in use wears below a spare nearly as good and is
/// kept up, over and over, and is upgraded in use.
#[test]
fn no_news_is_said_of_wear_repair_or_upgrades_in_use() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut worked = 0;
    for (item, def) in content.items.iter() {
        if worked >= 12 {
            // cut: a dozen works tell as much as all.
            break;
        }
        let Some(tool) = def.tool.as_ref().filter(|_| def.improve.is_some()) else {
            continue;
        };
        let mut sim = stocked(content, item);
        sim.world.grant(content, item, 1, Ql(300_000));
        let used = newest(&sim);
        sim.world.grant(content, item, 1, Ql(299_900));
        let does = content.actions.iter().find(|(action, def)| {
            let own = def.tool.as_ref().is_some_and(|t| t.kind == tool.kind);
            let plain = matches!(def.kind, ActionKind::Gather | ActionKind::Make);
            let open = || sim.plan(*action, None).is_ok_and(|p| p.missing.is_empty());
            // What it makes is nothing that could take over.
            own && plain
                && def
                    .outputs
                    .iter()
                    .all(|o| roles(content, o.item).is_empty())
                && open()
        });
        let upgrade = rules::improve::action_for(content, item);
        let work = does.map(|(action, _)| (action, None));
        let upgrade = upgrade.map(|action| (action, Some(used)));
        for (action, target) in work.into_iter().chain(upgrade) {
            let mut sim = sim.clone();
            let start = Command::Start {
                action,
                target,
                until: Until::Forever,
            };
            if sim.apply(&start).is_err() {
                continue;
            }
            // Its number changes once it is used.
            let held = |sim: &Sim| -> Vec<_> {
                let held = sim.world.bank.instances.of(item);
                held.map(|(_, held)| held.clone()).collect()
            };
            let before = held(&sim);
            for _ in 0..12 {
                let steps = u32::try_from(Steps::secs(3_600).0).unwrap_or(u32::MAX);
                let events = sim.apply(&Command::Advance { steps });
                let events = events.unwrap_or_else(|why| panic!("{why:?}"));
                assert!(told(&events).is_empty(), "{}: {:?}", def.id, told(&events));
            }
            worked += usize::from(held(&sim) != before);
        }
    }
    assert!(worked > 0, "nothing was worn or upgraded");
}

/// A click on what is in use shows it: the row or the slot that tells of it, else
/// its slot in the bank.
#[test]
fn a_click_on_what_is_in_use_shows_that_very_thing() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let fmt = Fmt::of(&ctx);
    for (id, (_, item)) in kinds(content) {
        let mut sim = bare(content);
        // One of everything else besides, so that rows are many.
        for (_, other) in kinds(content).into_values() {
            sim.world.grant(content, other, 1, Ql(100_000));
        }
        grant(&mut sim, item, 70);
        if content.items.get(item).stack {
            continue;
        }
        let one = the(&sim, item, 70);
        let what = Holding::Instance(one);
        let need = in_use::named(&sim, what, &text, &fmt);
        let need = need.unwrap_or_else(|| panic!("{id}: no link"));
        let go = pages::need::go(&sim, need.hit);
        assert_eq!(go, Some(Intent::Thing(what)), "{id}");
        let (page, row) = in_use::way(&sim, what);
        assert_eq!(need.source.map(|p| p.page), Some(page.id().to_owned()));
        let Some(row) = row else {
            assert!(matches!(page, PageRef::Bank | PageRef::Pantry), "{id}");
            continue;
        };
        let mut ui = UiState::on(page.clone());
        ui.selection.insert(page, row);
        let name = in_use::named(&sim, what, &text, &fmt).map(|n| (n.name, n.count));
        let shown = match page_view(&ui.page, &text, &sim, &ui) {
            PageView::Sheet(view) => {
                let held = view.detail.and_then(|d| d.held);
                assert_eq!(held.as_ref().and_then(|h| h.instance), Some(one), "{id}");
                held.map(|h| (h.name, h.ql))
            }
            PageView::Kit(view) => {
                let held = view.detail.and_then(|d| d.held);
                assert_eq!(held.as_ref().and_then(|h| h.instance), Some(one), "{id}");
                held.map(|h| (h.name, h.ql))
            }
            PageView::Gear(view) => {
                let slot = view.slots.into_iter().find(|s| s.picked);
                slot.and_then(|s| s.worn).map(|(name, ql, _)| (name, ql))
            }
            other => panic!("{id}: {other:?}"),
        };
        assert_eq!(shown, name, "{id}");
    }
}

/// Numbers from 0 up to one given, the same ones after the same `seed`.
fn any(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |most| {
        // splitmix64.
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut n = seed;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        usize::try_from((n ^ (n >> 31)) % most as u64).unwrap_or(0)
    }
}

/// A bank of any things, some many times, some worn, locked or rare, with any picks.
fn any_bank(content: &Arc<Content>, seed: u64) -> Sim {
    let mut any = any(seed);
    let mut sim = bare(content);
    let single = content.items.iter().filter(|(_, d)| !d.stack);
    let single: Vec<ItemId> = single.map(|(item, _)| item).collect();
    // A third of them, so that some have none that is used in their place.
    let some: Vec<ItemId> = (0..single.len() / 3)
        .map(|_| single[any(single.len())])
        .collect();
    let rarities = [
        Rarity::Common,
        Rarity::Common,
        Rarity::Rare,
        Rarity::Fantastic,
    ];
    for _ in 0..400 {
        let ql = Ql(u32::try_from(any(10_001)).unwrap_or(0) * Ql::HUNDREDTH);
        let worn = any(5) == 0;
        let stock = CheatCmd::Stock {
            item: some[any(some.len())],
            rarity: rarities[any(rarities.len())],
            count: [1, 1, 3][any(3)],
            ql,
            best: if worn { Ql::MAX } else { ql },
        };
        let _ = sim.apply(&Command::Cheat(stock));
    }
    let held: Vec<InstanceId> = sim.world.bank.instances.entries().map(|e| e.0).collect();
    for _ in 0..12 {
        let id = held[any(held.len())];
        let what = Holding::Instance(id);
        let _ = sim.apply(&match any(3) {
            0 => Command::Bank(BankCmd::Lock { what, on: true }),
            _ => Command::Gear(GearCmd::Wear(id)),
        });
    }
    let kinds: Vec<ToolKind> = content.uses.tools.keys().copied().collect();
    for _ in 0..12 {
        let kind = kinds[any(kinds.len())];
        let items = &content.uses.tools[&kind];
        let skills = works(content, &Role::Tool(kind));
        let skill = (!skills.is_empty() && any(3) > 0).then(|| skills[any(skills.len())]);
        let pick = Some(ToolPick::Item(items[any(items.len())]));
        let _ = sim.apply(&Command::Setting(SettingCmd::Tool { kind, skill, pick }));
    }
    sim
}

/// The tool of `kind` that `work` uses, by a walk over everything there is.
fn walked(sim: &Sim, kind: ToolKind, work: Work) -> Option<Holding> {
    let content = &sim.content;
    let skill = match work {
        Work::All => None,
        Work::Of(skill) => Some(skill),
        Work::At(action) => Some(content.actions.get(action).skill),
    };
    let picked = sim.world.settings.tools.item(kind, skill);
    let best = |is: &dyn Fn(ItemId) -> bool| {
        let all = sim.world.bank.instances.entries();
        let all = all.filter(|(_, i, _)| {
            let tool = content.items.get(i.item).tool.as_ref();
            tool.is_some_and(|t| t.kind == kind) && is(i.item)
        });
        let rank = |i| gear::tool_rank(content, i, work);
        let all = all.map(|(id, i, _)| (id, i));
        let first = all.min_by(|a, b| rank(b.1).cmp(&rank(a.1)).then_with(|| turn(a, b)));
        first.map(|(id, _)| Holding::Instance(id))
    };
    best(&|item| Some(item) == picked).or_else(|| best(&|_| true))
}

/// What is in use is worked out for a whole bank at once, and says the same as a walk
/// over the bank for each question, and as each thing asked about alone.
#[test]
fn what_is_in_use_is_as_a_walk_over_the_bank_finds_it() {
    let ctx = game();
    let content = &ctx.game.own;
    let (mut own, mut used) = (0, 0);
    for (item, _) in content.items.iter() {
        assert_eq!(
            content.uses.roles[usize::from(item.0)],
            roles(content, item)
        );
    }
    for seed in 0..12 {
        let sim = any_bank(content, seed);
        let all = InUse::of(&sim);
        for (&kind, skills) in &content.uses.tool_skills {
            assert_eq!(*skills, works(content, &Role::Tool(kind)));
            let one = walked(&sim, kind, Work::All);
            assert_eq!(*all.filling(&Role::Tool(kind)), Vec::from_iter(one));
            for &skill in skills {
                let pieces = gear::sampled(content, kind, Work::Of(skill)).into_iter();
                let mut wanted = Vec::new();
                for work in std::iter::once(Work::Of(skill)).chain(pieces.map(Work::At)) {
                    let one = walked(&sim, kind, work);
                    wanted.extend(one.filter(|one| !wanted.contains(one)));
                }
                assert_eq!(*all.filling(&Role::ToolFor(kind, skill)), wanted);
                own += usize::from(Vec::from_iter(one) != wanted);
            }
        }
        for (id, _, count) in sim.world.bank.instances.entries() {
            let what = Holding::Instance(id);
            let alone = InUse::of(&sim);
            assert_eq!(all.about(what), alone.about(what), "seed {seed}, {id:?}");
            assert_eq!(all.uses(what), !alone.about(what).used.is_empty());
            // Only chests count together.
            let taken = alone.taken(what);
            assert_eq!(taken > 0, all.uses(what));
            assert!(taken <= count.max(1), "{taken} of {count}");
            used += u32::from(taken > 0);
        }
    }
    assert!(
        (own > 5 && used > 100) || !game::has_private_files(),
        "{own} {used}"
    );
}

/// What a tray says it sells for, or in bundles, is what a walk over it finds and what
/// is paid.
#[test]
fn a_tray_sells_as_a_walk_over_it_finds() {
    let ctx = game();
    let content = &ctx.game.own;
    let (mut sold, mut bundled) = (0, 0);
    for seed in 0..12 {
        let sim = any_bank(content, seed);
        let in_use = InUse::of(&sim);
        let kinds: Vec<_> = sim.world.bank.instances.copies().map(|(k, _)| k).collect();
        for (item, rarity) in kinds {
            let key = StackKey {
                rarity,
                ..StackKey::common(item)
            };
            for pick in [Pick::Worst, Pick::Best, Pick::Only(Ql(500_000).band())] {
                let there = sim.world.bank.instances.of_with(item);
                let there = there.filter(|(id, i, _)| id.0 >= FIRST_COPY && i.rarity == rarity);
                let there = there.filter(|(_, i, _)| match pick {
                    Pick::Only(band) => i.ql.band() == band,
                    _ => true,
                });
                let (mut dear, mut cheap) = (0, 0);
                for (id, i, n) in there {
                    let worn = bank_cmd::in_use(&sim.world, id);
                    let free = n - in_use.taken(Holding::Instance(id)).max(worn.into()).min(n);
                    let loose = trade::cheap(content, (item, rarity), i.ql);
                    *(if loose { &mut cheap } else { &mut dear }) += free;
                }
                let sale = bank_cmd::sale_of(&sim, key, pick, u64::MAX);
                assert_eq!(
                    (sale.count, bank_cmd::loose_of(&sim, key, pick)),
                    (dear, cheap)
                );
                let paid = |cmds: &[BankCmd]| {
                    let mut sim = sim.clone();
                    for cmd in cmds {
                        let done = sim.apply(&Command::Bank(cmd.clone()));
                        done.unwrap_or_else(|why| panic!("{cmd:?}: {why:?}"));
                    }
                    Coins(sim.world.coins.0 - 1_000_000_000)
                };
                if dear > 0 {
                    let count = u64::MAX;
                    assert_eq!(paid(&[BankCmd::SellOf { key, pick, count }]), sale.pays);
                    sold += 1;
                }
                let offer = bundle::offer_of(&sim, Holding::Stack(key), pick);
                let Some(offer) = offer.filter(|offer| offer.most() > 0) else {
                    continue;
                };
                assert_eq!(offer.loose, cheap);
                for count in [1, offer.most()] {
                    let make = BankCmd::BundleOf { key, pick, count };
                    let sell = BankCmd::SellBundles { key, count };
                    assert_eq!(paid(&[make, sell]), offer.pays(&sim, count));
                }
                bundled += 1;
            }
        }
    }
    assert!(sold > 50 && bundled > 5, "{sold} {bundled}");
}

/// Selling a whole tray leaves only what sells in bundles and the one in use.
#[test]
fn a_tray_sold_keeps_only_what_is_too_cheap_and_the_one_in_use() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut sim = bare(content);
    let item = content.items.names.get("hatchet");
    let item = item.unwrap_or_else(|| panic!("no hatchet"));
    for n in 0..10_000 {
        sim.world.grant(content, item, 1, Ql(n * Ql::HUNDREDTH));
    }
    let _ = sim.apply(&Command::Advance { steps: 1 });
    let key = StackKey::common(item);
    let cheap = bank_cmd::loose_of(&sim, key, Pick::Worst);
    let sell = BankCmd::SellOf {
        key,
        pick: Pick::Worst,
        count: u64::MAX,
    };
    let done = sim.apply(&Command::Bank(sell));
    assert!(done.is_ok(), "{done:?}");
    let left = sim.world.bank.instances.of_with(item);
    let (loose, dear): (Vec<_>, Vec<_>) =
        left.partition(|(_, i, _)| trade::cheap(content, (item, i.rarity), i.ql));
    assert_eq!(loose.iter().map(|l| l.2).sum::<u64>(), cheap);
    assert!((1..10_000).contains(&cheap), "{cheap}");
    let [(id, best, 1)] = dear[..] else {
        panic!("{dear:?}");
    };
    assert_eq!(best.ql, Ql(9_999 * Ql::HUNDREDTH));
    assert!(InUse::of(&sim).uses(Holding::Instance(id)));
}

/// What came in is found without going through what nothing happened to.
#[test]
fn what_came_in_is_found_as_a_walk_finds_it() {
    let ctx = game();
    let content = &ctx.game.own;
    for seed in 0..6 {
        let before = any_bank(content, seed);
        let mut sim = before.clone();
        let mut any = any(seed + 100);
        let kinds: Vec<_> = before
            .world
            .bank
            .instances
            .copies()
            .map(|(k, _)| k)
            .collect();
        for _ in 0..20 {
            let (item, _) = kinds[any(kinds.len())];
            let ql = u32::try_from(any(10_001)).unwrap_or(0) * Ql::HUNDREDTH;
            sim.world.grant(content, item, 1, Ql(ql));
        }
        let _ = sim.apply(&Command::Advance { steps: 1 });
        let (was, is) = (&before.world.bank.instances, &sim.world.bank.instances);
        let walk = is
            .entries()
            .filter(|(id, ..)| id.0 < FIRST_COPY || was.get(id).is_none());
        let walk: Vec<InstanceId> = walk.map(|(id, ..)| id).collect();
        assert_eq!(is.since(was).map(|(id, _)| id).collect::<Vec<_>>(), walk);
        assert!(walk.iter().any(|id| id.0 >= FIRST_COPY));
        assert_eq!(is.since(is).filter(|(id, _)| id.0 >= FIRST_COPY).count(), 0);
    }
}
