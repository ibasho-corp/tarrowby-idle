//! How long the slice's heaviest work takes, against its budgets
//! (`docs/architecture.md` §4.5; ticket 0601):
//!
//! ```text
//! cargo run --release -p tarrowby-idle --example speed --features tools
//! ```
//!
//! A day away gathering and a day away fighting, caught up; the longest
//! absence that counts, of a character at their best; when the work and the
//! load that take longest to tell of would end, with a full bank; the frames of
//! the pages a player looks at, updated and drawn into the frame's buffer
//! (the window's own drawing isn't in it); and a save of a full bank. Each
//! is the median of a few runs. It fails when one is over its budget, and
//! only a release build's numbers mean anything. With `-- copies` only the bank with
//! 100,000 tools is measured, with `-- sells` a day of goods sold as they are made, the
//! forecasts and the frames.

use std::hint::black_box;
use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use game::pages::bank::{self, Do};
use game::session::{Session, pack, saves};
use game::shell::Shell;
use game::skin::ground::{Ground, SETTLE, turn_on};
use game::text::Text;
use game::view::PageView;
use rules::autosell::AutoSell;
use rules::bank_cmd::BankCmd;
use rules::combat::FightCmd;
use rules::content::kinds::action::{ActionKind, Input};
use rules::event::Discard;
use rules::kitchen::{Larder, taste};
use rules::settings::SettingCmd;
use rules::state::{Activity, Instance, StackKey, Until};
use rules::units::{Pts, Ql};
use rules::work::ends::{ends, load_ends};
use rules::{Command, Holding, ItemId, Refusal, Sim, bundle, trade};
use shuyi::prelude::test::Harness;
use shuyi::ui::storage::{MemoryStorage, Storage};

/// The slice of a catch-up, as the session's.
const SLICE: u32 = game::session::SLICE_STEPS;
/// A day, in seconds.
const DAY: u64 = 86_400;

/// The page with a recipe list as long as the game's will be, and the same
/// with only what can be made now, and with a search typed.
const LONG: &str = "click_card_0__sidebar_cooking__tab_0";
const LONG_CAN_MAKE: &str = "click_card_0__sidebar_cooking__tab_0__button_51";
const LONG_SEARCH: &str = "click_card_0__sidebar_cooking__tab_0__type_onion";
/// The Almanac at a page with a list shown whole, and at a long chapter.
const ALMANAC_PAGE: &str =
    "click_card_0__sidebar_almanac__type_birch__almanac_birch_log__button_201";
const ALMANAC_LIST: &str = "click_card_0__sidebar_almanac__button_100";
/// The same at the skill with the most work, a place with a camp, and a shop, the
/// longest list of each shown whole.
const ALMANAC_SKILL: &str =
    "click_card_0__sidebar_almanac__type_cooking__almanac_cooking__button_204";
const ALMANAC_PLACE: &str = "click_card_0__sidebar_almanac__type_fen__almanac_the_fen__button_203";
const ALMANAC_SHOP: &str =
    "click_card_0__sidebar_almanac__type_lessons__almanac_lessons__button_201";
/// The bank with bundles beside its stacks.
const BUNDLED: &str = "a frame, a full bank, bundled";
/// The bank, some work running.
const BANK: &str = "click_card_0__sidebar_bank";
/// The Discover tab with everything there is in the bank and one ingredient
/// in.
const DISCOVER: &str = "click_card_0__sidebar_cooking__tab_5__type_salt__slot_0";

/// The median of `runs` timings of `work`, each on its own `make`.
fn median<T>(runs: usize, make: impl Fn() -> T, work: impl Fn(&mut T)) -> Duration {
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let mut on = make();
            let start = Instant::now();
            work(&mut on);
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    times[runs / 2]
}

/// A new world, every skill at 50 and stocked, that has just begun
/// `command`.
fn busy(command: impl Fn(&Sim) -> Option<Command>) -> Result<Session, String> {
    let ctx = game::game().ctx().map_err(|e| format!("{e:?}"))?;
    let mut session = Session::new_game(ctx.game.own.clone(), 7);
    for cheat in ["cheat_skill_50", "cheat_kit_slice"] {
        game::shell::cheats::run(&mut session, cheat);
    }
    // The kit fills a new bank, and work stops for want of room.
    session.sim.world.bank.slots = 900;
    let command = command(&session.sim).ok_or("the content has no such work")?;
    let begun: Result<_, Refusal> = session.apply(&command);
    begun.map_err(|why| format!("{why:?}"))?;
    Ok(session)
}

