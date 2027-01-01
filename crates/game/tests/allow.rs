//! What is switched off is never used (tickets 0660 to 0662): over every piece of
//! work, load, upgrade and plot of the game's own content that takes any of a kind,
//! live, away and in slices. And every such need opens a list of all that fits.
//!
//! `cargo test -p tarrowby-idle --test allow -- --nocapture` says how much was
//! looked at.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows how much of the content was looked at"
)]

use std::collections::BTreeSet;
use std::sync::Arc;

use game::Data;
use game::pages::need::{self, Want};
use game::pages::{self, workbench};
use game::shell::intent::{Intent, ModalOpen, PageRef, page_view};
use game::shell::modal;
use game::shell::state::UiState;
use game::text::Text;
use game::view::PageView;
use game::view::overlay::ModalBody;
use rules::allow::{self, Allow, Off, Taker};
use rules::away::AwayReport;
use rules::content::kinds::action::{ActionDef, ActionKind, Input};
use rules::event::StopReason;
use rules::farm::FarmCmd;
use rules::projects::ProjectCmd;
use rules::ranch::RanchCmd;
use rules::settings::SettingCmd;
use rules::state::{Activity, Pick, StackKey, Until};
use rules::{
    ActionId, Coins, Command, Content, Event, InstanceId, ItemId, Pts, Ql, Refusal, Sim, TagId,
    VecSink, improve, projects, save,
};
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

const MINUTE: u32 = 60 * 60;

fn game() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>, at: &str) -> T {
    value.unwrap_or_else(|e| panic!("{at}: {e:?}"))
}

/// Does `command`, and says what happened.
fn run(sim: &mut Sim, command: &Command, at: &str) -> Vec<Event> {
    let mut sink = VecSink::default();
    done(sim.apply_to(command, &mut sink), at);
    sink.events
}

/// Switches `item` of `tag` on or off for `taker`.
fn set(sim: &mut Sim, (taker, tag): (Taker, TagId), what: Allow, at: &str) {
    let allow = SettingCmd::Allow { taker, tag, what };
    run(sim, &Command::Setting(allow), at);
}

/// A world where all work is open: every skill at 100, every station and every
/// recipe, a tool of each kind and 9,000 of all that stacks, of quality 30.
fn open(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(100));
    sim.world.coins = Coins(1_000_000_000);
    sim.world.bank.slots = 10_000;
    for (item, def) in content.items.iter() {
        let n = if def.stack { 9_000 } else { 12 };
        sim.world.grant(content, item, n, ql(30));
    }
    for (project, def) in content.projects.iter() {
        if def.station.is_some() {
            sim.world.projects.built.insert(project, ql(50));
        }
    }
    let hidden = content.kitchen.hidden.iter().copied();
    sim.world.kitchen.learned.extend(hidden);
    sim.world.settings.no_upkeep = true;
    sim
}

/// The tags `inputs` ask for, with how many of each.
fn tags(inputs: &[Input]) -> Vec<(TagId, u32)> {
    let mut all: Vec<(TagId, u32)> = Vec::new();
    for input in inputs {
        if let Input::Tag { tag, count, .. } = input {
            match all.iter_mut().find(|(t, _)| t == tag) {
                Some((_, n)) => *n += count,
                None => all.push((*tag, *count)),
            }
        }
    }
    all
}

/// What `inputs` ask for by name.
fn named(inputs: &[Input]) -> BTreeSet<ItemId> {
    let names = inputs.iter().filter_map(|input| match input {
        Input::Item { item, .. } => Some(*item),
        Input::Tag { .. } => None,
    });
    names.collect()
}

/// What fits another of `kinds` than `tag`: it is used for that one, whatever is
/// said of `tag`.
fn of_others(content: &Content, tag: TagId, kinds: &[TagId]) -> BTreeSet<ItemId> {
    let others = kinds.iter().filter(|&&other| other != tag);
    let all = others.flat_map(|&other| allow::fits(content, other));
    all.copied().collect()
}

/// Leaves `n` units of the plainest thing of `tag` on and held, none of them
/// asked for by name, and 9,000 of each other one off and held, better and
/// worse. None where there is nothing to choose.
fn one_on(
    sim: &mut Sim,
    (taker, tag): (Taker, TagId),
    n: u64,
    names: &BTreeSet<ItemId>,
    at: &str,
) -> Option<(ItemId, BTreeSet<ItemId>)> {
    let content = sim.content.clone();
    let fits = allow::fits(&content, tag);
    let own = fits.iter().copied().filter(|i| !names.contains(i));
    let mut own: Vec<ItemId> = own.collect();
    // Neither the best nor the plainest: whatever picks by itself would pass it by.
    own.sort_by_key(|&i| (content.items.get(i).value, i));
    let on = *own.get(own.len() / 2).filter(|_| own.len() > 1)?;
    set(sim, (taker, tag), Allow::Nothing, at);
    set(sim, (taker, tag), Allow::Item(on, true), at);
    let off: BTreeSet<ItemId> = own.into_iter().filter(|&i| i != on).collect();
    for &item in &off {
        sim.world.bank.stacks.retain(|key, _| key.item != item);
        let half = if content.items.get(item).stack {
            4_500
        } else {
            3
        };
        sim.world.grant(&content, item, half, ql(2));
        sim.world.grant(&content, item, half, ql(95));
    }
    sim.world.bank.stacks.retain(|key, _| key.item != on);
    sim.world.bank.instances.retain(|_, i| i.item != on);
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    sim.world.grant(&content, on, n, ql(30));
    Some((on, off))
}

/// How many units and single things of `items` the bank holds.
fn count(sim: &Sim, items: &BTreeSet<ItemId>) -> u64 {
    let bank = &sim.world.bank;
    let stacks = bank.stacks.iter().filter(|(k, _)| items.contains(&k.item));
    let singles = bank.instances.values().filter(|i| items.contains(&i.item));
    stacks.map(|(_, s)| s.count).sum::<u64>() + singles.count() as u64
}

