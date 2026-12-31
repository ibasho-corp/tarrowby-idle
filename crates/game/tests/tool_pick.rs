//! The player picks which tool is used (tickets 0667 and 0668): the window that
//! lists the tools held, the Tools page's list, and the line that says what a
//! metal gives wherever a tool is seen. The kinds, the tools, the skills and the
//! recipes are walked, not listed.

use std::collections::BTreeSet;
use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::bank::{self, BankLayout, Do};
use game::pages::kit_list::{self, KitView};
use game::pages::need::{self, Want};
use game::pages::tool_pick::{self, ToolOpen};
use game::pages::{self, gear_facts, in_use};
use game::shell::intent::{Intent, ModalOpen, PageRef, page_view};
use game::shell::layout::Head;
use game::shell::state::UiState;
use game::shell::toasts::Toasts;
use game::shell::{Shell, guide, modal};
use game::skin::widget;
use game::text::Text;
use game::view::PageView;
use game::view::overlay::{AllowView, ModalBody, ModalView};
use rules::content::kinds::item::ItemDef;
use rules::content::kinds::page::PageLayout;
use rules::gear::{self, Work, best_tool, metal};
use rules::ids::{SkillId, ToolKind};
use rules::in_use::{Role, Thing, works};
use rules::settings::SettingCmd;
use rules::{Command, Content, Event, Holding, InstanceId, ItemId, Pts, Ql, Sim};
use shuyi::core::TurnRules;
use shuyi::prelude::{Ctx, Rect};
use shuyi::ui::frame::{Hit, WidgetKey};
use shuyi::ui::input::PointerInput;

fn game() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// A world with every skill at 100 and nothing in its bank.
fn bare(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(100));
    sim.world.bank.instances.clear();
    sim.world.bank.stacks.clear();
    sim.world.equipped.clear();
    sim.world.bank.slots = 5_000;
    sim
}

/// Counts the tools in `sim` that are plain, as each command does: their numbers change.
fn settled(mut sim: Sim) -> Sim {
    let counted = sim.apply(&Command::Advance { steps: 0 });
    counted.unwrap_or_else(|e| panic!("{e:?}"));
    sim
}

/// One `item` of quality `ql` comes in.
fn grant(sim: &mut Sim, item: ItemId, ql: u32) -> InstanceId {
    let content = sim.content.clone();
    sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
    let last = sim.world.bank.instances.own().keys().next_back();
    *last.unwrap_or_else(|| panic!("nothing there"))
}

/// The tools of `kind` there are.
fn tools(content: &Content, kind: ToolKind) -> Vec<(ItemId, &ItemDef)> {
    let of = |d: &ItemDef| d.tool.as_ref().is_some_and(|t| t.kind == kind);
    content.items.iter().filter(|(_, d)| of(d)).collect()
}

/// One of every tool, no two of a kind of the same quality.
fn all_held(content: &Arc<Content>) -> Sim {
    let mut sim = bare(content);
    for kind in content.tool_kinds.ids() {
        for (n, (item, _)) in (0..).zip(tools(content, kind)) {
            grant(&mut sim, item, 20 + n * 7 % 60);
        }
    }
    settled(sim)
}

fn window(ctx: &Ctx<Data>, sim: &Sim, open: ToolOpen) -> (ModalView, AllowView) {
    let text = Text::over(ctx, &sim.content.text);
    let view = modal::build(&ModalOpen::Tool(open), sim, &text, &Fmt::of(ctx));
    let ModalBody::Allow(list) = view.body.clone() else {
        panic!("another window");
    };
    (view, list)
}

/// The Tools page's list, with row `row` picked.
fn kit(ctx: &Ctx<Data>, sim: &Sim, row: usize) -> KitView {
    let mut pages = sim.content.pages.iter().map(|(_, page)| page);
    let page = pages.find(|p| p.layout == PageLayout::Kit);
    let page = page.unwrap_or_else(|| panic!("no page lists the tools"));
    let page = PageRef::Page(page.id.clone());
    let mut ui = UiState::on(page.clone());
    ui.selection
        .insert(page, u16::try_from(row).unwrap_or_else(|e| panic!("{e}")));
    let text = Text::over(ctx, &sim.content.text);
    match page_view(&ui.page, &text, sim, &ui) {
        PageView::Kit(view) => *view,
        other => panic!("{other:?}"),
    }
}