/// Catches `sim` up on a day, starting its fight again whenever the
/// character has fled from it, a slice at a time. Says how many of the slices
/// ended with something still going on, and how many there were.
fn a_day(sim: &mut Sim, again: Option<&Command>) -> (u32, u32) {
    let (mut busy, mut slices) = (0, 0);
    let _ = sim.apply_to(&Command::Away { seconds: DAY }, &mut Discard);
    let mut left = DAY * 60;
    while left > 0 {
        let _ = match sim.world.away {
            Some(_) => sim.apply_to(&Command::CatchUp { steps: SLICE }, &mut Discard),
            // Past the cap on time away: as much again, live.
            None => sim.apply_to(&Command::Advance { steps: SLICE }, &mut Discard),
        };
        left = left.saturating_sub(u64::from(SLICE));
        slices += 1;
        busy += u32::from(!matches!(sim.world.activity, Activity::Idle));
        if let Some(again) = again
            && sim.world.away.is_none()
            && matches!(sim.world.activity, Activity::Idle)
        {
            let _ = sim.apply_to(again, &mut Discard);
        }
    }
    (busy, slices)
}

/// Catches `sim` up on as long away as counts.
fn the_longest(sim: &mut Sim) {
    let seconds = 7 * DAY;
    let _ = sim.apply_to(&Command::Away { seconds }, &mut Discard);
    while sim.world.away.is_some() {
        let _ = sim.apply_to(&Command::CatchUp { steps: SLICE }, &mut Discard);
    }
}

/// `sim` with every characteristic at `points`.
fn with_chars(mut sim: Sim, points: u32) -> Sim {
    sim.world.chars.fill(Pts::points(points));
    sim
}

fn run() -> Result<bool, String> {
    let mut out = std::io::stdout().lock();
    let mut all = true;
    let mut say = |what: &str, took: Duration, most: Duration| {
        let ok = took <= most;
        all &= ok;
        let mark = if ok { "ok" } else { "OVER" };
        // Nothing is left to do if stdout is closed.
        let _ = writeln!(out, "{what:<31} {took:>10.1?}  of {most:?}  {mark}");
    };
    let ms = Duration::from_millis;

    let felling = |sim: &Sim| {
        let action = sim.content.actions.names.get("fell_birch")?;
        Some(Command::Start {
            action,
            target: None,
            until: Until::Forever,
        })
    };
    let mut gather = busy(felling)?.sim;
    if std::env::args().any(|arg| arg == "copies") {
        many_alike(&mut say, &gather, ms(4))?;
        return Ok(all);
    }
    if std::env::args().any(|arg| arg == "sells") {
        selling(&mut say, ms(1_000))?;
        forecasts(&mut say, &gather, ms(8));
        frames(&mut say, ms(4))?;
        return Ok(all);
    }
    mix(&mut gather);
    say(
        "a day away, gathering",
        median(
            5,
            || gather.clone(),
            |sim| {
                a_day(sim, None);
            },
        ),
        ms(250),
    );
    let best = with_chars(gather.clone(), 100);
    say(
        "the longest away, gathering",
        median(5, || best.clone(), the_longest),
        ms(1_000),
    );
    let rats = |sim: &Sim| {
        Some(Command::Fight(FightCmd::Engage {
            area: sim.content.areas.names.get("woodland_edge")?,
            creature: Some(sim.content.creatures.names.get("large_rat")?),
        }))
    };
    selling(&mut say, ms(1_000))?;
    // Strong enough to fight on: one who flees at once times nothing.
    let mut fight = with_chars(busy(rats)?.sim, 40);
    mix(&mut fight);
    let again = rats(&fight);
    let (fought, slices) = a_day(&mut fight.clone(), again.as_ref());
    if fought * 2 < slices {
        return Err(format!("the day's fight ran {fought} of {slices} slices"));
    }
    say(
        "a day away, fighting",
        median(
            5,
            || fight.clone(),
            |sim| {
                a_day(sim, again.as_ref());
            },
        ),
        ms(600),
    );
    let best = with_chars(fight, 100);
    say(
        "the longest away, fighting",
        median(5, || best.clone(), the_longest),
        ms(1_000),
    );

    // The slowest first ingredient to taste, every dish still to be found.
    if let Some(&vessel) = gather.content.kitchen.vessels.first() {
        let larder = median(9, || (), |()| drop(black_box(Larder::of(&gather))));
        say("what can be come by", larder, ms(1));
        let larder = Larder::of(&gather);
        let items = gather.content.items.iter().map(|(item, _)| item);
        let taste = |item| {
            let taste = |(): &mut ()| drop(black_box(taste(&gather, &larder, vessel, &[item])));
            median(5, || (), taste)
        };
        let slowest = items.map(taste).max();
        say("a taste", slowest.unwrap_or_default(), ms(1));
    }

    forecasts(&mut say, &gather, ms(8));

    frames(&mut say, ms(4))?;
    many_alike(&mut say, &gather, ms(4))?;

    saving(&mut say, busy(felling)?)?;
    Ok(all)
}