/// The stops among `events`.
fn stops(events: &[Event]) -> Vec<StopReason> {
    let why = events.iter().filter_map(|e| match e {
        Event::Stopped { why } => Some(why.clone()),
        _ => None,
    });
    why.collect()
}

/// Whether `why` is that `taker` may use no more of `tag`, and that some of
/// what is held is off.
fn says_so(why: &StopReason, by: (Taker, TagId), off: &BTreeSet<ItemId>) -> bool {
    matches!(why, StopReason::NoneAllowed(taker, tag, Off::Held(item))
        if (*taker, *tag) == by && off.contains(item))
}

/// Every action that uses any of a kind up as it is worked, with its inputs.
fn works(sim: &Sim) -> Vec<(ActionId, Vec<Input>)> {
    let content = &sim.content;
    let all = content.actions.iter().filter(|(_, def)| {
        !matches!(
            def.kind,
            ActionKind::Burn | ActionKind::Improve | ActionKind::Enchant | ActionKind::Tend
        )
    });
    let all = all.map(|(id, def)| (id, projects::inputs(content, &sim.world, def).to_vec()));
    all.filter(|(_, inputs)| !tags(inputs).is_empty()).collect()
}

/// `sim` after `long` steps in slices, and away, with why the report says it stopped.
fn otherwise(sim: &Sim, long: u32, at: &str) -> (Sim, Sim, Option<StopReason>) {
    let (mut slices, mut away) = (sim.clone(), sim.clone());
    let (one, two) = (MINUTE / 7, 3 * MINUTE + 11);
    for steps in [one, two, long - one - two] {
        run(&mut slices, &Command::Advance { steps }, at);
    }
    let seconds = u64::from(long / 60);
    run(&mut away, &Command::Away { seconds }, at);
    let mut why = None;
    for steps in [MINUTE, long - MINUTE] {
        for event in run(&mut away, &Command::CatchUp { steps }, at) {
            if let Event::AwayOver(report) = event {
                why = report.stopped.map(|(why, _)| why);
            }
        }
    }
    (slices, away, why)
}

