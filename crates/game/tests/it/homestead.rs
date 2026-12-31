//! The homestead by the mouse (tickets 0335 to 0337): a fire picked, a forge
//! built with the work it interrupts going on after it, a pile loaded and
//! taken out, what is short a click away, and a kiln's button on its recipe.

use game::pages::homestead::{HomesteadView, StationView, item};
use game::pages::workbench::RecipeDetail;
use game::shell::{Shell, cheats, toasts};
use game::skin::widget;
use game::text::Text;
use game::view::sidebar::RowKind;
use game::view::{ModalBody, Motion, PageView};
use rules::projects::ProjectEvent;
use rules::state::Until;
use rules::units::Pts;
use rules::{ActionId, Command, Event, Ql, Sim};

use crate::{H, click_hit, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn nth(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    &mut there(shell).session_mut().sim
}

fn open(h: &mut H, page: &str) {
    let rows = &shell(h).view().sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.kind != RowKind::Group && r.id == page);
    click_hit(h, widget::SIDEBAR, nth(there(row)));
}

fn view(h: &H) -> HomesteadView {
    match &shell(h).view().page {
        PageView::Homestead(view) => view.clone(),
        other => panic!("no homestead: {other:?}"),
    }
}

fn detail(h: &H) -> StationView {
    *there(view(h).detail)
}

fn recipe(h: &H) -> RecipeDetail {
    match &shell(h).view().page {
        PageView::Workbench(view) => *there(view.detail.clone()),
        other => panic!("no workbench: {other:?}"),
    }
}

/// Picks station `id`.
fn pick(h: &mut H, id: &str) {
    let row = view(h).trays.iter().position(|t| t.id == id);
    click_hit(h, widget::RECIPE, nth(there(row)));
}

fn press(h: &mut H, item: u32) {
    click_hit(h, widget::HOMESTEAD, item);
}

/// A world with the homestead of the pictures, every skill at 50.
fn home() -> H {
    let mut h = in_the_world();
    let session = there(h.screen_mut::<Shell>()).session_mut();
    cheats::run(session, cheats::SKILL_50);
    cheats::run(session, cheats::HOMESTEAD);
    h.steps(2);
    open(&mut h, "homestead");
    h
}

fn doing(h: &mut H) -> Option<String> {
    let sim = sim(h);
    let action = sim.world.activity.action()?;
    Some(sim.content.actions.get(action).id.clone())
}

fn start(h: &mut H, id: &str) {
    let sim = sim(h);
    let action = there(sim.content.actions.find(id)).0;
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    let done = sim.apply_to(&start, &mut rules::event::Discard);
    assert_eq!(done, Ok(()), "{id}");
}

fn pass(h: &mut H, seconds: u32) {
    let steps = seconds * 60;
    let pass = Command::Advance { steps };
    let done = sim(h).apply_to(&pass, &mut rules::event::Discard);
    assert_eq!(done, Ok(()));
    h.steps(2);
}

#[test]
fn a_new_players_homestead_has_a_padlock_and_every_station_shows_later() {
    let mut h = in_the_world();
    let rows = &shell(&h).view().sidebar.rows;
    let row = rows.iter().find(|r| r.id == "homestead");
    assert!(there(row).locked.is_some());
    let sim = sim(&mut h);
    let mining = there(sim.content.skills.find("mining")).0;
    let digging = sim.content.skills.find("digging").map(|(id, _)| id);
    for skill in [Some(mining), digging].into_iter().flatten() {
        sim.world.skills[usize::from(skill.0)] = Pts::points(8);
    }
    h.steps(2);
    open(&mut h, "homestead");
    let trays = view(&h).trays;
    let ids: Vec<&str> = trays.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids[..3], ["campfire", "forge", "charcoal_yard"]);
    assert!(trays[..3].iter().all(|t| !t.absent));
    // The pits and the jars are given too.
    let given = |id: &str| ["tanning_pit", "jar_shelf"].contains(&id);
    let rest = &trays[3..];
    assert!(rest.iter().all(|t| t.absent != given(&t.id)), "{trays:?}");
}