/// A day away making a tool the character uses, kept and sold as it is made, told to
/// `say`: of such a tool each one is weighed against those in use.
/// Both may take as long as the longest absence: a day of making was never timed before.
fn selling(say: &mut impl FnMut(&str, Duration, Duration), most: Duration) -> Result<(), String> {
    let make = |sim: &Sim| {
        let action = sim.content.actions.names.get("assemble_hatchet")?;
        Some(Command::Start {
            action,
            target: None,
            until: Until::Forever,
        })
    };
    let mut kept = busy(make)?.sim;
    let content = std::sync::Arc::clone(&kept.content);
    kept.world.bank.slots = u16::MAX;
    let action = content.actions.names.get("assemble_hatchet");
    let takes = action.map_or(&[][..], |action| &content.actions.get(action).inputs);
    for input in takes {
        if let Input::Item { item, .. } = input {
            kept.world
                .grant(&content, *item, 60_000, Ql(40 * Ql::SCALE));
        }
    }
    let mut sold = kept.clone();
    let action = make(&sold).and_then(|cmd| match cmd {
        Command::Start { action, .. } => Some(action),
        _ => None,
    });
    let action = action.ok_or("no such recipe")?;
    let what = AutoSell::Below(Some(Ql::MAX));
    let set = Command::Setting(SettingCmd::AutoSell { action, what });
    let done: Result<_, Refusal> = sold.apply_to(&set, &mut Discard);
    done.map_err(|why| format!("{why:?}"))?;
    let mut ran = sold.clone();
    let (busy, slices) = a_day(&mut ran, None);
    if busy < slices || ran.world.coins == sold.world.coins {
        let coins = ran.world.coins.0;
        return Err(format!(
            "the day ran {busy} of {slices} slices, to {coins}c"
        ));
    }
    for (what, sim) in [
        ("a day away, making", &kept),
        ("a day away, selling", &sold),
    ] {
        let day = |sim: &mut Sim| {
            a_day(sim, None);
        };
        say(what, median(5, || sim.clone(), day), most);
    }
    Ok(())
}

/// A save of `full` with much of all there is in its bank, told to `say`: its
/// text, its writing and its reading back; and the first two of the most a bank can
/// hold, each stack of many qualities, in one frame's time.
fn saving(say: &mut impl FnMut(&str, Duration, Duration), mut full: Session) -> Result<(), String> {
    let ms = Duration::from_millis;
    game::shell::cheats::run(&mut full, "cheat_hoard");
    let save = |full: &Session| drop(black_box(full.save_text(None)));
    say(
        "a save, a full bank",
        median(9, || (), |()| save(&full)),
        ms(20),
    );
    let mut storage = MemoryStorage::new();
    let mut write = full.prepare_save(None);
    write.rotate = false;
    for _ in 0..2 {
        saves::write(&mut storage, &write).map_err(|e| e.to_string())?;
    }
    let stored = |storage: &mut MemoryStorage| drop(black_box(saves::write(storage, &write)));
    let took = median(9, || storage.clone(), stored);
    say("storing it, packed", took, ms(4));
    // Every ten minutes of play the save replaced is read, too, and moves.
    write.rotate = true;
    let stored = |storage: &mut MemoryStorage| drop(black_box(saves::write(storage, &write)));
    let took = median(9, || storage.clone(), stored);
    say("storing it, the old one moved", took, ms(12));
    let packed = storage.read(saves::AUTO).ok().flatten().unwrap_or_default();
    let read = |(): &mut ()| drop(black_box(pack::unpack(&packed)));
    say("unpacking it", median(9, || (), read), ms(2));
    mix(&mut full.sim);
    let took = median(
        9,
        || storage.clone(),
        |storage| {
            let text = pack::pack(&full.save_text(None));
            drop(black_box(storage.write(saves::AUTO, &text)));
        },
    );
    say("a save, mixed, and storing it", took, ms(20));
    Ok(())
}