/// With one thing on and all else off, work uses that alone, and stops and says
/// why once it is gone, or goes on without what only speeds it up: live, in slices and
/// away the same.
#[test]
fn work_never_uses_what_is_off_live_away_or_in_slices() {
    let ctx = game();
    let base = open(&ctx.game.own);
    let content = base.content.clone();
    let (mut looked, mut alone) = (0, 0);
    let mut bad: Vec<String> = Vec::new();
    for (action, inputs) in works(&base) {
        let def = content.actions.get(action);
        let kinds: Vec<TagId> = tags(&inputs).iter().map(|(tag, _)| *tag).collect();
        for (tag, each) in tags(&inputs) {
            let at = format!("{} any {}", def.id, content.tags.name(tag));
            let mut names = named(&inputs);
            names.extend(of_others(&content, tag, &kinds));
            let by = (Taker::Action(action), tag);
            let mut sim = base.clone();
            let Some((on, off)) = one_on(&mut sim, by, u64::from(each) * 3, &names, &at) else {
                alone += 1;
                continue;
            };
            let had = count(&sim, &off);
            let told: BTreeSet<ItemId> = off.union(&names).copied().collect();
            // The counts beside the need are of what is on alone.
            let held = allow::free(&sim.world.bank, on, Pick::Best);
            assert_eq!(held, u64::from(each) * 3, "{at}");
            assert_eq!(need_held(&sim, action, tag), held, "{at}: the count");
            let start = Command::Start {
                action,
                target: None,
                until: Until::Forever,
            };
            if let Err(why) = sim.check(&start) {
                bad.push(format!("{at} can't be tried: {why:?}"));
                continue;
            }
            run(&mut sim, &start, &at);
            looked += 1;
            // Whole, in slices, and away: three times a half of it is lost to misses
            // at the most, so it is over in a few minutes.
            let long = 90 * MINUTE;
            let (slices, away, last) = otherwise(&sim, long, &at);
            let events = run(&mut sim, &Command::Advance { steps: long }, &at);
            for (how, sim) in [("live", &sim), ("slices", &slices), ("away", &away)] {
                if count(sim, &off) < had {
                    bad.push(format!("{at}, {how}: used what is off"));
                }
            }
            if sim.hash() != slices.hash() {
                bad.push(format!("{at}: slices end elsewhere"));
            }
            let why = stops(&events);
            if def.without.is_some() {
                // What only speeds it up: it goes on without, and nothing stopped.
                let on = |sim: &Sim| sim.world.activity.goes_without(action);
                if !why.is_empty() || last.is_some() || !(on(&sim) && on(&away)) {
                    bad.push(format!("{at}: does not go on without"));
                }
                continue;
            }
            if !why.iter().any(|why| says_so(why, by, &told)) {
                bad.push(format!("{at}: stopped for {why:?}"));
            }
            if !last.as_ref().is_some_and(|why| says_so(why, by, &told)) {
                bad.push(format!("{at}, away: the report says {last:?}"));
            }
            if !matches!(sim.world.activity, Activity::Idle) {
                bad.push(format!("{at}: goes on"));
            }
        }
    }
    println!("{looked} needs of work tried, {alone} with nothing to choose");
    assert!(looked > 0, "nothing takes any of a kind");
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

/// What the recipe's sheet counts as held of `tag`.
fn need_held(sim: &Sim, action: ActionId, tag: TagId) -> u64 {
    let def = sim.content.actions.get(action);
    let inputs = projects::inputs(&sim.content, &sim.world, def).iter();
    let mut own = inputs.filter(|i| matches!(i, Input::Tag { tag: t, .. } if *t == tag));
    let input = own.next().unwrap_or_else(|| panic!("no such input"));
    let names = named(projects::inputs(&sim.content, &sim.world, def));
    // What it asks for by name too is counted there as well.
    let twice = names
        .iter()
        .filter(|i| allow::rule(&sim.content, &sim.world, Taker::Action(action), tag).may(**i));
    let twice: u64 = twice
        .map(|&i| allow::free(&sim.world.bank, i, Pick::Best))
        .sum();
    workbench::held(sim, action, input, Pick::Best) - twice
}

/// The same for what burns by itself in a station: the most that can go in, what
/// does, and why no more does.
#[test]
fn a_load_never_takes_what_is_off() {
    let ctx = game();
    let base = open(&ctx.game.own);
    let content = base.content.clone();
    let mut looked = 0;
    for (action, def) in content.actions.iter() {
        if def.kind != ActionKind::Burn {
            continue;
        }
        for (tag, each) in tags(&def.inputs) {
            let at = format!("{} any {}", def.id, content.tags.name(tag));
            let by = (Taker::Action(action), tag);
            let mut sim = base.clone();
            let names = named(&def.inputs);
            let Some((_, off)) = one_on(&mut sim, by, u64::from(each) * 2, &names, &at) else {
                continue;
            };
            looked += 1;
            let had = count(&sim, &off);
            assert_eq!(projects::most_units(&sim, action), 2, "{at}: the most");
            let load = Command::Project(ProjectCmd::Load { action, units: 0 });
            run(&mut sim, &load, &at);
            assert_eq!(count(&sim, &off), had, "{at}");
            let why = projects::loadable(&sim, action);
            let says = |why: &Refusal| matches!(why, Refusal::NoneAllowed(..));
            let full = why == Err(Refusal::Rule(projects::REFUSED_ROOMS_FULL));
            assert!(full || why.as_ref().is_err_and(says), "{at}: {why:?}");
            // It burns, and doesn't go in again.
            run(
                &mut sim,
                &Command::Advance {
                    steps: 11 * 60 * MINUTE,
                },
                &at,
            );
            assert_eq!(count(&sim, &off), had, "{at}, again");
            let why = projects::loadable(&sim, action);
            assert!(why.as_ref().is_err_and(says), "{at}: {why:?}");
        }
    }
    println!("{looked} needs of loads tried");
    assert!(looked > 0 || content.crops.is_empty());
}

/// Upgrading, and bringing a thing back to its best, by hand and by itself.
#[test]
fn an_upgrade_never_takes_what_is_off() {
    let ctx = game();
    let base = open(&ctx.game.own);
    let content = base.content.clone();
    let mut tried = BTreeSet::new();
    for (item, _) in content.items.iter() {
        let Some(action) = improve::action_for(&content, item) else {
            continue;
        };
        for tag in improve::every_material(&content, action) {
            let restores = improve::restores(&content, item) == Some(tag);
            let at = format!(
                "{} any {}, {}",
                content.actions.get(action).id,
                content.tags.name(tag),
                if restores { "to repair" } else { "a step" },
            );
            if tried.contains(&at) {
                continue;
            }
            let mut sim = base.clone();
            let thing = InstanceId(sim.world.next_instance);
            sim.world.grant(&content, item, 1, ql(20));
            let start = |thing| Command::Start {
                action,
                target: Some(thing),
                until: Until::Forever,
            };
            if !restores && sim.check(&start(thing)).is_err() {
                // It is made as good as it gets, and only repaired.
                continue;
            }
            let by = (Taker::Action(action), tag);
            let kinds: Vec<TagId> = improve::every_material(&content, action)
                .into_iter()
                .collect();
            let others = of_others(&content, tag, &kinds);
            let told = |off: &BTreeSet<ItemId>| off.union(&others).copied().collect();
            let Some((on, off)) = one_on(&mut sim, by, 2, &others, &at) else {
                continue;
            };
            if on == item || off.contains(&item) {
                continue;
            }
            // A command counts it among those alike: one of its own again, by its new number.
            let alike = sim.world.bank.instances.of_with(item);
            let alike: Vec<_> = alike.filter(|(_, i, _)| i.ql == ql(20)).collect();
            let [(thing, _, 1)] = alike[..] else {
                panic!("{at}: {} alike", alike.len());
            };
            let thing = sim.world.own(thing);
            let start = start(thing);
            if restores {
                let own = sim.world.bank.instances.get_mut(&thing).unwrap();
                own.best = ql(90);
            }
            let had = count(&sim, &off);
            if restores {
                let far = improve::forecast(&sim, action, Some(thing), Until::QlAtLeast(ql(90)));
                let far = far.unwrap_or_else(|| panic!("{at}: no forecast"));
                assert_eq!(
                    far.uses,
                    [(improve::Stuff::Kind(tag), 2)],
                    "{at}: the forecast"
                );
                assert_eq!(far.runs_out, Some(improve::Stuff::Kind(tag)), "{at}");
            }
            run(&mut sim, &start, &at);
            let events = run(&mut sim, &Command::Advance { steps: 60 * MINUTE }, &at);
            assert_eq!(count(&sim, &off), had, "{at}");
            let why = stops(&events);
            let said = why.iter().any(|why| says_so(why, by, &told(&off)));
            // A pass that doesn't use this kind goes on as long as it will.
            let uses = improve::profile(&content, content.actions.get(action), item);
            let uses = uses.is_some_and(|p| {
                let mut steps = p.steps.iter();
                steps.any(|s| s.uses == rules::state::ImproveStep::Material(tag))
            });
            assert!(said || !(restores || uses), "{at}: {why:?}");
            if restores {
                // By itself, as it is used: nothing is, and it says so.
                sim.world.settings.no_upkeep = false;
                let why = pages::allow::none_to_restore(&sim, item, tag);
                assert!(matches!(why, Refusal::NoneAllowed(..)), "{at}: {why:?}");
            }
            if restores || uses {
                tried.insert(at);
            }
        }
    }
    println!("{} needs of upgrades tried", tried.len());
    assert!(!tried.is_empty());
}

/// Plots, pens, troughs, the soil and the bow.
#[test]
fn what_is_no_recipe_takes_none_of_what_is_off() {
    let ctx = game();
    let mut base = open(&ctx.game.own);
    let content = base.content.clone();
    if content.crops.is_empty() {
        // The public files alone have no farm.
        return;
    }
    let none = BTreeSet::new();
    // A pen, twice what it takes.
    let (planks, _, shafts) = content.tuning.ranch.built_of.unwrap();
    for tag in [planks, shafts] {
        let mut sim = base.clone();
        let by = (Taker::Pen, tag);
        let Some((on, off)) = one_on(&mut sim, by, 1, &none, "a pen") else {
            continue;
        };
        let build = Command::Ranch(RanchCmd::BuildPen);
        let why = sim.check(&build);
        assert!(matches!(why, Err(Refusal::NoneAllowed(Taker::Pen, t, _)) if t == tag));
        let had = count(&sim, &off);
        sim.world.grant(&content, on, 5_000, ql(30));
        run(&mut sim, &build, "a pen");
        assert_eq!(count(&sim, &off), had, "a pen");
    }
    // A field.
    let more = &content.tuning.farm.fields.more[0];
    for (tag, _) in tags(&more.inputs) {
        let mut sim = base.clone();
        let (on, off) = one_on(&mut sim, (Taker::Plot, tag), 1, &none, "a field").unwrap();
        let clear = Command::Farm(FarmCmd::Clear { garden: false });
        let why = sim.check(&clear);
        assert!(
            matches!(why, Err(Refusal::NoneAllowed(Taker::Plot, ..))),
            "{why:?}"
        );
        let had = count(&sim, &off);
        sim.world.grant(&content, on, 5_000, ql(30));
        run(&mut sim, &clear, "a field");
        assert_eq!(count(&sim, &off), had, "a field");
    }
    // The soil: with compost on, a round uses what is on, then goes on without.
    let (compost, _) = content.tuning.farm.compost.unwrap();
    let mut sim = base.clone();
    let (on, off) = one_on(&mut sim, (Taker::Compost, compost), 3, &none, "the soil").unwrap();
    run(
        &mut sim,
        &Command::Farm(FarmCmd::Compost { on: true }),
        "the soil",
    );
    let had = count(&sim, &off);
    let (work, _) = content.actions.find("work_fields").unwrap();
    let start = Command::Start {
        action: work,
        target: None,
        until: Until::Forever,
    };
    run(&mut sim, &start, "the soil");
    run(
        &mut sim,
        &Command::Advance { steps: 30 * MINUTE },
        "the soil",
    );
    assert_eq!(count(&sim, &off), had, "the soil");
    assert_eq!(count(&sim, &BTreeSet::from([on])), 0, "what is on is used");
    // The troughs.
    let hay = allow::hay(&content).unwrap();
    run(&mut base, &Command::Ranch(RanchCmd::BuildPen), "a trough");
    let buy = |species| {
        Command::Ranch(RanchCmd::Buy {
            pen: 0,
            species,
            female: true,
        })
    };
    let mut sold = content.species.iter().map(|(id, _)| buy(id));
    let ewe = sold.find(|buy| base.check(buy).is_ok()).unwrap();
    run(&mut base, &ewe, "a trough");
    let mut sim = base.clone();
    sim.world.ranch.pens[0].trough = 0;
    let (_, off) = one_on(&mut sim, (Taker::Trough, hay), 2, &none, "a trough").unwrap();
    let had = count(&sim, &off);
    run(
        &mut sim,
        &Command::Ranch(RanchCmd::Feed { pen: None }),
        "a trough",
    );
    assert_eq!(count(&sim, &off), had, "a trough");
    // The bow.
    let arrow = allow::arrow(&content).unwrap();
    let mut sim = base.clone();
    let (on, off) = one_on(&mut sim, (Taker::Bow, arrow), 4, &none, "the bow").unwrap();
    let next = rules::combat::volley::arrow(&content, &sim.world);
    assert_eq!(next.map(|key| key.item), Some(on), "the bow");
    assert_eq!(rules::combat::volley::arrows(&content, &sim.world), 4);
    sim.world.bank.stacks.retain(|key, _| key.item != on);
    assert_eq!(rules::combat::volley::arrow(&content, &sim.world), None);
    assert!(count(&sim, &off) > 0);
}

/// Who takes any of what, over the whole content.
fn takers(content: &Content) -> Vec<(Taker, TagId)> {
    let actions = content.actions.iter().map(|(id, _)| Taker::Action(id));
    let others = [
        Taker::Plot,
        Taker::Pen,
        Taker::Compost,
        Taker::Trough,
        Taker::Bow,
        Taker::Hearth,
    ];
    let all = actions.chain(others);
    let tags = content.items_with_tag.keys();
    all.flat_map(|by| tags.clone().map(move |&tag| (by, tag)))
        .filter(|(by, tag)| by.takes(content, *tag))
        .collect()
}

/// Kinds that hold one thing alone: there is nothing to choose, and the need
/// leads to where it is had.
const ONE_ALONE: [&str; 5] = ["bowstring", "clay", "lacing", "shaft", "stone"];

/// A click on every need by a tag opens a list with everything that fits, held or
/// not, and each thing there leads to where it is had.
#[test]
fn every_need_by_a_tag_opens_a_list_of_all_that_fits() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    let mut seen = BTreeSet::new();
    let mut alone = BTreeSet::new();
    let mut lists = 0;
    for sim in [Sim::new(content.clone(), 1), open(&content)] {
        for (by, tag) in takers(&content) {
            let name = content.tags.name(tag);
            let at = format!("{by:?} any {name}");
            let fits = allow::fits(&content, tag);
            let want = Want::Tag(tag, by);
            assert_eq!(Want::from_hit(want.hit()), Some(want), "{at}");
            let words = pages::some_of(&content, tag, &text);
            assert!(!words.starts_with("any "), "{at}: tag.{name}.some");
            if fits.len() == 1 {
                alone.insert(name);
                assert!(want.source(&sim).is_some(), "{at}");
                continue;
            }
            let go = need::go(&sim, want.hit());
            let open = ModalOpen::Allow(by, tag);
            assert_eq!(go, Some(Intent::Modal(open.clone())), "{at}");
            let view = game::shell::modal::build(&open, &sim, &text, &fmt);
            let ModalBody::Allow(list) = view.body else {
                panic!("{at}: another window");
            };
            let told: BTreeSet<&str> = list.rows.iter().map(|r| r.need.want.as_str()).collect();
            let ids: Vec<String> = fits
                .iter()
                .map(|&i| format!("item.{}", content.items.get(i).id))
                .collect();
            assert_eq!(told.len(), fits.len(), "{at}: what fits is left out");
            assert!(ids.iter().all(|id| told.contains(id.as_str())), "{at}");
            assert_eq!(list.onlys.len(), list.rows.len(), "{at}");
            for (row, act) in list.rows.iter().zip(&list.acts) {
                assert!(row.need.leads(), "{at}: {} leads nowhere", row.name);
                let mut sim = sim.clone();
                done(sim.apply(act), &at);
            }
            lists += 1;
            seen.insert(name.to_owned());
        }
    }
    println!("{lists} lists of {} kinds: {seen:?}", seen.len());
    assert!(lists > 0);
    assert!(
        alone.iter().all(|n| ONE_ALONE.contains(n)) || !game::has_private_files(),
        "{alone:?}"
    );
}