fn click(widget: WidgetKey, item: usize) -> PointerInput {
    let hit = Hit::new(
        Rect::new(0, 0, 1, 1),
        widget,
        u32::try_from(item).unwrap_or_else(|e| panic!("{e}")),
    );
    let mut pointer = PointerInput::at(0, 0);
    pointer.over = Some(hit);
    pointer.clicked = Some(hit);
    pointer
}

/// What a click on row `n` of the window `view` does.
fn row_click(view: &ModalView, n: usize) -> Vec<Intent> {
    let row = usize::try_from(modal::hit::ROW).unwrap_or_else(|e| panic!("{e}")) + n;
    let mut ui = UiState::on(PageRef::Bank);
    let click = click(widget::MODAL, row);
    modal::pointer(view, &mut ui, &click)
}

/// Each window lists every tool held of its kind, the one in use marked; one click
/// on a row picks it, for the work the window is for, and no other; and the first
/// row gives the choice back.
#[test]
fn one_click_picks_any_tool_held_and_one_gives_the_choice_back() {
    let ctx = game();
    let content = &ctx.game.own;
    let base = all_held(content);
    let mut picked = 0;
    for kind in content.tool_kinds.ids() {
        let skills = works(content, &Role::Tool(kind));
        let all = tools(content, kind);
        if skills.is_empty() || all.len() < 2 {
            continue;
        }
        for skill in std::iter::once(None).chain(skills.iter().copied().map(Some)) {
            let open = ToolOpen {
                kind,
                skill,
                own: skill.is_some(),
                at: None,
            };
            let (view, list) = window(&ctx, &base, open);
            assert_eq!(list.rows.len(), all.len() + 1, "{}: {list:#?}", view.title);
            assert_eq!(list.rows.iter().filter(|r| r.used).count(), 1);
            assert!(list.rows[0].switch.lit, "the game picks at first");
            let best = best_tool(content, &base.world, &base.world.bank, (kind, skill));
            for n in 1..list.rows.len() {
                let mut sim = base.clone();
                let does = row_click(&view, n);
                let [Intent::Run(pick @ Command::Setting(SettingCmd::Tool { .. }))] = &does[..]
                else {
                    panic!("a click on a row does {does:?}");
                };
                sim.apply(pick).unwrap();
                let now = |skill| best_tool(content, &sim.world, &sim.world.bank, (kind, skill));
                let (used, _) = now(skill).unwrap();
                let (after, rows) = window(&ctx, &sim, open);
                assert!(rows.rows[n].used && rows.rows[n].switch.lit, "{n}");
                assert_eq!(rows.rows.iter().filter(|r| r.switch.lit).count(), 1);
                let name = in_use::named(
                    &sim,
                    Holding::Instance(used),
                    &Text::over(&ctx, &content.text),
                    &Fmt::of(&ctx),
                );
                assert_eq!(name.unwrap().name, rows.rows[n].name);
                // No other skill's work has it, but where it is for all.
                for &other in skills.iter().filter(|&&s| Some(s) != skill) {
                    let had =
                        best_tool(content, &base.world, &base.world.bank, (kind, Some(other)));
                    let has = now(Some(other));
                    let want = if skill.is_none() { now(None) } else { had };
                    assert_eq!(has, want);
                }
                let [Intent::Run(back)] = &row_click(&after, 0)[..] else {
                    panic!("no way back");
                };
                sim.apply(back).unwrap();
                assert!(sim.world.settings.tools.is_empty(), "back to the best");
                let now = best_tool(content, &sim.world, &sim.world.bank, (kind, skill));
                assert_eq!(now, best);
                picked += 1;
            }
        }
    }
    assert!(picked > 0);
}