/// Puts units of 2,000 qualities, from 5 to 95, in every stack: as many bands of them
/// as long play leaves, in each at once.
fn mix(sim: &mut Sim) {
    let mut seed = 7_u32;
    for stack in sim.world.bank.stacks.values_mut() {
        for _ in 0..2_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let ql = Ql(5 * Ql::SCALE + (seed >> 8) % (90 * Ql::SCALE));
            stack.put(1 + u64::from(seed >> 29), ql);
        }
    }
}

/// [`mix`] of the bank on the screen.
fn mix_shown(h: &mut Harness<game::Data>) {
    if let Some(shell) = h.screen_mut::<Shell>() {
        mix(&mut shell.session_mut().sim);
    }
}

/// The slowest answers to when a load and when other work ends, told to `say`, with
/// much of all there is in the bank, everything built and every skill at its best.
fn forecasts(say: &mut impl FnMut(&str, Duration, Duration), sim: &Sim, most: Duration) {
    let mut sim = sim.clone();
    let content = std::sync::Arc::clone(&sim.content);
    for (item, def) in content.items.iter() {
        let n = if def.stack { 30_000 } else { 2 };
        sim.world.grant(&content, item, n, Ql(40 * Ql::SCALE));
    }
    for (project, _) in content.projects.iter() {
        let built = &mut sim.world.projects.built;
        built.insert(project, Ql(50 * Ql::SCALE));
    }
    sim.world.skills.fill(Pts::points(99));
    mix(&mut sim);
    sim.world.activity = Activity::Idle;
    for (what, loads) in [
        ("a forecast, a load", true),
        ("a forecast, other work", false),
    ] {
        let all = content.actions.iter();
        let all = all.filter(|(_, def)| (def.kind == ActionKind::Burn) == loads);
        let slowest = all.map(|(action, _)| {
            let ask = |(): &mut ()| {
                drop(black_box(if loads {
                    load_ends(&sim, action)
                } else {
                    ends(&sim, (action, None, Until::Forever), &[])
                }));
            };
            median(3, || (), ask)
        });
        say(what, slowest.max().unwrap_or_default(), most);
    }
}

/// Half of each of the bank's stacks that sells only in bundles, turned into some.
fn bundle_all(h: &mut Harness<game::Data>) {
    let Some(shell) = h.screen_mut::<Shell>() else {
        return;
    };
    let sim = &mut shell.session_mut().sim;
    let all: Vec<_> = sim.world.bank.stacks.keys().copied().collect();
    for key in all {
        let what = Holding::Stack(key);
        let most = bundle::offer(sim, what).map_or(0, |offer| offer.most());
        let count = most.div_ceil(2);
        let make = Command::Bank(BankCmd::Bundle { what, count });
        // What is locked, or too few for a bundle, stays as it is.
        let _ = sim.apply_to(&make, &mut Discard);
    }
}