#[test]
fn a_fuel_is_picked_and_put_out() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = home();
    pick(&mut h, "forge");
    let fire = there(detail(&h).fire);
    assert!(fire.fuels[0].lit && fire.fuels[0].item.is_none());
    assert!(fire.fuels.len() > 1, "{fire:?}");
    press(&mut h, item::FUEL + 1);
    let fire = there(detail(&h).fire);
    assert!(fire.fuels[1].lit && !fire.fuels[0].lit);
    assert_eq!(fire.burning, None, "it waits for work");
    for (id, n) in [("ore_iron", 50), ("log_birch", 50)] {
        let sim = sim(&mut h);
        let content = sim.content.clone();
        let item = there(content.items.find(id)).0;
        sim.world.grant(&content, item, n, Ql(20 * Ql::SCALE));
    }
    start(&mut h, "smelt_iron");
    h.steps(2);
    // An oven of its own may smelt: the fire is the forge's.
    start(&mut h, "smith_nails");
    h.steps(2);
    assert!(there(detail(&h).fire).burning.is_some());
    press(&mut h, item::FUEL);
    let fire = there(detail(&h).fire);
    assert!(fire.fuels[0].lit);
    assert!(fire.burning.is_some(), "the piece alight burns down first");
}

/// However many fuels are held, each can be reached and picked, and the one
/// picked is in sight.
#[test]
fn every_fuel_held_can_be_picked() {
    let mut h = home();
    let held: Vec<_> = {
        let sim = sim(&mut h);
        let content = sim.content.clone();
        let all = content.items.iter().map(|(id, _)| id);
        let fuels: Vec<_> = all
            .filter(|&id| rules::fires::fuel(&content, id).is_some())
            .collect();
        for &fuel in &fuels {
            sim.world.grant(&content, fuel, 5, Ql(20 * Ql::SCALE));
        }
        fuels
    };
    pick(&mut h, "forge");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..held.len() {
        let fire = there(detail(&h).fire);
        assert!(fire.fuels.len() + usize::from(fire.more.is_some()) <= 8);
        seen.extend(fire.fuels.iter().filter_map(|f| f.item));
        if fire.more.is_none() {
            break;
        }
        press(&mut h, item::MORE);
    }
    assert_eq!(seen.len(), held.len(), "some fuel is never offered");
    // The coolest, on the last of them, is lit where the page is opened anew.
    let last = there(there(detail(&h).fire).fuels.last().cloned());
    let n = there(detail(&h).fire).fuels.len() - 1;
    press(&mut h, item::FUEL + nth(n));
    let fire = there(detail(&h).fire);
    let lit = |f: &game::pages::homestead::FuelView| f.lit && f.item == last.item;
    assert!(
        fire.fuels.iter().any(lit),
        "what was clicked is out of sight"
    );
    pick(&mut h, "campfire");
    pick(&mut h, "forge");
    let fire = there(detail(&h).fire);
    assert!(fire.fuels.iter().any(|f| f.lit && f.item == last.item));
}

#[test]
fn building_goes_back_to_the_work_before() {
    let mut h = home();
    start(&mut h, "fell_birch");
    pick(&mut h, "forge");
    let next = there(detail(&h).next);
    assert_eq!(next.locked, None);
    assert!(next.needs.iter().all(|n| !n.short), "{next:?}");
    press(&mut h, item::BUILD);
    let id = format!("raise_{}", "forge_2");
    assert_eq!(doing(&mut h), Some(id));
    assert!(there(detail(&h).next).progress.is_some());
    pass(&mut h, 3_600);
    assert_eq!(doing(&mut h).as_deref(), Some("fell_birch"));
    let forge = detail(&h);
    assert!(forge.ql.is_some() && !forge.gives.is_empty());
    let kept = there(
        shell(&h)
            .view()
            .sidebar
            .rows
            .iter()
            .find(|r| r.id == "homestead"),
    );
    assert!(!kept.ready);
}

#[test]
fn a_pile_is_loaded_and_taken_out_again() {
    let mut h = home();
    pick(&mut h, "charcoal_yard");
    press(&mut h, item::CHOOSE);
    let d = recipe(&h);
    let load = there(d.load.clone());
    assert!(load.all.enabled && load.one.is_some(), "{load:?}");
    let before = sim(&mut h).world.bank.clone();
    click_hit(&mut h, widget::BUTTON, 0);
    assert!(there(recipe(&h).load).bar.is_some());
    open(&mut h, "homestead");
    let loads = there(detail(&h).loads);
    let room = &loads.rooms[0];
    assert!(room.bar.is_some() && loads.again.lit);
    press(&mut h, item::AGAIN);
    assert!(!there(detail(&h).loads).again.lit);
    press(&mut h, item::ROOM);
    assert!(there(detail(&h).loads).rooms[0].icon.is_none());
    assert_eq!(sim(&mut h).world.bank, before, "all of it came back");
}