/// What a list of recipes says of one with something off: how many of its
/// ingredients there are, and whether it can be made.
#[test]
fn the_recipe_list_counts_what_may_be_used() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let base = open(&content);
    let mut long = 0;
    for (action, inputs) in works(&base) {
        let def = content.actions.get(action);
        let names = named(&inputs);
        for (tag, _) in tags(&inputs) {
            let at = &def.id;
            let mut sim = base.clone();
            if one_on(&mut sim, (Taker::Action(action), tag), 0, &names, at).is_none() {
                continue;
            }
            let Some(place) = pages::source::place_of_work(&sim, action) else {
                continue;
            };
            let mut ui = UiState::on(PageRef::Bank);
            game::shell::guide::go_to(&mut ui, &sim, &place);
            let PageView::Workbench(view) = page_view(&ui.page, &text, &sim, &ui) else {
                continue;
            };
            let detail = view.detail.as_ref().unwrap_or_else(|| panic!("{at}"));
            assert_eq!(&detail.action, at);
            assert!(!detail.button.enabled, "{at} can be made");
            let own = content.tags.name(tag);
            let own = detail
                .inputs
                .iter()
                .find(|i| i.need.want == format!("tag.{own}"));
            let own = own.unwrap_or_else(|| panic!("{at}: no line"));
            assert!(
                own.missing && own.need.chosen && own.held == "0",
                "{at}: {own:?}"
            );
            let lack = detail
                .lack
                .as_ref()
                .unwrap_or_else(|| panic!("{at}: no way"));
            assert!(lack.choice, "{at}: the way to the list");
            let Some(row) = view.place(at).and_then(|n| view.recipe(n.into())) else {
                continue;
            };
            assert!(row.locked, "{at}");
            if let Some(held) = &row.held {
                long += 1;
                let n = detail.inputs.len();
                assert_eq!(held, &format!("{}/{n}", n - 1), "{at}");
            }
            // Only what can be made: it is not there.
            ui.bench.can_make = true;
            let page = page_view(&ui.page, &text, &sim, &ui);
            if let PageView::Workbench(view) = page
                && view.filters.is_some()
            {
                assert_eq!(view.place(at), None, "{at}: Can make");
            }
        }
    }
    println!("{long} rows of long lists");
}