/// The pages whose frames are timed, and the clicks that lead to each.
const FRAMES: [(&str, &str); 26] = [
    ("a frame, woodcutting", "click_card_0"),
    ("a frame, a workbench", "click_card_0__sidebar_smithing"),
    ("a frame, a full bank", "click_card_0__sidebar_bank"),
    (
        "a frame, a full bank, no names",
        "click_card_0__sidebar_bank__button_62",
    ),
    ("a frame, a full pantry", "click_card_0__sidebar_pantry"),
    (
        "a frame, a full bank by name",
        "click_card_0__sidebar_bank__button_60__modal_1",
    ),
    (
        "a frame, a full bank by quality",
        "click_card_0__sidebar_bank__button_60__modal_2",
    ),
    (
        "a frame, a full bank by amount",
        "click_card_0__sidebar_bank__button_60__modal_3",
    ),
    (
        "a frame, a full bank by value",
        "click_card_0__sidebar_bank__button_60__modal_4",
    ),
    (BUNDLED, "click_card_0__sidebar_bank__button_60__modal_4"),
    (
        "a frame, a full bank, all chosen",
        "click_card_0__sidebar_bank__button_70__button_71",
    ),
    (
        "a frame, a full bank, chosen below 30",
        "click_card_0__sidebar_bank__button_70__button_73__modal_1__button_71",
    ),
    (
        "a frame, a full pantry by name",
        "click_card_0__sidebar_pantry__button_60__modal_1",
    ),
    (
        "a frame, a full pantry by quality",
        "click_card_0__sidebar_pantry__button_60__modal_2",
    ),
    (
        "a frame, a full pantry by amount",
        "click_card_0__sidebar_pantry__button_60__modal_3",
    ),
    (
        "a frame, a full pantry by value",
        "click_card_0__sidebar_pantry__button_60__modal_4",
    ),
    ("a frame, a fight", "click_sidebar_combat__creature_1"),
    ("a frame, the Almanac, a page", ALMANAC_PAGE),
    ("a frame, the Almanac, a list", ALMANAC_LIST),
    ("a frame, the Almanac, a skill", ALMANAC_SKILL),
    ("a frame, the Almanac, a place", ALMANAC_PLACE),
    ("a frame, the Almanac, a shop", ALMANAC_SHOP),
    ("a frame, 350 recipes", LONG),
    ("a frame, 350, can make", LONG_CAN_MAKE),
    ("a frame, 350, a search", LONG_SEARCH),
    ("a frame, finding a dish", DISCOVER),
];

/// The game at `page`, with what the line `what` tells of in it.
fn open_at(what: &str, page: &str) -> Result<Harness<game::Data>, String> {
    let mut h: Harness<game::Data> = game::game().harness();
    h.keys("Enter");
    if what.contains("a full") {
        h.show_debug("cheat_hoard");
        h.steps(1);
        mix_shown(&mut h);
    }
    if what == BUNDLED {
        bundle_all(&mut h);
    }
    if page == DISCOVER {
        h.show_debug("cheat_ingredients");
        h.steps(1);
    }
    if page.starts_with(LONG) {
        h.show_debug("cheat_long_list");
        h.show_debug("cheat_skill_50");
        h.show_debug("cheat_hoard");
        h.steps(3);
        mix_shown(&mut h);
    }
    h.show_debug(page);
    h.steps(30);
    if h.screen::<Shell>().is_none() {
        return Err(format!("{what}: not in the world"));
    }
    let bundles = h
        .screen::<Shell>()
        .map(|s| s.session().sim.world.bank.bundles.len());
    if what == BUNDLED && bundles.is_none_or(|n| n < 50) {
        return Err(format!("{what}: {bundles:?} bundled"));
    }
    Ok(h)
}

/// Two seconds of frames of each page, the work running, on the ground they
/// stand on in the game, told to `say` with the `most` a frame may take.
fn frames(say: &mut impl FnMut(&str, Duration, Duration), most: Duration) -> Result<(), String> {
    turn_on(Ground::new(SETTLE).reading_aside());
    for (what, page) in FRAMES {
        let mut h = open_at(what, page)?;
        let start = Instant::now();
        h.steps(120);
        say(what, start.elapsed() / 120, most);
    }
    // A page just opened goes into the ground, some of it in each of a few
    // frames: none of them may be missed on the display.
    let open = |h: &mut Harness<game::Data>| {
        h.keys("Enter");
        h.show_debug("cheat_hoard");
        h.steps(1);
        mix_shown(h);
        h.show_debug("click_card_0__sidebar_bank");
        h.steps(3);
    };
    let worst = || {
        let mut h = game::game().harness();
        open(&mut h);
        let frames = (0..60).map(|_| {
            let start = Instant::now();
            h.steps(1);
            start.elapsed()
        });
        frames.max().unwrap_or_default()
    };
    let mut times: Vec<Duration> = (0..5).map(|_| worst()).collect();
    times.sort_unstable();
    say("the worst frame, a page opened", times[2], 4 * most);
    Ok(())
}

