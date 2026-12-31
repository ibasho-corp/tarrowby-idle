//! What two places of the game tell of one thing, they tell alike and truly.

use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::bank::{self, BankLayout, BankView};
use game::pages::kit_list::{self, KitView};
use game::pages::sheet::UPGRADE;
use game::pages::workbench::item::MAKE_ONE;
use game::pages::{skill_row, workbench};
use game::shell::Shell;
use game::shell::intent::{Intent, PageRef, page_view};
use game::shell::layout::Head;
use game::shell::state::UiState;
use game::skin::widget;
use game::text::Text;
use game::view::sidebar::{Standing, standing_of};
use game::view::{PageView, WorkbenchView};
use rules::content::kinds::page::PageLayout;
use rules::gear::rough;
use rules::{Holding, Pts, Ql, Sim};
use shuyi::core::TurnRules;
use shuyi::prelude::{Ctx, Rect};
use shuyi::ui::frame::{Hit, WidgetKey};
use shuyi::ui::input::PointerInput;

/// A page of the menu has a padlock exactly while each skill it is for has one in the
/// tree, with the same words where it is for one skill.
#[test]
fn the_tree_and_the_menu_agree_on_what_is_locked() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = Arc::clone(&ctx.game.own);
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let mut seen = [0, 0];
    // From nothing, and then each skill raised by itself.
    let raised = content.skills.iter().map(|(id, _)| Some(id));
    for raised in std::iter::once(None).chain(raised) {
        for level in [2, 6, 12] {
            let mut sim = Sim::new(Arc::clone(&content), 1);
            if let Some(skill) = raised {
                sim.world.skills[usize::from(skill.0)] = Pts::points(level);
            }
            // A skill of its own work has a padlock while none of it can be done.
            for (skill, works) in &content.actions_of_skill {
                let shut = !works.iter().any(|&a| sim.unlocked(a));
                let told = skill_row(&sim, *skill, 0, &text, &fmt).opens;
                let raised = raised == Some(*skill);
                let id = &content.skills.get(*skill).id;
                assert!(raised || shut == told.is_some(), "{id}: {told:?}");
            }
            for (_, page) in content.pages.iter() {
                let works = |&skill: &rules::SkillId| {
                    let under = content.skills.iter();
                    let mut under =
                        under.filter(|(id, def)| *id == skill || def.parent == Some(skill));
                    under.any(|(id, _)| content.actions_of_skill.contains_key(&id))
                };
                let hosts: Vec<_> = page.hosts.iter().copied().filter(works).collect();
                let standing = standing_of(&sim, page);
                if hosts.is_empty() || standing == Standing::Empty {
                    continue;
                }
                // What was raised shows its level.
                if raised.is_some_and(|skill| hosts.contains(&skill)) {
                    continue;
                }
                let told = hosts
                    .iter()
                    .map(|&s| skill_row(&sim, s, 0, &text, &fmt).opens);
                let told: Vec<Option<String>> = told.collect();
                let shut = told.iter().all(Option::is_some);
                // It can't rise while none of its work is open, so it opens nothing.
                for (&skill, words) in hosts.iter().zip(&told) {
                    let name = text.get(&format!("skill.{}", content.skills.get(skill).id));
                    let own = format!("Opens at {name} ");
                    let own = words.as_ref().is_some_and(|words| words.starts_with(&own));
                    assert!(!own, "{name}: {words:?}");
                }
                let of = raised.map(|s| &content.skills.get(s).id);
                assert_eq!(
                    standing == Standing::Locked,
                    shut,
                    "{} {of:?} {level}: {told:?}",
                    page.id
                );
                let menu = game::pages::closed::opens(&sim, &PageRef::Page(page.id.clone()), &text);
                if let ([Some(tree)], Some(menu)) = (&told[..], &menu) {
                    assert_eq!(tree, menu, "{}", page.id);
                }
                seen[usize::from(shut)] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 100), "{seen:?}");
}

/// A click on item `n` of `widget`.
fn click(widget: WidgetKey, n: u32) -> PointerInput {
    let mut pointer = PointerInput::at(0, 0);
    pointer.clicked = Some(Hit::new(Rect::new(0, 0, 1, 1), widget, n));
    pointer
}

