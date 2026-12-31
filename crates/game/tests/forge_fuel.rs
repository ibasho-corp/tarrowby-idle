//! The forge needs fuel (ticket 0730), with the game's own content: its line among
//! what a recipe needs, the window that chooses it, and what upgrades, time away
//! and a save from before make of it.

use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::workbench::{self, RecipeDetail};
use game::pages::{need, source};
use game::shell::intent::{Intent, ModalOpen, page_view};
use game::shell::state::UiState;
use game::shell::{guide, modal, toasts};
use game::text::Text;
use game::view::PageView;
use game::view::overlay::{AllowView, ModalBody};
use rules::allow::{Allow, Off, Taker, for_all};
use rules::content::kinds::action::{ActionKind, Input};
use rules::projects::ProjectCmd;
use rules::settings::SettingCmd;
use rules::state::{Activity, Until};
use rules::{
    ActionId, Command, Content, Event, InstanceId, ItemId, ProjectId, Pts, Ql, Refusal, Sim,
    StopReason, VecSink, fires, improve, save, work,
};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};
use shuyi::prelude::Ctx;

fn game() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

fn item(sim: &Sim, id: &str) -> ItemId {
    there(sim.content.items.find(id)).0
}

fn action(sim: &Sim, id: &str) -> ActionId {
    there(sim.content.actions.find(id)).0
}

fn forge(sim: &Sim) -> ProjectId {
    there(sim.content.projects.find("forge")).0
}