/// Fuel is one choice for the whole game; the other kinds are each recipe's own
/// until the player says it holds everywhere, and each has its own again after.
#[test]
fn fuel_is_one_choice_and_the_others_are_each_recipes_own() {
    let ctx = game();
    let mut sim = open(&ctx.game.own);
    let content = sim.content.clone();
    let all = takers(&content);
    let of = |tag: TagId| {
        let all = all.iter().filter(move |(_, t)| *t == tag);
        all.map(|(by, _)| *by).collect::<Vec<_>>()
    };
    let may = |sim: &Sim, by, tag, item| allow::rule(&content, &sim.world, by, tag).may(item);
    let fuel = content.tags.get("fuel").unwrap();
    let (log, _) = content.items.find("log_birch").unwrap();
    let burn = of(fuel);
    assert!(burn.len() > 1);
    set(&mut sim, (burn[0], fuel), Allow::Item(log, false), "fuel");
    for by in &burn {
        assert!(!may(&sim, *by, fuel, log), "{by:?}");
    }
    let everywhere = SettingCmd::Allow {
        taker: burn[0],
        tag: fuel,
        what: Allow::Everywhere(false),
    };
    assert_eq!(
        sim.check(&Command::Setting(everywhere)),
        Err(Refusal::Unknown)
    );
    set(&mut sim, (burn[1], fuel), Allow::AtFirst, "fuel");
    assert!(sim.world.settings.allow.is_empty());
    // A log for planks is another matter than a log for the fire.
    let logs = content.tags.get("log").unwrap();
    let takers = of(logs);
    let [one, other] = takers[..2] else {
        return;
    };
    let (oak, _) = content.items.find("log_oak").unwrap();
    set(&mut sim, (one, logs), Allow::Item(log, false), "logs");
    set(&mut sim, (other, logs), Allow::Item(oak, false), "logs");
    assert!(may(&sim, burn[0], fuel, log));
    assert!(!may(&sim, one, logs, log) && may(&sim, other, logs, log));
    set(&mut sim, (one, logs), Allow::Everywhere(true), "logs");
    for by in &takers {
        assert!(!may(&sim, *by, logs, log) && may(&sim, *by, logs, oak));
    }
    // The way back: each has what it had.
    set(&mut sim, (other, logs), Allow::Everywhere(false), "logs");
    assert!(!may(&sim, one, logs, log) && may(&sim, one, logs, oak));
    assert!(may(&sim, other, logs, log) && !may(&sim, other, logs, oak));
}

