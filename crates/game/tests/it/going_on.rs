//! In the game's own content too, whatever a player has under way, nothing ends
//! without a word: every kind of work, dishes to find, builds, rounds of the
//! grove, the pens and the fields, roads, worn things brought back and fights,
//! with a pet about to come in each skill, started one over the other
//! (`rules/tests/going_on.rs` has the rule and the case it comes from).

use rules::combat::FightCmd;
use rules::content::kinds::action::{ActionKind, Input};
use rules::event::StopReason;
use rules::farm::{self, FarmCmd};
use rules::grove::GroveCmd;
use rules::hunt::camps::CampCmd;
use rules::kitchen::{self, KitchenCmd, Vessel};
use rules::ranch::RanchCmd;
use rules::settings::SettingCmd;
use rules::state::{Activity, Rarity, Until};
use rules::units::{Coins, Pts, Ql};
use rules::{ActionId, AreaId, Command, Event, InstanceId, ItemId, Sim, Steps, VecSink, work};
use shuyi::core::timer::Countdown;
use shuyi::core::{SimRng, TurnRules};

/// A player of `level` in everything, with some of everything.
fn world(level: u32, seed: u64) -> Sim {
    let data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(data.own, seed);
    sim.world.skills.fill(Pts::points(level));
    sim.world.bank.slots = 400;
    let content = sim.content.clone();
    for (item, def) in content.items.iter() {
        if def.stack {
            sim.world.bank.put(item, Rarity::Common, 60, Ql(300_000));
        } else if def.tool.is_some() {
            sim.world.grant(&content, item, 1, Ql(300_000));
        }
    }
    ranch(&mut sim);
    // Every skill's pet comes within the first hours of its work.
    let sure = content.tuning.pets.certain().0;
    for (n, &skill) in (0u64..).zip(content.pets.keys()) {
        let worked = Steps(sure - (1 + n % 5) * 20_000);
        sim.world.pets.worked.insert(skill, worked);
    }
    sim
}

/// The pens `sim` can build, a kind of animal in each, stores half full.
fn ranch(sim: &mut Sim) {
    let content = sim.content.clone();
    let kinds: Vec<_> = content.species.iter().filter(|(_, s)| s.sold).collect();
    sim.world.coins = Coins(100_000_000);
    let mut run = |cmd| sim.apply(&Command::Ranch(cmd)).is_ok();
    for (pen, (species, _)) in (0u8..).zip(kinds) {
        run(RanchCmd::BuildPen);
        for female in [true, false, true] {
            run(RanchCmd::Buy {
                pen,
                species,
                female,
            });
        }
    }
    // A beast goes along to the fights.
    let beasts = content.species.iter().filter(|(_, s)| s.beast.is_some());
    for (species, def) in beasts.take(1) {
        sim.world.ranch.trust.insert(species, def.trust);
    }
    let steps = 6 * 216_000;
    let _ = sim.apply_to(&Command::Advance { steps }, &mut VecSink::default());
    let mut animals = sim.world.ranch.animals.iter();
    let beast = animals.rfind(|(_, a)| a.home == rules::ranch::DEN);
    let animal = beast.map(|(id, _)| *id);
    let along = Command::Ranch(RanchCmd::Beside { animal });
    let _ = sim.apply_to(&along, &mut VecSink::default());
}

fn action(sim: &Sim, action: ActionId) -> Command {
    let def = sim.content.actions.get(action);
    let herd = def.herd.as_ref().is_some_and(|h| !h.rounds);
    let road = sim.content.road_of(action).is_some();
    let errand = !herd && !road && matches!(def.kind, ActionKind::Build | ActionKind::Tend);
    let until = if errand { Until::Due } else { Until::Forever };
    Command::Start {
        action,
        target: None,
        until,
    }
}

/// The one of `all` that `rng` picks.
fn pick<T: Copy>(rng: &mut SimRng, all: &[T]) -> Option<T> {
    let n = u32::try_from(all.len()).ok().filter(|n| *n > 0)?;
    all.get(usize::try_from(rng.next_u32() % n).ok()?).copied()
}