/// A load that burned for a while is taken out only once told to: its time is
/// lost, and what went in comes back.
#[test]
fn a_half_burnt_load_asks_before_it_is_taken_out() {
    let mut h = home();
    pick(&mut h, "charcoal_yard");
    press(&mut h, item::CHOOSE);
    let before = sim(&mut h).world.bank.clone();
    click_hit(&mut h, widget::BUTTON, 0);
    open(&mut h, "homestead");
    press(&mut h, item::AGAIN);
    pass(&mut h, 40 * 60);
    let burns = |h: &H| there(detail(h).loads).rooms[0].bar.is_some();
    let question = |h: &H| match there(shell(h).view().modal.clone()).body {
        ModalBody::Confirm(view) => view.question,
        other => panic!("no question: {other:?}"),
    };
    press(&mut h, item::ROOM);
    assert!(question(&h).contains("40m 0"), "{}", question(&h));
    // Leave it in.
    click_hit(&mut h, widget::MODAL, 1);
    h.steps(2);
    assert!(burns(&h) && shell(&h).view().modal.is_none());
    press(&mut h, item::ROOM);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(2);
    assert!(!burns(&h));
    assert_eq!(sim(&mut h).world.bank, before, "all of it came back");
}

#[test]
fn a_load_with_no_room_in_the_bank_waits_and_says_so() {
    let mut h = home();
    pick(&mut h, "charcoal_yard");
    press(&mut h, item::CHOOSE);
    click_hit(&mut h, widget::BUTTON, 0);
    open(&mut h, "homestead");
    // Its charcoal is a new stack, and every slot is taken.
    let sim = sim(&mut h);
    let charcoal = there(sim.content.items.find("charcoal")).0;
    sim.world.bank.stacks.retain(|key, _| key.item != charcoal);
    sim.world.bank.slots = 1;
    pass(&mut h, 13 * 3_600);
    let v = view(&h);
    let yard = there(v.trays.iter().find(|t| t.id == "charcoal_yard"));
    assert!(yard.waits);
    let rows = &shell(&h).view().sidebar.rows;
    let marked = |id: &str| there(rows.iter().find(|r| r.id == id)).ready;
    assert!(marked("homestead") && marked("firemaking") && !marked("masonry"));
    let slots = &mut self::sim(&mut h).world.bank.slots;
    *slots = 500;
    press(&mut h, item::ROOM);
    assert!(
        !there(
            view(&h)
                .trays
                .iter()
                .find(|t| t.id == "charcoal_yard")
                .cloned()
        )
        .waits
    );
}

/// With nothing there and with the bank full, every station's next grade says
/// what it takes first and then what there is.
#[test]
fn every_grade_says_what_it_needs_and_what_there_is() {
    for full in [false, true] {
        let mut h = home();
        if full {
            crate::fill_the_bank(sim(&mut h));
        } else {
            sim(&mut h).world.bank.stacks.clear();
        }
        h.steps(2);
        let mut seen = 0;
        for n in 0..view(&h).trays.len() {
            // Its row may be further down than the list shows.
            let id = view(&h).trays[n].id.clone();
            there(h.screen_mut::<Shell>()).ui_mut().homestead.pick(&id);
            h.steps(2);
            assert_eq!(view(&h).trays.iter().position(|t| t.selected), Some(n));
            if let Some(next) = detail(&h).next {
                crate::both_halves(&h, &next.needs);
                seen += next.needs.len();
            }
        }
        assert!(seen > 3 || !game::has_private_files(), "{seen}");
    }
}

#[test]
fn what_is_short_leads_to_where_it_is_had() {
    let mut h = home();
    sim(&mut h).world.bank.stacks.clear();
    h.steps(2);
    pick(&mut h, "forge");
    let next = there(detail(&h).next);
    assert!(next.needs.iter().all(|n| n.short));
    assert!(next.locked.is_some() && !next.button.enabled);
    press(&mut h, item::BUILD);
    assert_eq!(doing(&mut h), None);
    let place = there(next.needs[0].source.clone());
    click_hit(&mut h, widget::NEED, next.needs[0].hit);
    assert_eq!(shell(&h).view().header.page, place.page);
}