/// What burns and is worth more than a log is off until it is asked for, in a new
/// game and in an old save.
#[test]
fn charcoal_is_a_fuel_only_where_it_is_asked_for() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let sim = Sim::new(content.clone(), 1);
    let fuel = content.tags.get("fuel").unwrap();
    let asked: BTreeSet<&str> = content
        .items
        .iter()
        .filter(|(_, def)| def.asked.contains(&fuel))
        .map(|(_, def)| def.id.as_str())
        .collect();
    assert!(asked.contains("charcoal"));
    let rule = allow::rule(&content, &sim.world, Taker::Any, fuel);
    for (item, def) in content.items.iter() {
        let on = def.tags.contains(&fuel) && !asked.contains(def.id.as_str());
        assert_eq!(rule.may(item), on, "{}", def.id);
        // Whatever has a heat of its own is a fuel.
        assert!(def.fuel.is_none() || def.tags.contains(&fuel), "{}", def.id);
    }
    // Nothing else is ever off by itself.
    for (_, def) in content.items.iter() {
        assert!(def.asked.iter().all(|tag| *tag == fuel), "{}", def.id);
    }
}

/// No work makes more fuel than it burns out of fuel alone, or a fire would pay
/// for itself.
#[test]
fn no_fuel_is_made_out_of_fuel_alone() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let fuel = content.tags.get("fuel").unwrap();
    let burns = |item: ItemId| content.items.get(item).tags.contains(&fuel);
    let only = |tag: TagId| allow::fits(&content, tag).iter().all(|&i| burns(i));
    let mut seen = 0;
    let gains = |def: &ActionDef| {
        let made = def.outputs.iter().filter(|o| burns(o.item));
        let made: u32 = made.map(|o| o.count.0 + o.count.1).sum();
        let all = def.inputs.iter().all(|input| match input {
            Input::Item { item, .. } => burns(*item),
            Input::Tag { tag, .. } => only(*tag),
        });
        let spent = def.inputs.iter().map(|input| match input {
            Input::Item { count, .. } | Input::Tag { count, .. } => 2 * count,
        });
        (made, all && !def.inputs.is_empty() && made > spent.sum())
    };
    for (_, def) in content.actions.iter() {
        let (made, bad) = gains(def);
        seen += u32::from(made > 0);
        assert!(!bad, "{} makes fuel out of fuel", def.id);
    }
    assert!(seen > 0);
}

/// `sim`, saved.
fn saved(sim: &Sim) -> String {
    save::to_text(sim, &game::made(), &save::SaveMeta::default())
}

/// The save `text`, loaded.
fn loaded(content: &Arc<Content>, text: &str) -> Sim {
    done(save::from_text(content.clone(), text), "a load").0
}

/// An old save has nothing switched off; what was said comes back; what the
/// content has no more is left out.
#[test]
fn a_choice_is_saved_and_an_old_save_has_none() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = open(&content);
    let plain = saved(&sim);
    assert!(
        !plain.contains("\"allow\""),
        "a world that said nothing saves as before"
    );
    let fuel = content.tags.get("fuel").unwrap();
    let logs = content.tags.get("log").unwrap();
    let (birch, _) = content.items.find("log_birch").unwrap();
    let (coal, _) = content.items.find("charcoal").unwrap();
    let (oak, _) = content.items.find("log_oak").unwrap();
    let (shaft, _) = content.actions.find("carve_shaft").unwrap();
    let by = Taker::Action(shaft);
    set(
        &mut sim,
        (Taker::Any, fuel),
        Allow::Item(birch, false),
        "fuel",
    );
    set(
        &mut sim,
        (Taker::Any, fuel),
        Allow::Item(coal, true),
        "fuel",
    );
    set(&mut sim, (by, logs), Allow::Item(oak, false), "logs");
    let text = saved(&sim);
    let back = loaded(&content, &text);
    assert_eq!(back.world.settings.allow, sim.world.settings.allow);
    // The birch is gone from the game, and so is the recipe.
    let odd = text.replace("\"log_birch\"", "\"log_gone\"");
    let odd = odd.replace("action:carve_shaft", "action:carve_gone");
    let back = loaded(&content, &odd);
    let rule = allow::rule(&content, &back.world, Taker::Any, fuel);
    assert!(rule.may(birch) && rule.may(coal) && rule.chosen());
    assert!(!allow::rule(&content, &back.world, by, logs).chosen());
}