/// On top of the window stand two buttons, whose work a pick is for: the skill's it
/// was opened from, and all, which names the skills. From a skill's page it is for
/// the skill, if others use the tool too; from the Tools page's first row and the
/// bank for all. The other button turns it over, and a pick holds for the one lit.
#[test]
fn two_buttons_on_top_say_whose_work_a_pick_is_for() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let sim = all_held(content);
    let press = |view: &ModalView, n: usize| {
        let hit = usize::try_from(modal::hit::SCOPE).unwrap() + n;
        modal::pointer(
            view,
            &mut UiState::on(PageRef::Bank),
            &click(widget::MODAL, hit),
        )
    };
    let shown = |list: &AllowView| -> Vec<bool> { list.scopes.iter().map(|b| b.lit).collect() };
    let name = |s: SkillId| text.get(&format!("skill.{}", content.skills.get(s).id));
    let (mut both, mut many) = (0, 0);
    for &(kind, skill) in content.tool_work.keys() {
        let skills = works(content, &Role::Tool(kind));
        let Some(Intent::Modal(ModalOpen::Tool(open))) =
            need::go(&sim, Want::Pick(kind, skill, 0).hit())
        else {
            panic!("no window");
        };
        let (view, list) = window(&ctx, &sim, open);
        let all = &list.scopes.last().unwrap().label;
        assert!(all.contains(&name(skills[0])), "{all}");
        if skills.len() < 2 {
            assert_eq!(shown(&list), [true], "{all}");
            continue;
        }
        assert_eq!(shown(&list), [true, false], "{all}");
        assert!(list.scopes[0].label.contains(&name(skill)));
        let [Intent::Modal(ModalOpen::Tool(other))] = press(&view, 1)[..] else {
            panic!("nothing on the other button");
        };
        let (view, list) = window(&ctx, &sim, other);
        assert_eq!(shown(&list), [false, true]);
        for (view, own) in [(&view, None), (&window(&ctx, &sim, open).0, Some(skill))] {
            let does = row_click(view, 1);
            let [Intent::Run(Command::Setting(SettingCmd::Tool { skill, .. }))] = does[..] else {
                panic!("{does:?}");
            };
            assert_eq!(skill, own);
        }
        let [Intent::Modal(ModalOpen::Tool(back))] = press(&view, 0)[..] else {
            panic!("no way back");
        };
        assert_eq!(back, open);
        // cut: it says how many more.
        many += u32::from(skills.len() > 2 && all.contains(" more"));
        both += 1;
    }
    assert!(both > 0);
    let there = content.items.find("hatchet_steel").is_some();
    assert!(!there || many > 0);
}

/// "Use for all work" in the bank picks with one click while no skill has a pick of
/// its own. With one it opens the window for all work, which says whose it changes.
#[test]
fn the_banks_button_warns_before_it_clears_a_skills_own_pick() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
    let mut looked = 0;
    for &(kind, skill) in content.tool_work.keys() {
        let all = tools(content, kind);
        let mut sim = bare(content);
        for (n, &(item, _)) in (0..).zip(&all) {
            grant(&mut sim, item, 20 + n * 7 % 60);
        }
        let mut sim = settled(sim);
        let other = sim.world.bank.instances.entries().find_map(|(id, i, _)| {
            tool_pick::other(&sim, Holding::Instance(id)).map(|_| (id, i.item))
        });
        let Some((id, item)) = other else {
            continue;
        };
        let press = |sim: &Sim| {
            let mut ui = UiState::on(PageRef::Bank);
            let view = bank::build(sim, &ui, &text, &Fmt::of(&ctx), &layout);
            let mut slots = view.slots.iter();
            let slot = slots.find(|s| s.holding == Holding::Instance(id)).unwrap();
            // Of a tray the item and rarity are picked, not a number.
            ui.room_mut().picked = Some(slot.id().holding);
            let slot = bank::build(sim, &ui, &text, &Fmt::of(&ctx), &layout).picked;
            let slot = slot.unwrap();
            assert_eq!(slot.holding, Holding::Instance(id));
            assert!(slot.does.contains(&Do::Pick), "{slot:?}");
            slot.pick.unwrap()
        };
        let pick = |skill| SettingCmd::Tool {
            kind,
            skill,
            pick: Some(gear::ToolPick::Item(item)),
        };
        assert_eq!(press(&sim), Intent::Run(Command::Setting(pick(None))));
        sim.apply(&Command::Setting(pick(Some(skill)))).unwrap();
        let Intent::Modal(ModalOpen::Tool(open)) = press(&sim) else {
            panic!("it says nothing");
        };
        assert!(!open.own);
        let (_, list) = window(&ctx, &sim, open);
        let warn = list.warn.unwrap();
        let name = text.get(&format!("skill.{}", content.skills.get(skill).id));
        assert!(warn.contains(&name), "{warn}");
        looked += 1;
    }
    assert!(looked > 0);
}