#[test]
fn a_kiln_takes_a_pot_at_a_time_and_bricks_by_the_load() {
    let mut h = home();
    if sim(&mut h).content.actions.find("kiln_clay_pot").is_none() {
        return;
    }
    open(&mut h, "pottery");
    click_hit(&mut h, widget::TAB, 1);
    let bricks = recipe(&h);
    let load = there(bricks.load);
    assert!(load.one.is_some() && !load.all.label.ends_with(" 1"));
    let place = match &shell(&h).view().page {
        PageView::Workbench(view) => there(view.place("kiln_clay_pot")),
        _ => panic!("no workbench"),
    };
    click_hit(&mut h, widget::RECIPE, place.into());
    let pot = recipe(&h);
    let load = there(pot.load);
    assert!(
        load.one.is_none() && load.all.label.ends_with(" 1"),
        "{load:?}"
    );
    assert_eq!(pot.plan.motion, Motion::Heat);
    click_hit(&mut h, widget::BUTTON, 0);
    let rooms = &sim(&mut h).world.projects.rooms;
    let units: Vec<u32> = rooms
        .values()
        .flat_map(|r| r.loads.iter().flatten().map(|l| l.units))
        .collect();
    assert_eq!(units, [1]);
}

/// Every station's grades open one after another, each at a level its
/// materials are had at, and what a grade gives never falls.
#[test]
fn a_station_not_there_yet_starts_with_its_first_grade() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = in_the_world();
    let sim = sim(&mut h);
    let masonry = there(sim.content.skills.find("masonry")).0;
    sim.world.skills[usize::from(masonry.0)] = Pts::points(90);
    h.steps(2);
    open(&mut h, "homestead");
    // The better kilns are made of what the first one fires.
    let trays = view(&h).trays;
    // A shed and the boats have no grades.
    let stations = trays.iter().filter(|t| t.icon.id.starts_with("station."));
    for tray in stations.filter(|t| t.absent) {
        assert!(tray.icon.id.ends_with("_1"), "{tray:?}");
    }
}

#[test]
fn each_grade_is_better_than_the_one_before() {
    let h = in_the_world();
    let content = shell(&h).session().sim.content.clone();
    let level = |a: ActionId| {
        let def = content.actions.get(a);
        let own = def.requires.iter().filter_map(|r| match r {
            rules::content::kinds::action::Req::Skill(s, at) if *s == def.skill => Some(at.0),
            _ => None,
        });
        own.max().unwrap_or(0)
    };
    let mut last: std::collections::BTreeMap<_, (u8, u32, u32, u32, u16)> =
        std::collections::BTreeMap::new();
    let mut grades: Vec<_> = content.projects.iter().collect();
    grades.sort_by_key(|(_, d)| d.station.as_ref().map(|s| (s.of, s.grade)));
    for (id, def) in grades {
        let Some(s) = &def.station else { continue };
        let at = game::pages::homestead::work_of(&content, id).map_or(0, level);
        let now = (
            s.grade,
            at,
            s.heat.0,
            s.room * u32::from(s.rooms),
            def.slots,
        );
        if let Some(was) = last.insert(s.of, now) {
            assert!(now.0 > was.0 && now.1 >= was.1, "{}", def.id);
            assert!(
                now.2 >= was.2 && now.3 >= was.3 && now.4 >= was.4,
                "{}",
                def.id
            );
        }
    }
}

#[test]
fn news_of_a_station_calls_it_what_its_page_does() {
    let mut h = home();
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let text = Text::of(&ctx);
    let sim = sim(&mut h);
    let id = |id| there(sim.content.projects.find(id)).0;
    let (station, better) = (id("forge"), id("forge_2"));
    let fuel = there(sim.content.items.find("log_birch")).0;
    let news = [Event::Project(ProjectEvent::Out { station, fuel })];
    let said = |sim: &Sim| match toasts::parts(&news, sim, &text).as_slice() {
        [(toasts::Part::Out(name, ..), _)] => name.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(said(sim), text.get("project.forge"));
    sim.world.projects.built.insert(better, Ql(1));
    assert_eq!(said(sim), text.get("project.forge_2"));
}