/// Whether the player knows why, in the words the game stops with.
#[test]
fn the_stop_says_what_is_switched_off() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let mut sim = open(&content);
    let fuel = content.tags.get("fuel").unwrap();
    let (birch, _) = content.items.find("log_birch").unwrap();
    sim.world.bank.stacks.clear();
    sim.world.grant(&content, birch, 50, ql(20));
    set(
        &mut sim,
        (Taker::Any, fuel),
        Allow::Item(birch, false),
        "fuel",
    );
    let rule = allow::rule(&content, &sim.world, Taker::Any, fuel);
    let why = rule.lacking(&sim.world.bank, Pick::Best);
    assert_eq!(
        pages::refusal_text(&sim, &why, &text),
        "No allowed fuel left. Birch log is switched off"
    );
    set(&mut sim, (Taker::Any, fuel), Allow::Nothing, "fuel");
    let rule = allow::rule(&content, &sim.world, Taker::Any, fuel);
    let why = rule.lacking(&sim.world.bank, Pick::Best);
    assert_eq!(
        pages::refusal_text(&sim, &why, &text),
        "You switched off all fuel"
    );
    // A rare one is never taken, on or off, and never said to be off.
    let rare = StackKey {
        rarity: rules::state::Rarity::Rare,
        ..StackKey::common(birch)
    };
    assert_eq!(allow::free(&sim.world.bank, birch, Pick::Best), 50);
    sim.world.bank.stacks.clear();
    let one = sim.world.bank.stacks.entry(rare).or_default();
    one.put(5, ql(90));
    assert_eq!(allow::free(&sim.world.bank, birch, Pick::Best), 0);
}

/// "Only this" leaves that one on and nothing else, whatever was on before, and is
/// one command: work never sees an empty choice, whenever it is clicked.
#[test]
fn only_this_never_stops_the_work_under_way() {
    let ctx = game();
    let base = open(&ctx.game.own);
    let content = base.content.clone();
    let fuel = content.tags.get("fuel").unwrap();
    let (action, _) = content.actions.find("smelt_tin").unwrap();
    let by = (Taker::Action(action), fuel);
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    let long = base.plan(action, None).unwrap().steps;
    let charcoal = content.items.find("charcoal").unwrap().0;
    let birch = content.items.find("log_birch").unwrap().0;
    for only in [charcoal, birch] {
        for at in 0..200 {
            let mut sim = base.clone();
            set(&mut sim, by, Allow::Item(charcoal, at % 2 == 0), "fuel");
            run(&mut sim, &start, "tin");
            let steps = 1 + at * long / 100;
            run(&mut sim, &Command::Advance { steps }, "tin");
            set(&mut sim, by, Allow::Only(only), "fuel");
            let rule = allow::rule(&content, &sim.world, by.0, fuel);
            let on = allow::fits(&content, fuel).iter().filter(|i| rule.may(**i));
            assert_eq!(on.collect::<Vec<_>>(), [&only]);
            assert!(rule.only(only));
            let others = allow::fits(&content, fuel).iter().copied();
            let others: BTreeSet<ItemId> = others.filter(|&i| i != only).collect();
            let had = count(&sim, &others);
            let events = run(&mut sim, &Command::Advance { steps: 5 * long }, "tin");
            assert_eq!(stops(&events), [], "after {steps} steps");
            assert!(!sim.world.activity.is_idle());
            assert_eq!(count(&sim, &others), had);
            set(&mut sim, by, Allow::AtFirst, "fuel");
            assert!(!allow::rule(&content, &sim.world, by.0, fuel).chosen());
        }
    }
}

/// The words and the way of a need there is too little of: to where it is had while
/// nothing that is off would help, else to the list. A lock is told before what is
/// off by itself.
#[test]
fn what_lacks_leads_to_where_it_is_had_unless_the_list_would_help() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let fuel = content.tags.get("fuel").unwrap();
    let (action, _) = content.actions.find("smelt_tin").unwrap();
    let want = Want::Tag(fuel, Taker::Action(action));
    let (birch, _) = content.items.find("log_birch").unwrap();
    let (charcoal, _) = content.items.find("charcoal").unwrap();
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.bank.stacks.clear();
    let lacks = |sim: &Sim| need::go(sim, need::plain(sim, want, true, &text).hit);
    let list = Some(Intent::Modal(ModalOpen::Allow(Taker::Action(action), fuel)));
    assert!(matches!(lacks(&sim), Some(Intent::Go(_))));
    // With enough of it the list is a click away.
    let there = need::plain(&sim, want, false, &text);
    assert_eq!(need::go(&sim, there.hit), list);
    // Logs kept back by their lock: the player switched nothing off.
    sim.world.grant(&content, birch, 9, ql(20));
    sim.world.grant(&content, charcoal, 9, ql(20));
    for (key, stack) in &mut sim.world.bank.stacks {
        stack.locked = key.item == birch;
    }
    let why = |sim: &Sim| {
        let rule = allow::rule(&content, &sim.world, Taker::Any, fuel);
        let why = rule.lacking(&sim.world.bank, Pick::Best);
        pages::refusal_text(sim, &why, &text)
    };
    assert_eq!(why(&sim), "Birch log is locked");
    // Only charcoal is held, which is off by itself.
    sim.world.bank.stacks.retain(|key, _| key.item == charcoal);
    assert_eq!(lacks(&sim), list);
    assert_eq!(why(&sim), "No allowed fuel left. Charcoal is switched off");
}