fn give(sim: &mut Sim, id: &str, n: u32) {
    let (item, content) = (item(sim, id), sim.content.clone());
    sim.world.grant(&content, item, n, Ql(50 * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

/// A world with every skill at 60, no log, and every tool of the start.
fn bare(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(60));
    sim.world.bank.slots = 5_000;
    let burns = |item| fires::fuel(content, item).is_some();
    sim.world.bank.stacks.retain(|key, _| !burns(key.item));
    done(sim.apply(&Command::Advance { steps: 0 }));
    sim
}

/// The sheet of `action` on the page it is done on, if that is a workbench.
fn sheet_of(ctx: &Ctx<Data>, sim: &Sim, action: ActionId) -> Option<RecipeDetail> {
    let text = Text::over(ctx, &sim.content.text);
    let place = source::place_of_work(sim, action)?;
    let mut ui = UiState::default();
    guide::go_to(&mut ui, sim, &place);
    let PageView::Workbench(bench) = page_view(&ui.page, &text, sim, &ui) else {
        return None;
    };
    let detail = *there(bench.detail);
    assert_eq!(detail.action, sim.content.actions.get(action).id);
    Some(detail)
}

fn sheet(ctx: &Ctx<Data>, sim: &Sim, action: ActionId) -> RecipeDetail {
    there(sheet_of(ctx, sim, action))
}

fn start(sim: &mut Sim, id: &str, target: Option<InstanceId>, until: Until) {
    let action = action(sim, id);
    done(sim.apply(&Command::Start {
        action,
        target,
        until,
    }));
}

fn pass(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    done(sim.apply_to(&Command::Advance { steps }, &mut sink));
    sink.events
}

fn stopped(events: &[Event]) -> Option<&StopReason> {
    events.iter().find_map(|e| match e {
        Event::Stopped { why } => Some(why),
        _ => None,
    })
}

/// The window a click on `line` opens, if it is the choice of fuel.
fn choice(ctx: &Ctx<Data>, sim: &Sim, hit: u32) -> Option<AllowView> {
    let Some(Intent::Modal(open @ ModalOpen::Fuel(_))) = need::go(sim, hit) else {
        return None;
    };
    let text = Text::over(ctx, &sim.content.text);
    match modal::build(&open, sim, &text, &Fmt::of(ctx)).body {
        ModalBody::Allow(list) => Some(list),
        other => panic!("{other:?}"),
    }
}

/// A recipe says what a better forge gives it, and nothing of the one there at the start.
#[test]
fn a_recipe_says_what_its_station_gives() {
    let ctx = game();
    let mut sim = bare(&ctx.game.own);
    let nails = action(&sim, "smith_nails");
    let says = |sim: &Sim| there(there(sheet_of(&ctx, sim, nails)).station);
    assert_eq!(says(&sim), "Forge");
    let stone = there(sim.content.projects.find("forge_2")).0;
    sim.world.projects.built.insert(stone, Ql(13 * Ql::SCALE));
    assert_eq!(says(&sim), "Stone forge (2.0% faster, +0.50 skill)");
    sim.world.projects.built.insert(stone, Ql(100 * Ql::SCALE));
    assert_eq!(says(&sim), "Stone forge (4.0% faster, +1.00 skill)");
}

/// Every recipe of the forge has one line of fuel: the forge's, or its own.
#[test]
fn a_recipe_of_the_forge_has_one_line_of_fuel() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = bare(&content);
    give(&mut sim, "log_birch", 2_500);
    let forge = forge(&sim);
    let (mut lines, mut own) = (0, 0);
    for (id, def) in content.actions.iter() {
        if def.station != Some(forge) || def.kind != ActionKind::Make {
            continue;
        }
        let Some(detail) = sheet_of(&ctx, &sim, id) else {
            continue;
        };
        let fuel = |i: &&Input| matches!(i, Input::Tag { tag, .. } if for_all(&content, *tag));
        let brings = def.inputs.iter().filter(fuel).count();
        let station = there(detail.station.clone());
        assert!(!station.contains('%'), "{}: {station}", def.id);
        assert_eq!(usize::from(detail.fuel.is_some()) + brings, 1, "{}", def.id);
        own += brings;
        let Some(line) = detail.fuel else { continue };
        assert!(!line.missing, "{}: {line:?}", def.id);
        assert_eq!(line.item.name, "Fuel: any log");
        assert!(line.held_text.starts_with("2.5K in bank · "), "{line:?}");
        lines += 1;
    }
    assert!(lines > 0 && own > 0, "{lines} and {own}");
}

#[test]
fn a_click_on_the_fuel_chooses_what_burns() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = bare(&content);
    give(&mut sim, "log_birch", 30);
    give(&mut sim, "charcoal", 7);
    give(&mut sim, "lump_iron", 500);
    let nails = action(&sim, "smith_nails");
    let line = |sim: &Sim| there(sheet(&ctx, sim, nails).fuel);
    let slow = done(sim.plan(nails, None)).steps;
    let list = there(choice(&ctx, &sim, line(&sim).need.hit));
    assert_eq!(list.rows.len(), list.acts.len());
    // Any log is what burns unasked, and the first row; each says what it gives.
    assert!(list.rows[0].switch.lit && list.rows[0].used);
    assert_eq!(list.rows.iter().filter(|row| row.switch.lit).count(), 1);
    for row in &list.rows {
        assert!(row.need.count.contains("% faster · "), "{row:?}");
    }
    let charcoal = Command::Project(ProjectCmd::Feed {
        station: forge(&sim),
        fuel: Some(item(&sim, "charcoal")),
    });
    let n = there(list.acts.iter().position(|act| *act == charcoal));
    done(sim.apply(&list.acts[n]));
    let after = line(&sim);
    assert_eq!(after.item.name, "Fuel: Charcoal");
    assert!(after.held_text.starts_with("7 in bank · "), "{after:?}");
    assert!(done(sim.plan(nails, None)).steps < slow);
    let list = there(choice(&ctx, &sim, after.need.hit));
    assert!(list.rows[n].switch.lit && list.rows[n].used && !list.rows[0].switch.lit);
    // And back.
    done(sim.apply(&list.acts[0]));
    assert_eq!(line(&sim).item.name, "Fuel: any log");
}

#[test]
fn a_forge_without_fuel_says_so_and_leads_to_logs() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = bare(&content);
    give(&mut sim, "lump_iron", 50);
    let nails = action(&sim, "smith_nails");
    let bare = sheet(&ctx, &sim, nails);
    let line = there(bare.fuel);
    assert!(line.missing && !bare.button.enabled);
    assert!(bare.one.is_some_and(|one| !one.enabled), "Make 1 waits too");
    assert_eq!(bare.locked.as_deref(), Some("Out of fuel"));
    // Both the line and the reason lead to where a log is had.
    for need in [&line.need, &there(bare.lack)] {
        let place = there(need.source.clone());
        assert_eq!(place.page, "woodcutting");
        let go = there(need::go(&sim, need.hit));
        assert_eq!(go, workbench::visit(&place));
    }
    // With another fuel there the line opens the choice, and the reason still
    // leads to a log.
    give(&mut sim, "charcoal", 3);
    let coal = sheet(&ctx, &sim, nails);
    let line = there(coal.fuel);
    assert!(line.missing && choice(&ctx, &sim, line.need.hit).is_some());
    assert_eq!(there(there(coal.lack).source).page, "woodcutting");
}