/// A pick with none of its item left says so, with the way to get one, and work
/// goes on with the best there is.
#[test]
fn a_pick_that_is_gone_says_so() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut looked = 0;
    for kind in content.tool_kinds.ids() {
        let all = tools(content, kind);
        let [(good, _), (poor, _), ..] = all[..] else {
            continue;
        };
        if works(content, &Role::Tool(kind)).is_empty() {
            continue;
        }
        let mut sim = bare(content);
        grant(&mut sim, good, 50);
        grant(&mut sim, poor, 10);
        let pick = SettingCmd::Tool {
            kind,
            skill: None,
            pick: Some(gear::ToolPick::Item(poor)),
        };
        sim.apply(&Command::Setting(pick)).unwrap();
        let gone = sim.world.bank.instances.of(poor).next().unwrap().0;
        sim.world.bank.instances.remove(&gone);
        let open = ToolOpen {
            kind,
            skill: None,
            own: false,
            at: None,
        };
        let (_, list) = window(&ctx, &sim, open);
        let row = list.rows.last().unwrap();
        let none = Text::over(&ctx, &content.text).get("allow.none_held");
        assert!(row.switch.lit && !row.used, "{row:?}");
        assert!(row.need.full.contains(&none), "{row:?}");
        let used: Vec<_> = list.rows.iter().filter(|r| r.used).collect();
        assert_eq!(used.len(), 1, "the best goes on");
        looked += 1;
    }
    assert!(looked > 0);
}

/// With one tool of each kind there is nothing to pick: heads lead where they led,
/// and neither the bank nor the Tools page offers a choice.
#[test]
fn a_player_with_one_tool_of_a_kind_sees_no_choice() {
    let ctx = game();
    let content = &ctx.game.own;
    let sim = Sim::new(content.clone(), 1);
    let text = Text::over(&ctx, &content.text);
    let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
    for (id, held, _) in sim.world.bank.instances.entries() {
        assert_eq!(tool_pick::other(&sim, Holding::Instance(id)), None);
        let mut ui = UiState::on(PageRef::Bank);
        ui.room_mut().picked = Some(Holding::Instance(id));
        let view = bank::build(&sim, &ui, &text, &Fmt::of(&ctx), &layout);
        let slot = view.slots.iter().find(|s| s.item_id == held.item).unwrap();
        assert!(!slot.does.contains(&Do::Pick), "{slot:?}");
    }
    let rows = kit(&ctx, &sim, 0).rows.len();
    for row in 0..rows {
        let detail = kit(&ctx, &sim, row).detail.unwrap();
        assert!(detail.works.is_empty(), "{detail:?}");
    }
    for (_, page) in content.pages.iter() {
        for tab in 0..page.tabs.len().max(1) {
            let mut ui = UiState::on(PageRef::Page(page.id.clone()));
            ui.tabs.insert(ui.page.clone(), u8::try_from(tab).unwrap());
            let view = page_view(&ui.page, &text, &sim, &ui);
            let head = in_use::tool(&sim, &ui, &view, &text, &Fmt::of(&ctx));
            let want = head.and_then(|h| Want::from_hit(h.need.hit));
            assert!(
                !matches!(want, Some(Want::Pick(..))),
                "{}: {want:?}",
                page.id
            );
        }
    }
}