/// The Tools page with row `n` picked.
fn tools(ctx: &Ctx<Data>, sim: &Sim, n: u16) -> KitView {
    let mut pages = sim.content.pages.iter().map(|(_, page)| page);
    let page = pages.find(|p| p.layout == PageLayout::Kit);
    let page = page.unwrap_or_else(|| panic!("no page of tools"));
    let page = PageRef::Page(page.id.clone());
    let mut ui = UiState::on(page.clone());
    ui.selection.insert(page, n);
    let text = Text::over(ctx, &sim.content.text);
    kit_list::build(sim, &ui, &text, &Fmt::of(ctx))
}

/// The bank with `what` picked.
fn bank_of(ctx: &Ctx<Data>, sim: &Sim, what: Holding) -> BankView {
    let mut ui = UiState::on(PageRef::Bank);
    ui.room_mut().picked = Some(what);
    let text = Text::over(ctx, &sim.content.text);
    let layout = BankLayout::of(&Shell::layout(ctx, Head::Plain).page);
    bank::build(sim, &ui, &text, &Fmt::of(ctx), &layout)
}

/// A free tool makes work slower: nothing says faster of it. The Tools page says what
/// the bank's sheet says of it, that it gets no better too, and offers the same.
#[test]
fn a_free_tool_is_told_of_alike_on_the_tools_page_and_in_the_bank() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = Arc::clone(&ctx.game.own);
    let free = content.items.iter();
    let free = free.filter(|&(id, def)| def.tool.is_some() && rough(&content, id));
    let mut seen = 0;
    for (item, def) in free {
        let mut sim = Sim::new(Arc::clone(&content), 1);
        sim.world.bank.instances.clear();
        for skill in &mut sim.world.skills {
            *skill = Pts::points(50);
        }
        sim.world.grant(&content, item, 1, Ql(5 * Ql::SCALE));
        let id = *sim.world.bank.instances.keys().next().unwrap();
        let row = kit_list::row_of(&sim, id);
        // The work of some is in the private files.
        if row.is_none() && !game::has_private_files() {
            continue;
        }
        let (page, row) = row.unwrap_or_else(|| panic!("{}", def.id));
        assert!(matches!(page, PageRef::Page(_)));
        let page = tools(&ctx, &sim, row);
        let told = page.detail.clone().unwrap();
        let bank = bank_of(&ctx, &sim, Holding::Instance(id));
        let sheet = bank.detail.clone().unwrap();
        let alone = sheet.facts.iter().filter(|fact| fact.label.is_empty());
        let alone: Vec<&String> = alone.map(|fact| &fact.value).collect();
        assert_eq!(alone.len(), 2, "{}: {alone:?}", def.id);
        assert!(
            alone.iter().all(|line| told.says.contains(line)),
            "{told:?}"
        );
        // The work a chisel is slower at is in the private files.
        assert!(
            told.says.iter().any(|line| line.contains("slower")) || !game::has_private_files(),
            "{told:?}"
        );
        assert!(
            !told.says.iter().any(|line| line.contains("faster")),
            "{told:?}"
        );
        // The button, and where it goes.
        let mut buttons = (1..).zip(&sheet.buttons);
        let same = buttons.find(|(_, button)| button.label == told.upgrade);
        let (n, _) = same.unwrap_or_else(|| panic!("{}: {}", def.id, told.upgrade));
        let mut ui = UiState::on(PageRef::Bank);
        let there = bank::pointer(&bank, &mut ui, &click(widget::BUTTON, n));
        assert!(!there.is_empty(), "{}", def.id);
        let here = kit_list::input(&page, &click(widget::BUTTON, UPGRADE));
        assert_eq!(here, there, "{}", def.id);
        seen += 1;
    }
    assert!(seen > 8 || !game::has_private_files(), "{seen}");
}

/// A kind of tool that can't be had yet says where one is made, at the level the recipe
/// asks for.
#[test]
fn a_tool_that_is_made_says_where() {
    // The work with a spindle is in the private files.
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = Arc::clone(&ctx.game.own);
    let mut sim = Sim::new(Arc::clone(&content), 1);
    sim.world.bank.instances.clear();
    let line = |sim: &Sim, id: &str| {
        let rows = tools(&ctx, sim, 0).rows;
        let row = rows.into_iter().find(|row| row.id == id);
        let row = row.unwrap_or_else(|| panic!("no {id}"));
        (row.line, row.locked)
    };
    assert_eq!(
        line(&sim, "spindle"),
        ("Made at Carpentry 5".to_owned(), true)
    );
    // It can be made then, before there is work for it.
    let carpentry = content.skills.find("carpentry");
    let (carpentry, _) = carpentry.unwrap_or_else(|| panic!("no carpentry"));
    sim.world.skills[usize::from(carpentry.0)] = Pts::points(5);
    assert!(!line(&sim, "spindle").1);
}