#[test]
fn logs_switched_off_as_fuel_are_said_to_be_why() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = bare(&content);
    give(&mut sim, "lump_iron", 50);
    give(&mut sim, "log_birch", 50);
    let tag = there(content.tags.get("fuel"));
    let birch = item(&sim, "log_birch");
    let what = Allow::Item(birch, false);
    let taker = Taker::Hearth;
    done(sim.apply(&Command::Setting(SettingCmd::Allow { taker, tag, what })));
    let nails = action(&sim, "smith_nails");
    let plan = done(sim.plan(nails, None));
    let why = Refusal::NoFuel(tag, Some(Off::Held(birch)));
    assert_eq!(plan.missing, [why]);
    let detail = sheet(&ctx, &sim, nails);
    let said = "Out of fuel. Birch log is switched off";
    assert_eq!(detail.locked.as_deref(), Some(said));
    let line = there(detail.fuel);
    assert_eq!(line.held_text, "Birch log is switched off");
    let list = Intent::Modal(ModalOpen::Allow(taker, tag));
    assert_eq!(need::go(&sim, line.need.hit), Some(list));
}

/// Upgrading at the forge heats a thing with a fuel of its own, one step of it: it
/// needs no second one, and a fuel picked for the forge still makes it faster.
#[test]
fn an_upgrade_burns_only_the_fuel_of_its_steps() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let fuel = there(content.tags.get("fuel"));
    let mut sim = bare(&content);
    let forge = forge(&sim);
    let mut all = 0;
    for (id, def) in content.actions.iter() {
        let there = def.kind == ActionKind::Improve && def.station == Some(forge);
        if there && !improve::materials(&content, id).is_empty() {
            assert!(improve::takes(&content, id, fuel), "{}", def.id);
            all += 1;
        }
    }
    assert!(all > 0);
    // The other fuels are in the private files.
    if !game::has_private_files() {
        return;
    }
    for id in ["charcoal", "tallow", "sand", "lump_iron"] {
        give(&mut sim, id, 500);
    }
    let what = Allow::Only(item(&sim, "log_birch"));
    give(&mut sim, "log_birch", 1);
    let taker = Taker::Hearth;
    let allow = |tag, what| Command::Setting(SettingCmd::Allow { taker, tag, what });
    done(sim.apply(&allow(fuel, what)));
    let pickaxe = item(&sim, "pickaxe");
    give(&mut sim, "pickaxe", 1);
    done(sim.apply(&Command::Advance { steps: 0 }));
    // Plain ones are counted, and the number of theirs is what a click asks for.
    let id = {
        let mut rows = sim.world.bank.instances.rows();
        there(rows.find(|(_, i, _)| i.item == pickaxe)).0
    };
    let upgrade = action(&sim, "improve_metal");
    // The one log there is heats the thing, and is not asked for twice.
    let plan = done(sim.plan(upgrade, Some(id)));
    assert_eq!((plan.fuel, &plan.missing[..]), (None, &[][..]));
    let station = forge;
    let charcoal = Some(item(&sim, "charcoal"));
    let feed = ProjectCmd::Feed {
        station,
        fuel: charcoal,
    };
    done(sim.apply(&Command::Project(feed)));
    start(&mut sim, "improve_metal", Some(id), Until::Forever);
    let fire = there(sim.world.projects.fires[&forge].burning);
    assert_eq!(Some(fire.item), charcoal);
    assert!(done(sim.plan(upgrade, Some(id))).steps < plan.steps);
}

/// Away it burns and stops as it does live, and the report says why.
#[test]
fn away_the_forge_burns_the_same_and_says_why_it_stopped() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let begun = || {
        let mut sim = bare(&content);
        give(&mut sim, "lump_iron", 5_000);
        give(&mut sim, "log_birch", 4);
        start(&mut sim, "smith_nails", None, Until::Forever);
        sim
    };
    let says = there(work::ends::ends_now(&begun()));
    let mut live = begun();
    for steps in [1, 59, 7_777, 216_000 - 7_837] {
        pass(&mut live, steps);
    }
    let mut away = begun();
    let mut sink = VecSink::new(0);
    done(away.apply(&Command::Away { seconds: 3_600 }));
    for steps in [100_000, 200_000] {
        done(away.apply_to(&Command::CatchUp { steps }, &mut sink));
    }
    let report = sink.events.iter().find_map(|e| match e {
        Event::AwayOver(report) => Some(report),
        _ => None,
    });
    let (why, when) = there(there(report).stopped.clone());
    assert_eq!((held(&away, "log_birch"), held(&live, "log_birch")), (0, 0));
    assert_eq!(held(&away, "nails"), held(&live, "nails"));
    assert_eq!(away.world.activity, Activity::Idle);
    assert_eq!(why, says.why);
    let step = u64::from(done(live.plan(action(&live, "smith_nails"), None)).steps);
    assert!(
        when.0.abs_diff(says.steps) <= 2 * step,
        "{when:?} of {}",
        says.steps
    );
    let once = away;
    let words = game::shell::toasts::stop_words(&why, &once, &text);
    assert_eq!(words, "out of fuel");
}