/// The Tools page has a row for each kind of tool some work takes: one held with
/// its quality, one whose work is closed with a padlock and what opens it; and each
/// work beside the one told of opens the window that picks for it.
#[test]
fn the_tools_page_has_every_kind_and_opens_the_window_for_each_work() {
    let ctx = game();
    let content = &ctx.game.own;
    let used: BTreeSet<&str> = content
        .tool_kinds
        .ids()
        .filter(|&kind| !works(content, &Role::Tool(kind)).is_empty())
        .filter(|&kind| !tools(content, kind).is_empty())
        .map(|kind| content.tool_kinds.name(kind))
        .collect();
    let new = Sim::new(content.clone(), 1);
    let view = kit(&ctx, &new, 0);
    let rows: BTreeSet<&str> = view.rows.iter().map(|r| r.id.as_str()).collect();
    if game::has_private_files() {
        assert_eq!(rows, used);
    } else {
        // A kind whose tools are in the private files has its row.
        assert!(rows.is_superset(&used), "{rows:?} {used:?}");
    }
    assert_eq!(view.rows.len(), rows.len());
    for row in &view.rows {
        assert!(!row.locked || row.ql.is_none(), "{row:?}");
        assert!(row.ql.is_some() || !row.line.is_empty(), "{row:?}");
        assert!(
            !row.locked || row.line.contains(' '),
            "no word of what opens it: {row:?}"
        );
    }
    let sim = all_held(content);
    let (mut opened, count) = (0, kit(&ctx, &sim, 0).rows.len());
    for n in 0..count {
        let view = kit(&ctx, &sim, n);
        let detail = view.detail.as_ref().unwrap();
        let kind = content.tool_kinds.get(&view.rows[n].id).unwrap();
        let skills = works(content, &Role::Tool(kind)).len();
        let choice = tools(content, kind).len() > 1;
        let want = match (choice, skills) {
            (false, _) => 0,
            (true, 1) => 1,
            (true, all) => all + 1,
        };
        assert_eq!(detail.works.len(), want, "{}", detail.name);
        for (at, work) in detail.works.iter().enumerate() {
            let does = kit_list::input(&view, &click(widget::BUTTON, at));
            let [Intent::Modal(ModalOpen::Tool(open))] = &does[..] else {
                panic!("{does:?}");
            };
            assert_eq!(
                (open.kind, open.skill.is_some()),
                (kind, at > 0),
                "{work:?}"
            );
            opened += 1;
        }
    }
    assert!(opened > 0);
}

/// The list begins with a tool of everyday work: one that only upgrades (a flat
/// iron) comes after all that are held and do more.
#[test]
fn a_tool_that_only_upgrades_comes_last_of_those_held() {
    let ctx = game();
    let content = &ctx.game.own;
    let works = |id: &str| {
        let kind = content.tool_kinds.get(id).unwrap();
        let mut all = content.actions.iter();
        all.any(|(action, _)| rules::in_use::works_with(content, action, kind))
    };
    let rows = kit(&ctx, &all_held(content), 0).rows;
    let does: Vec<bool> = rows.iter().map(|row| works(&row.id)).collect();
    assert!(does.is_sorted_by(|a, b| a >= b), "{rows:?}");
}