/// The files of the rules that may read which items have a tag without asking `allow::Rule`
/// what the player lets be used, and why. Whatever uses something up by its tag
/// is no reason: it asks the rule.
const READS_TAGS: [(&str, &str); 15] = [
    ("allow.rs", "the rule itself"),
    (
        "body.rs",
        "whether a meal is a dish or a drink, which says how long it lasts",
    ),
    ("content/", "the content as it is built and checked"),
    ("cheat.rs", "the tools give things"),
    (
        "bots.rs",
        "what a bot goes and gets, and what it only sells; what it uses is the work's to take",
    ),
    ("buffs.rs", "the best bed is slept in, not used up"),
    (
        "fires.rs",
        "whether a thing burns: a hearth's fuel is named",
    ),
    (
        "improve.rs",
        "what a forecast copies of the bank; each step asks the rule",
    ),
    (
        "kitchen.rs",
        "what a mix comes to: the player put each thing in it",
    ),
    (
        "projects.rs",
        "what comes back of a lower grade; what is laid asks the rule",
    ),
    (
        "rarity/pass.rs",
        "a wishbone, asked for by a click; rare units, picked one by one",
    ),
    (
        "rarity/sure.rs",
        "what a sure material, picked by the player, stands for",
    ),
    ("settings.rs", "whether a choice of quality or a pin fits"),
    (
        "work/ends.rs",
        "the least quality asked of what a plan took; the plan asked the rule",
    ),
    (
        "work/plan.rs",
        "what it copies of the bank; each input asks the rule",
    ),
];

/// How many times a file on that list may, so that a new place there is looked at too.
const TIMES: [(&str, usize); 11] = [
    ("body.rs", 1),
    ("bots.rs", 4),
    ("buffs.rs", 1),
    ("fires.rs", 1),
    ("improve.rs", 1),
    ("projects.rs", 1),
    ("rarity/pass.rs", 3),
    ("rarity/sure.rs", 1),
    ("settings.rs", 2),
    ("work/ends.rs", 1),
    ("work/plan.rs", 2),
];

#[test]
fn whoever_takes_any_of_a_kind_asks_the_rule() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../rules/src");
    let mut folders = vec![src.clone()];
    let mut bad = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&src).unwrap().to_string_lossy();
            let name = name.replace('\\', "/");
            let text = std::fs::read_to_string(&path).unwrap();
            let reads = |line: &&str| {
                let ways = [".tags.contains(", ".tags.iter()", "items_with_tag"];
                ways.iter().any(|way| line.contains(way))
            };
            let n = text.lines().filter(reads).count();
            let known = READS_TAGS.iter().any(|(own, _)| name.starts_with(own));
            let most = TIMES.iter().find(|(own, _)| *own == name);
            let most = most.map_or(if known { usize::MAX } else { 0 }, |(_, most)| *most);
            if n > most {
                bad.push(format!("{name}: {n} times, {most} known"));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "these read tags themselves; what is used up asks `allow::rule`: {bad:?}"
    );
}

/// The away report says "allowed" of what was there and switched off, and only
/// then.
#[test]
fn the_away_report_tells_of_a_repair_whose_material_is_off() {
    let ctx = game();
    let mut sim = open(&ctx.game.own);
    let content = sim.content.clone();
    let mut all = content.items.iter();
    let found = all.find_map(|(item, _)| {
        let tag = improve::restores(&content, item)?;
        let by = Taker::Action(improve::action_for(&content, item)?);
        (allow::fits(&content, tag).len() > 1).then_some((item, tag, by))
    });
    let Some((item, tag, by)) = found else { return };
    let line = |sim: &Sim| {
        let report = AwayReport {
            cant_restore: [(item, tag)].into(),
            ..AwayReport::default()
        };
        let text = Text::of(&ctx);
        let open = ModalOpen::Away(Box::new(report));
        let view = modal::build(&open, sim, &text, &game::fmt::Fmt::of(&ctx));
        let ModalBody::Away(away) = view.body else {
            panic!("no report")
        };
        let mut lines = away.summary.into_iter();
        lines.find(|l| l.contains("needs repair")).unwrap()
    };
    assert!(!line(&sim).contains("allowed"), "{}", line(&sim));
    set(&mut sim, (by, tag), Allow::Nothing, "a repair");
    assert!(
        line(&sim).contains("you have no allowed "),
        "{}",
        line(&sim)
    );
}

/// The window says what its switches hold for: two choices, one of them lit, and a click on
/// the other changes it. Fuel is one choice, and says so (ticket 0727).
#[test]
fn the_window_says_what_its_switches_hold_for() {
    let ctx = game();
    let mut sim = open(&ctx.game.own);
    let content = sim.content.clone();
    let text = Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    let list = |sim: &Sim, by, tag| {
        let view = game::shell::modal::build(&ModalOpen::Allow(by, tag), sim, &text, &fmt);
        let ModalBody::Allow(list) = view.body else {
            panic!("another window");
        };
        (list, view.buttons)
    };
    let holds = |list: &game::view::overlay::AllowView| -> Vec<bool> {
        list.scopes.iter().map(|b| b.lit).collect()
    };
    for (by, tag) in takers(&content) {
        let (list, buttons) = list(&sim, by, tag);
        let at = format!("{by:?} any {}", content.tags.name(tag));
        assert!(buttons.iter().any(|b| b.label == "Reset"), "{at}");
        if allow::for_all(&content, tag) {
            assert!(
                list.scopes.is_empty() && list.about.contains("all recipes"),
                "{at}"
            );
            continue;
        }
        assert_eq!(
            (list.head.as_str(), list.about.as_str()),
            ("Applies To", ""),
            "{at}"
        );
        assert_eq!(holds(&list), [true, false], "{at}");
        if matches!(by, Taker::Action(_)) {
            assert_eq!(list.scopes[0].label, "This Recipe", "{at}");
            assert_eq!(list.scopes[1].label, "All Recipes", "{at}");
        }
    }
    let logs = content.tags.get("log").unwrap();
    let (shaft, _) = content.actions.find("carve_shaft").unwrap();
    let by = Taker::Action(shaft);
    for (press, then) in [(1, [false, true]), (0, [true, false])] {
        let Intent::Run(command) = list(&sim, by, logs).0.scope_opens[press].clone() else {
            panic!("a choice changes a setting");
        };
        run(&mut sim, &command, "a click");
        assert_eq!(holds(&list(&sim, by, logs).0), then);
        assert_eq!(allow::everywhere(&content, &sim.world, logs), then[1]);
    }
}