/// A better forge needs fuel as the first one does.
#[test]
fn every_grade_of_the_forge_needs_fuel() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = bare(&content);
    give(&mut sim, "lump_iron", 50);
    let nails = action(&sim, "smith_nails");
    for grade in ["forge_2", "forge_3", "forge_4", "forge_5"] {
        // Some grades are in the private files.
        if !game::has_private_files() && content.projects.find(grade).is_none() {
            continue;
        }
        let better = there(content.projects.find(grade)).0;
        sim.world.projects.built.insert(better, Ql(50 * Ql::SCALE));
        let cold = there(sheet(&ctx, &sim, nails).fuel);
        assert!(cold.missing, "{grade}");
        let mut fed = sim.clone();
        give(&mut fed, "log_birch", 5);
        let lit = sheet(&ctx, &fed, nails);
        assert!(!there(lit.fuel).missing && lit.button.enabled, "{grade}");
    }
}

/// Logs go on where the fuel picked ran out: the notice and the away report say so,
/// not that the fire is out.
#[test]
fn logs_in_place_of_the_fuel_picked_are_told_as_that() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let fmt = Fmt::of(&ctx);
    let mut sim = bare(&content);
    let station = forge(&sim);
    for (id, n) in [("lump_iron", 5_000), ("log_birch", 500), ("charcoal", 1)] {
        give(&mut sim, id, n);
    }
    let fuel = Some(item(&sim, "charcoal"));
    done(sim.apply(&Command::Project(ProjectCmd::Feed { station, fuel })));
    start(&mut sim, "smith_nails", None, Until::Forever);
    let mut sink = VecSink::new(0);
    done(sim.apply(&Command::Away { seconds: 3_600 }));
    done(sim.apply_to(&Command::CatchUp { steps: 300_000 }, &mut sink));
    let report = there(sink.events.iter().find_map(|e| match e {
        Event::AwayOver(report) => Some(report),
        _ => None,
    }));
    assert_eq!(report.stopped, None);
    let away = modal::away_view(report, &sim, &text, &fmt);
    let mut rows = away.sections.iter().flat_map(|section| &section.rows);
    let row = there(rows.find(|row| row.id == "forge"));
    assert_eq!(row.value, "switched to logs");
    let news = [Event::Project(rules::projects::ProjectEvent::Out {
        station,
        fuel: item(&sim, "charcoal"),
    })];
    let parts = toasts::parts(&news, &sim, &text);
    let said = toasts::words(&there(parts.first()).0, &text, &fmt);
    assert_eq!(said, "Forge: no charcoal left, burning logs instead");
}

/// A save with no fire at the forge, as every one from before this has it, goes on
/// with any log.
#[test]
fn a_save_with_no_fire_goes_on_with_any_log() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = bare(&content);
    give(&mut sim, "lump_iron", 500);
    give(&mut sim, "log_birch", 40);
    start(&mut sim, "smith_nails", None, Until::Forever);
    pass(&mut sim, 60);
    // As it was: at work, and nothing burning.
    let log = there(sim.world.bank.stacks_of(item(&sim, "log_birch")).next()).0;
    sim.world.projects.fires.clear();
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let old = save::to_text(&sim, &made, &save::SaveMeta::default());
    assert!(!old.contains("feed"), "nothing was picked");
    let (mut back, _, notes) = done(save::from_text(content.clone(), &old));
    assert_eq!(notes, save::LoadNotes::default());
    let events = pass(&mut back, 36_000);
    assert_eq!(stopped(&events), None);
    assert!(matches!(back.world.activity, Activity::Working(_)));
    let fire = back.world.projects.fires[&forge(&back)];
    assert_eq!((fire.feed, there(fire.burning).item), (None, log.item));
}