/// A bank with everything in it and 100,000 tools besides, no two of a kind of the same
/// quality to the hundredth: 10,000 of one, the rest shared by the others.
fn with_many_alike(sim: &Sim) -> Result<(Sim, ItemId), String> {
    const MOST: usize = 10_000;
    let mut session = Session::new_game(sim.content.clone(), 7);
    session.sim = sim.clone();
    game::shell::cheats::run(&mut session, "cheat_hoard");
    let mut sim = session.sim;
    let content = sim.content.clone();
    let tools = content.items.iter().filter(|(_, def)| def.tool.is_some());
    let tools: Vec<ItemId> = tools.map(|(item, _)| item).collect();
    let most = content.items.names.get("hatchet").ok_or("no hatchet")?;
    let others: Vec<ItemId> = tools.into_iter().filter(|&item| item != most).collect();
    for n in 0..100_000 {
        let (item, nth) = if n < MOST {
            (most, n)
        } else {
            (others[n % others.len()], (n - MOST) / others.len() * 7)
        };
        let nth = u32::try_from(nth).unwrap_or(0);
        sim.world
            .grant(&content, item, 1, Ql(nth % 10_000 * (Ql::SCALE / 100)));
    }
    // The end of a command counts them.
    let count = Command::Advance { steps: 1 };
    sim.apply_to(&count, &mut Discard)
        .map_err(|e| format!("{e:?}"))?;
    let entries = sim.world.bank.instances.entries().count();
    if entries < 90_000 {
        return Err(format!("only {entries} qualities"));
    }
    Ok((sim, most))
}

/// The game with `full` as its world, `clicks` done.
fn world_of(full: &Sim, clicks: &str) -> Harness<game::Data> {
    let mut h: Harness<game::Data> = game::game().harness();
    h.keys("Enter");
    h.steps(1);
    if let Some(shell) = h.screen_mut::<Shell>() {
        shell.session_mut().sim = full.clone();
    }
    h.show_debug(clicks);
    h.steps(60);
    h
}

/// The slowest of the frames that follow.
fn worst(h: &mut Harness<game::Data>) -> Duration {
    let one = |_| {
        let start = Instant::now();
        h.steps(1);
        start.elapsed()
    };
    (0..20).map(one).max().unwrap_or_default()
}

/// The slowest frame after each click that chooses all of the bank `full`, of 100,000
/// copies, or what of it is poor, and then sells or bundles it.
fn chosen(say: &mut impl FnMut(&str, Duration, Duration), full: &Sim, most: Duration) {
    let coins = |h: &Harness<game::Data>| {
        let world = h.screen::<Shell>().map(|s| &s.session().sim.world);
        world.map_or(0, |world| world.coins.0)
    };
    for (act, does) in [("sold", 81), ("bundled", 82)] {
        for (part, first) in [("all", 0), ("the poor", 1)] {
            let mut h = world_of(full, BANK);
            let had = coins(&h);
            let mut took = [Duration::ZERO; 3];
            for (at, click) in [
                (0, "button_70".to_owned()),
                (0, "button_73".to_owned()),
                (0, "modal_1".to_owned()),
                (0, "button_79".to_owned()),
                (0, "button_73".to_owned()),
                (0, format!("modal_{first}")),
                (0, "button_71".to_owned()),
                (1, format!("button_{does}")),
                (2, "modal_0".to_owned()),
            ] {
                h.show_debug(&format!("click_{click}"));
                took[at] = took[at].max(worst(&mut h));
                if click == "button_71" && act == "sold" {
                    let start = Instant::now();
                    h.steps(120);
                    let name = format!("a frame, 100,000 copies, {part} chosen");
                    say(&name, start.elapsed() / 120, most);
                }
            }
            if act == "sold" {
                say(&format!("100,000 copies, {part} chosen"), took[0], 4 * most);
                assert!(coins(&h) > had, "nothing was sold");
            }
            say(&format!("100,000 copies, {part}, asked"), took[1], 4 * most);
            say(&format!("100,000 copies, {part} {act}"), took[2], 4 * most);
        }
    }
}