/// Whoever sees a tool of a better metal sees what the metal gives, in the same
/// words: on the bank's sheet, the recipe that makes it, the Tools page, the
/// window that picks, the hint at a page's head and the Upgrade tab.
#[test]
fn every_place_that_shows_a_tool_says_what_its_metal_gives() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let fmt = Fmt::of(&ctx);
    let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
    let metals = content.items.iter();
    let metals = metals.filter(|&(item, _)| metal(content, item).is_some());
    let mut looked = 0;
    for (item, def) in metals {
        let at = &def.id;
        let line = gear_facts::metal_line(content, item, Work::All, &text, &fmt).unwrap();
        let mut sim = bare(content);
        let id = grant(&mut sim, item, 40);
        let what = Holding::Instance(id);

        let mut ui = UiState::on(PageRef::Bank);
        ui.room_mut().picked = Some(what);
        let view = bank::build(&sim, &ui, &text, &fmt, &layout);
        let facts = view.detail.unwrap().facts;
        // A free one says what it is of in the same line.
        let named = format!(": {line}");
        let free = gear::rough(content, item);
        let says = |f: &bank::Fact| f.value == line || free && f.value.ends_with(&named);
        assert!(facts.iter().any(says), "{at}: {facts:?}");

        let kind = def.tool.as_ref().unwrap().kind;
        let name = content.tool_kinds.name(kind);
        let rows = kit(&ctx, &sim, 0).rows;
        let row = rows.iter().position(|r| r.id == name);
        // The work of some is in the private files.
        if row.is_none() && !game::has_private_files() {
            continue;
        }
        let row = row.unwrap();
        assert_eq!(rows[row].line, line, "{at}");
        let says = kit(&ctx, &sim, row).detail.unwrap().says;
        assert!(says[0].ends_with(&line), "{at}: {says:?}");

        let open = ToolOpen {
            kind,
            skill: None,
            own: false,
            at: None,
        };
        let (_, list) = window(&ctx, &sim, open);
        let told = &list.rows[1].need.count;
        assert!(told.starts_with(&line), "{at}: {told}");

        let hint = in_use::hint(&sim, what, &text).unwrap();
        assert!(hint.contains(&line), "{at}: {hint}");

        let makes = content.actions.iter();
        let makes = makes.filter(|(_, a)| a.outputs.first().is_some_and(|o| o.item == item));
        for (action, def) in makes {
            let Some(place) = pages::source::place_of_work(&sim, action) else {
                continue;
            };
            let mut ui = UiState::on(PageRef::Bank);
            guide::go_to(&mut ui, &sim, &place);
            let PageView::Workbench(view) = page_view(&ui.page, &text, &sim, &ui) else {
                panic!("{}: no recipe", def.id);
            };
            let said = view.detail.unwrap().food.unwrap_or_default();
            assert!(said.contains(&line), "{}: {said}", def.id);
        }

        let mut ui = UiState::on(PageRef::Bank);
        pages::upgrade::go(&mut ui, &sim, id);
        let PageView::Upgrade(view) = page_view(&ui.page, &text, &sim, &ui) else {
            panic!("{at}: no Upgrade tab");
        };
        let said = view.detail.unwrap().metal.unwrap();
        assert!(said.ends_with(&line), "{at}: {said}");
        looked += 1;
    }
    let there = content.items.find("hatchet_steel").is_some();
    assert!(!there || looked > 60, "{looked}");
}