/// Every tab of recipes at `level` of everything, and with one thing chosen to run.
fn benches(level: u32, mut check: impl FnMut(&Sim, &UiState, &WorkbenchView)) {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = Arc::clone(&ctx.game.own);
    let mut sim = Sim::new(Arc::clone(&content), 1);
    for skill in &mut sim.world.skills {
        *skill = (*skill).max(Pts::points(level));
    }
    sim.world.bank.slots = 10_000;
    for (item, def) in content.items.iter() {
        let n = if def.stack { 500 } else { 1 };
        sim.world.grant(&content, item, n, Ql(30 * Ql::SCALE));
    }
    let text = Text::over(&ctx, &content.text);
    for (_, page) in content.pages.iter() {
        if page.layout != PageLayout::Workbench {
            continue;
        }
        for tab in 0..page.tabs.len() {
            let mut ui = UiState::on(PageRef::Page(page.id.clone()));
            let tab = u8::try_from(tab).unwrap_or(u8::MAX);
            ui.tabs.insert(ui.page.clone(), tab);
            let view = page_view(&ui.page, &text, &sim, &ui);
            let PageView::Workbench(view) = view else {
                continue;
            };
            check(&sim, &ui, &view);
        }
    }
}

/// In a long list one number alone is the level of its own skill; where there is another
/// number, or the level is another skill's, the row names the skill.
#[test]
fn a_locked_level_beside_another_number_names_its_skill() {
    let (mut own, mut named) = (0, 0);
    for level in [1, 5, 12] {
        benches(level, |_, ui, view| {
            let at = (ui.page.id(), ui.tab());
            for row in &view.recipes {
                let Some(level) = &row.level else { continue };
                if row.much.as_ref() == Some(level) {
                    own += 1;
                    continue;
                }
                let (skill, number) = level.rsplit_once(' ').unwrap_or_default();
                let whole = !skill.is_empty() && number.parse::<u32>().is_ok();
                assert!(whole, "{at:?}: {}: {level}", row.name);
                // The sheet's words end with the same.
                assert!(row.note.contains(level.as_str()), "{at:?}: {row:?}");
                named += 1;
            }
        });
    }
    assert!(
        (own > 20 && named > 0) || !game::has_private_files(),
        "{own} {named}"
    );
}

/// Made once, the line under the button says how many that is, as the sheet does; a
/// patient is treated, not made.
#[test]
fn what_runs_once_says_truly_how_many_it_makes() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let (mut several, mut patients) = (0, 0);
    benches(60, |sim, ui, view| {
        let at = (ui.page.id(), ui.tab());
        let healing = at == ("alchemy", 2);
        let Some(detail) = &view.detail else { return };
        let Some(one) = detail.one.as_ref().filter(|one| one.enabled) else {
            return;
        };
        assert_eq!(
            one.label,
            if healing { "Treat 1" } else { "Make 1" },
            "{at:?}"
        );
        if let Some(filters) = &view.filters {
            let label = if healing { "Can treat" } else { "Can make" };
            assert_eq!(filters.can_make.label, label, "{at:?}");
        }
        let mut sim = sim.clone();
        let make = click(widget::BUTTON, MAKE_ONE);
        let does = workbench::input(view, &mut ui.clone(), &make);
        let [Intent::Run(command)] = &does[..] else {
            panic!("{at:?}: {does:?}");
        };
        assert!(sim.apply(command).is_ok(), "{at:?}");
        let text = Text::over(&ctx, &sim.content.text);
        let PageView::Workbench(now) = page_view(&ui.page, &text, &sim, ui) else {
            return;
        };
        let after = now.detail.and_then(|d| d.after).unwrap_or_default();
        if healing {
            assert_eq!(after, "Treats 1, then stops");
            // A patient isn't made of anything: they give it.
            let gives = detail.makes.iter().all(|line| line.starts_with("Gives "));
            assert!(gives, "{:?}", detail.makes);
            patients += 1;
        } else if at.0 == "butchery" {
            // Meat, fat and bone at once: no one number is true.
            assert_eq!(after, "Works once, then stops");
        } else if let [makes] = &detail.makes[..] {
            let count = makes.split(' ').nth(1).unwrap_or_default();
            assert_eq!(
                after,
                format!("Makes {count}, then stops"),
                "{at:?}: {makes}"
            );
            several += usize::from(count.contains('-'));
        }
    });
    assert!(
        (several > 0 && patients > 0) || !game::has_private_files(),
        "{several} {patients}"
    );
}