/// Something a player may do; often refused, and what is under way goes on then.
fn play(sim: &mut Sim, rng: &mut SimRng) -> Option<Command> {
    let content = sim.content.clone();
    let of = |f: &dyn Fn(ActionId) -> bool| -> Vec<ActionId> {
        content.actions.names.ids().filter(|a| f(*a)).collect()
    };
    let def = |a: ActionId| content.actions.get(a);
    match rng.next_u32() % 18 {
        // Into a camp, whatever is under way.
        17 => Some(Command::Camp(CampCmd::Clear)),
        // The rounds of the pens; an animal goes while it is looked after.
        11 => Some(action(sim, content.tuning.ranch.rounds?)),
        12 => {
            let all: Vec<_> = sim.world.ranch.animals.keys().copied().collect();
            let animal = pick(rng, &all)?;
            Some(Command::Ranch(RanchCmd::Sell { animal }))
        }
        // Something sown in every plot, a round of what is due there, or the
        // fields or the garden for hours.
        13 => {
            let crops: Vec<_> = content.crops.names.ids().collect();
            for plot in 0..16 {
                let crop = pick(rng, &crops);
                let plan = Command::Farm(FarmCmd::Plan { plot, crop });
                let _ = sim.apply_to(&plan, &mut VecSink::default());
            }
            None
        }
        14 => Some(action(sim, farm::round(sim)?)),
        15 => Some(Command::Start {
            action: farm::work_of(&content, rng.next_u32().is_multiple_of(2))?,
            target: None,
            until: Until::Forever,
        }),
        16 => {
            let all = of(&|a| content.road_of(a).is_some() && sim.check(&action(sim, a)).is_ok());
            Some(action(sim, pick(rng, &all)?))
        }
        0 | 1 => {
            let all = of(&|a| sim.check(&action(sim, a)).is_ok());
            Some(action(sim, pick(rng, &all)?))
        }
        2 => {
            let all = of(&|a| def(a).seeks.is_some() || def(a).face.is_some());
            Some(action(sim, pick(rng, &all)?))
        }
        3 | 4 => {
            let all = of(&|a| def(a).hidden && !kitchen::knows(&content, &sim.world, a));
            let dish = def(pick(rng, &all)?);
            let mut items: Vec<ItemId> = Vec::new();
            for input in &dish.inputs {
                let item = match input {
                    Input::Item { item, .. } => Some(*item),
                    Input::Tag { tag, .. } => {
                        let of = content.items_with_tag.get(tag)?;
                        of.iter().copied().find(|i| !items.contains(i))
                    }
                };
                items.extend(item);
            }
            let vessel = Vessel::of(dish);
            Some(Command::Kitchen(KitchenCmd::Cook { vessel, items }))
        }
        5 => {
            let worn: Vec<InstanceId> = sim.world.bank.instances.keys().copied().collect();
            let id = pick(rng, &worn)?;
            let held = sim.world.bank.instances.get_mut(&id)?;
            held.ql = Ql(held.best.0.saturating_sub(90_000));
            let (item, best) = (held.item, held.best);
            Some(Command::Start {
                action: rules::improve::action_for(&content, item)?,
                target: Some(id),
                until: Until::QlAtLeast(best),
            })
        }
        6 => {
            let trees = of(&|a| def(a).kind == ActionKind::Grow);
            for place in 0..4 {
                let wood = pick(rng, &trees);
                let wish = GroveCmd::Wish { place, wood };
                let _ = sim.apply_to(&Command::Grove(wish), &mut VecSink::default());
            }
            Some(action(sim, rules::grove::round(&content)?))
        }
        7 => {
            let areas: Vec<AreaId> = content.areas.names.ids().collect();
            sim.world.hunt.camps.next = Countdown::new(600);
            Some(Command::Fight(FightCmd::Engage {
                area: pick(rng, &areas)?,
                creature: None,
            }))
        }
        // The bank is full to its last slot, or has room again.
        8 | 9 => {
            let used = sim.world.bank.used(&content);
            sim.world.bank.slots = if sim.world.bank.slots == 400 {
                used
            } else {
                400
            };
            None
        }
        _ => Some(Command::Setting(SettingCmd::MineVeins(
            rng.next_u32().is_multiple_of(2),
        ))),
    }
}

/// Why `set`, what the player had going, may have ended as it did for `why`.
fn may_end(sim: &Sim, set: &Activity, why: &StopReason) -> bool {
    let Activity::Working(was) = set else {
        return true;
    };
    // Asked for once, or for as long as there is some of it to do.
    if work::is_errand(&sim.world, set) || was.target.is_some() || was.until == Until::Due {
        return true;
    }
    let can = work::again(sim, set).is_some_and(|c| sim.check(&c).is_ok());
    *why != StopReason::UntilMet && !can
}