/// The frames of a bank with 100,000 copies, `most` for each, and the slowest one after
/// each click on it, which may take four times that: none is missed on the display.
fn many_alike(
    say: &mut impl FnMut(&str, Duration, Duration),
    sim: &Sim,
    most: Duration,
) -> Result<(), String> {
    let (full, item) = with_many_alike(sim)?;
    let tray = Holding::Stack(StackKey::common(item));
    let world = |clicks: &str| world_of(&full, clicks);
    let open = |h: &mut Harness<game::Data>| {
        let ctx = game::game().ctx().map_err(|e| format!("{e:?}"))?;
        let text = Text::over(&ctx, &full.content.text);
        let shell = h.screen_mut::<Shell>().ok_or("not in the world")?;
        let now = shell.session().sim.clone();
        bank::show(shell.ui_mut(), &now, tray, 8, &text);
        Ok::<_, String>(())
    };
    let steady = |h: &mut Harness<game::Data>| {
        let start = Instant::now();
        h.steps(120);
        start.elapsed() / 120
    };
    // The button of the sheet that does `what`.
    let button = |h: &Harness<game::Data>, what: Do| {
        let shell = h.screen::<Shell>().ok_or("not in the world")?;
        let PageView::Bank(view) = &shell.view().page else {
            return Err("not the bank".to_owned());
        };
        let slot = view.picked.as_ref().ok_or("nothing picked")?;
        let at = slot.does.iter().position(|&own| own == what);
        let at = at.ok_or(format!("no {what:?}"))? + 1;
        Ok(format!("click_button_{at}"))
    };
    for order in ["", "by name", "by quality", "by amount", "by value"] {
        let nth = ["", "by name", "by quality", "by amount", "by value"];
        let nth = nth.iter().position(|own| *own == order).unwrap_or(0);
        let mut h = world(BANK);
        if nth > 0 {
            h.show_debug("click_button_60");
            h.steps(10);
            h.show_debug(&format!("click_modal_{nth}"));
            let took = worst(&mut h);
            say(&format!("100,000 copies, sorting {order}"), took, 4 * most);
        }
        let took = steady(&mut h);
        say(&format!("a frame, 100,000 copies {order}"), took, most);
    }
    let mut h = world(BANK);
    open(&mut h)?;
    say("100,000 copies, a tray opened", worst(&mut h), 4 * most);
    say("a frame, a tray's sheet", steady(&mut h), most);
    let mut upgrade = world("click_card_0__sidebar_smithing__tab_improve");
    say("a frame, 100,000 to upgrade", steady(&mut upgrade), most);

    for (what, name, clicks) in [
        (Do::SellAll, "a tray sold", &[0][..]),
        (
            Do::Bundle,
            "a tray bundled",
            // All there is, then OK.
            &[4, 5][..],
        ),
    ] {
        let mut h = world(BANK);
        open(&mut h)?;
        h.steps(10);
        let had = copies(&h, item);
        let cheap = too_cheap(&h, item);
        h.show_debug(&button(&h, what)?);
        let mut took = worst(&mut h);
        for click in clicks {
            h.show_debug(&format!("click_modal_{click}"));
            took = took.max(worst(&mut h));
        }
        let left = copies(&h, item);
        // What is worth less than a copper sells only in bundles, and the one in use stays.
        let stays = match what {
            Do::SellAll => cheap + 1,
            _ => had / 2,
        };
        if left > stays {
            return Err(format!("{name}: {left} of {had} left"));
        }
        say(&format!("100,000 copies, {name}"), took, 4 * most);
    }
    chosen(say, &full, most);
    Ok(())
}

/// How many plain copies of `item` the bank of `h` has.
fn copies(h: &Harness<game::Data>, item: ItemId) -> u64 {
    let world = h.screen::<Shell>().map(|s| &s.session().sim.world);
    let all = world.map(|w| w.bank.instances.of_with(item).map(|(.., n)| n).sum());
    all.unwrap_or_default()
}

/// How many of them sell only in bundles.
fn too_cheap(h: &Harness<game::Data>, item: ItemId) -> u64 {
    let sim = h.screen::<Shell>().map(|s| &s.session().sim);
    let all = sim.map(|sim| {
        let all = sim.world.bank.instances.of_with(item);
        let cheap = |i: &Instance| trade::cheap(&sim.content, (item, i.rarity), i.ql);
        all.filter(|(_, i, _)| cheap(i)).map(|(.., n)| n).sum()
    });
    all.unwrap_or_default()
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            // Nothing is left to do if stderr is closed.
            let _ = writeln!(std::io::stderr(), "speed: {e}");
            ExitCode::from(2)
        }
    }
}