/// At work the metal does nothing for, the window and the hint of a page's head say
/// so; and what says how much faster work is counts what the metal gives.
#[test]
fn a_head_says_what_the_metal_does_for_its_own_work() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let (none, fmt) = (text.get("tools.no_help"), Fmt::of(&ctx));
    let (mut helped, mut not, mut faster) = (0, 0, 0);
    for ((kind, skill), samples) in &content.tool_work {
        let (kind, skill): (ToolKind, SkillId) = (*kind, *skill);
        for (nth, &action) in samples.iter().enumerate() {
            let nth = u8::try_from(nth).unwrap();
            let want = Want::Pick(kind, skill, nth);
            assert_eq!(Want::from_hit(want.hit()), Some(want));
            assert_eq!(gear::sample_of(content, kind, action), usize::from(nth));
            for (item, def) in tools(content, kind) {
                if metal(content, item).is_none() {
                    continue;
                }
                let mut sim = bare(content);
                grant(&mut sim, item, 40);
                let hint = need::hint(&sim, want.hit(), &text).unwrap();
                let Some(Intent::Modal(ModalOpen::Tool(open))) = need::go(&sim, want.hit()) else {
                    panic!("no window");
                };
                let (_, list) = window(&ctx, &sim, open);
                let row = &list.rows[1].need.count;
                let gives = gear::helps(content, item, action);
                assert_eq!(hint.contains(&none), !gives, "{}: {hint}", def.id);
                // The window speaks of all its picks are for: the skill's work.
                let scope = open.skill.filter(|_| open.own).map_or(Work::All, Work::Of);
                let line = gear_facts::metal_line(content, item, scope, &text, &fmt).unwrap();
                assert!(row.starts_with(&line), "{}: {row}", def.id);
                let some = gear::helps_at(content, item, scope) && scope != Work::All;
                let marked = row.contains("not for this work");
                assert_eq!(marked, some && !gives, "{}: {row}", def.id);
                *(if gives { &mut helped } else { &mut not }) += 1;
                faster += u32::from(hint.contains("In all, work is"));
            }
        }
    }
    let there = content.items.find("hatchet_steel").is_some();
    assert!(!there || helped > 0 && not > 0 && faster > 0);
}

/// The better hatchet cuts as much faster as its hint says, metal and all.
#[test]
fn the_hint_of_a_metal_tool_adds_up_to_the_work() {
    let ctx = game();
    let content = &ctx.game.own;
    let Some((steel, _)) = content.items.find("hatchet_sky_steel") else {
        return;
    };
    let text = Text::over(&ctx, &content.text);
    let (fell, _) = content.actions.find("fell_birch").unwrap();
    let steps = |ql: u32, item: ItemId| {
        let mut sim = bare(content);
        let id = grant(&mut sim, item, 40);
        sim.world.bank.instances.get_mut(&id).unwrap().ql = Ql(ql);
        let hint = in_use::hint(&sim, Holding::Instance(id), &text).unwrap();
        (sim.plan(fell, None).unwrap().steps, hint)
    };
    let (iron, _) = content.items.find("hatchet").unwrap();
    let ((slow, _), (quick, hint)) = (steps(0, iron), steps(40 * Ql::SCALE, steel));
    let real = (f64::from(slow) / f64::from(quick) - 1.0) * 100.0;
    let said = hint.split("work is ").nth(1).unwrap();
    let said: f64 = said.split('%').next().unwrap().parse().unwrap();
    // Words drop what is under a percent, and work takes whole steps.
    assert!((said - real).abs() < 1.5, "{hint}: really {real}");
}

/// The notice of a tool that takes over says what its metal gives.
#[test]
fn the_notice_of_a_better_tool_says_what_its_metal_gives() {
    let ctx = game();
    let content = &ctx.game.own;
    let text = Text::over(&ctx, &content.text);
    let fmt = Fmt::of(&ctx);
    for kind in content.tool_kinds.ids() {
        let all = tools(content, kind);
        for pair in all.windows(2) {
            let ((was, _), (now, def)) = (pair[0], pair[1]);
            let mut sim = bare(content);
            let ids = [grant(&mut sim, was, 10), grant(&mut sim, now, 40)];
            let [from, to] = ids.map(|id| Thing::of(&sim.world, Holding::Instance(id)).unwrap());
            let role = Role::Tool(kind);
            let mut shown = Toasts::default();
            shown.events(
                &[Event::TookOver { role, from, to }],
                false,
                &sim,
                &text,
                &fmt,
            );
            let lines = &shown.views(&text, &fmt)[0].lines;
            let gives = gear_facts::metal_line(content, now, Work::All, &text, &fmt);
            assert_eq!(gives.is_some(), metal(content, now).is_some());
            assert_eq!(lines.len(), 1 + usize::from(gives.is_some()), "{}", def.id);
            assert!(gives.iter().all(|line| lines[1] == *line), "{lines:?}");
        }
    }
}