#[test]
fn no_work_of_the_games_own_ends_without_a_word() {
    let (mut kept_on, mut ended) = (0, 0);
    for seed in 0..16 {
        let level = [1, 15, 40, 90][usize::try_from(seed % 4).unwrap()];
        let mut sim = world(level, seed);
        let mut rng = SimRng::stream(seed, "going_on");
        for _ in 0..14 {
            if let Some(command) = play(&mut sim, &mut rng) {
                let _ = sim.apply_to(&command, &mut VecSink::default());
            }
            // Often the next thing comes before this one is done.
            let long = rng.next_u32().is_multiple_of(4);
            let steps = 1 + rng.next_u32() % if long { 400_000 } else { 900 };
            let now = &sim.world.activity;
            let busy = !matches!(now, Activity::Idle | Activity::Dead { .. });
            let set = sim.world.waiting().last().unwrap_or(now).clone();
            let mut sink = VecSink::default();
            let done = sim.apply_to(&Command::Advance { steps }, &mut sink);
            done.unwrap_or_else(|why| panic!("{why:?}"));
            if !busy || !sim.world.activity.is_idle() {
                kept_on += u32::from(busy);
                continue;
            }
            ended += 1;
            let why = sink.events.iter().rev().find_map(|e| match e {
                Event::Stopped { why } => Some(why),
                _ => None,
            });
            let why = why.unwrap_or_else(|| panic!("{seed}: idle without a word after {set:?}"));
            assert!(may_end(&sim, &set, why), "{seed}: {why:?} ended {set:?}");
        }
    }
    assert!(
        kept_on > 40 && ended > 3,
        "{kept_on} kept on, {ended} ended"
    );
}

/// Crops, pens, a beast at the character's side, roads and pets at once: a
/// night is the same watched, away, and away in two parts, whatever is worked at.
#[test]
fn a_night_with_all_of_it_under_way_is_the_same_live_and_away() {
    let fresh = world(40, 1);
    let content = fresh.content.clone();
    let of = |f: &dyn Fn(ActionId) -> bool| content.actions.names.ids().find(|a| f(*a));
    let forever = |action: Option<ActionId>| {
        action.map(|action| Command::Start {
            action,
            target: None,
            until: Until::Forever,
        })
    };
    let mut fights = content.areas.names.ids().map(|area| {
        let creature = None;
        Command::Fight(FightCmd::Engage { area, creature })
    });
    let works = [
        forever(of(&|a| content.actions.get(a).face.is_some())),
        forever(farm::work_of(&content, false)),
        forever(of(&|a| {
            content.road_of(a).is_some() && fresh.check(&action(&fresh, a)).is_ok()
        })),
        fights.find(|c| fresh.check(c).is_ok()),
    ];
    for (seed, work) in (0u64..).zip(works.into_iter().flatten()) {
        let mut sim = world(40, seed);
        for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
            sim.world.bank.put(item, Rarity::Common, 9_000, Ql(300_000));
        }
        let run = |sim: &mut Sim, command: &Command| {
            let _ = sim.apply_to(command, &mut VecSink::default());
        };
        for (plot, crop) in (0u8..).zip(content.crops.names.ids().take(8)) {
            let crop = Some(crop);
            run(&mut sim, &Command::Farm(FarmCmd::Plan { plot, crop }));
        }
        // The fields are sown first, then this goes on.
        run(&mut sim, &work);
        assert!(!sim.world.activity.is_idle(), "refused: {work:?}");
        // A fight finds a camp early on.
        sim.world.hunt.camps.next = Countdown::new(200_000);
        if let Some(round) = farm::round(&sim) {
            let round = action(&sim, round);
            run(&mut sim, &round);
        }
        let (mut live, mut parts) = (sim.clone(), sim.clone());
        for _ in 0..8 * 60 {
            run(&mut live, &Command::Advance { steps: 3_600 });
        }
        let away = |sim: &mut Sim, seconds: u64| {
            run(sim, &Command::Away { seconds });
            run(sim, &Command::CatchUp { steps: u32::MAX });
        };
        away(&mut sim, 8 * 3_600);
        away(&mut parts, 5_000);
        away(&mut parts, 8 * 3_600 - 5_000);
        // Some of the work needs the private files' things to last the night.
        let goes_on = !live.world.activity.is_idle();
        assert!(goes_on || !game::has_private_files(), "{work:?}");
        assert!(live.world == sim.world, "away: {work:?}");
        assert!(live.world == parts.world, "in parts: {work:?}");
    }
}
