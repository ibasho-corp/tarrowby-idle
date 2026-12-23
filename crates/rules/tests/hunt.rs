//! What a fighter comes back for (tickets 0330 and 0331): corpses cut between
//! foes and all through a rest, foes given up, great beasts worn down over
//! several bouts, alphas, bounties, the ways to fight, and the same world
//! live and away with all of it running.

use rules::combat::board::{self, BOUNTY_DRAWS};
use rules::combat::{self, CombatEvent, FightCmd, FightMode, Foe, rest, swing};
use rules::content::fixtures::with_hunt;
use rules::hunt::{self, Lair};
use rules::ids::{ActionId, PrefixId};
use rules::settings::SettingCmd;
use rules::state::{Activity, Until};
use rules::{
    AreaId, Chance, Command, CreatureId, Event, ItemId, Mult, Pts, Ql, Refusal, Sim, Sink, Steps,
    StopReason,
};
use shuyi_core::TurnRules;
use shuyi_core::timer::Countdown;

const HOUR: u32 = 60 * 60 * 60;

#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut all = All::default();
    let passed = sim.apply_to(&Command::Advance { steps }, &mut all);
    assert_eq!(passed, Ok(()));
    all.0
}

fn area(sim: &Sim, name: &str) -> AreaId {
    sim.content
        .areas
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn creature(sim: &Sim, name: &str) -> CreatureId {
    sim.content
        .creatures
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn item(sim: &Sim, name: &str) -> ItemId {
    sim.content
        .items
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn action(sim: &Sim, name: &str) -> ActionId {
    sim.content
        .actions
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn held(sim: &Sim, name: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, name));
    stacks.map(|(_, s)| s.count).sum()
}

/// A world whose skills are all `level`.
fn at(level: u32, seed: u64) -> Sim {
    let mut sim = Sim::new(with_hunt(), seed);
    sim.world.skills.fill(Pts::points(level));
    sim
}

fn engage(sim: &Sim, pick: Option<&str>) -> Command {
    Command::Fight(FightCmd::Engage {
        area: area(sim, "wood"),
        creature: pick.map(|c| creature(sim, c)),
    })
}

/// [`at`], fighting `pick` in the wood.
fn fighting(level: u32, seed: u64, pick: Option<&str>) -> Sim {
    let mut sim = at(level, seed);
    let command = engage(&sim, pick);
    if let Err(why) = sim.apply(&command) {
        panic!("refused: {why:?}");
    }
    sim
}

fn fight(sim: &Sim) -> &combat::Fight {
    match &sim.world.activity {
        Activity::Fighting(fight) => fight,
        other => panic!("not fighting: {other:?}"),
    }
}

fn count(events: &[Event], of: impl Fn(&CombatEvent) -> bool) -> usize {
    let all = events.iter();
    all.filter(|e| matches!(e, Event::Combat(c) if of(c)))
        .count()
}

/// The world opened to the wood's beast.
fn beast_open(level: u32, seed: u64) -> Sim {
    let mut sim = at(level, seed);
    let hare = creature(&sim, "hare");
    sim.world.records.kills.insert(hare, 5);
    sim
}

#[test]
fn corpses_are_cut_between_foes_and_none_is_lost() {
    let mut sim = fighting(20, 7, None);
    let events = advance(&mut sim, HOUR);
    let mut corpses = [0, 0];
    let mut cuts = [(0, 0), (0, 0)];
    for event in &events {
        for (at, name) in ["hare", "boar"].iter().enumerate() {
            let corpse = item(&sim, &format!("corpse_{name}"));
            let cut = action(&sim, &format!("cut_{name}"));
            match event {
                Event::Got { key, count, ql } if key.item == corpse => {
                    corpses[at] += count;
                    assert!(
                        *ql >= Ql(300_000) && *ql <= Ql(400_000),
                        "the area's: {ql:?}"
                    );
                }
                Event::Completed { action, success } if *action == cut => {
                    cuts[at].0 += u64::from(*success);
                    cuts[at].1 += u64::from(!*success);
                }
                _ => {}
            }
        }
    }
    assert!(corpses[0] > 20 && corpses[1] > 10, "{corpses:?}");
    assert!(cuts[1].1 > 0, "a boar is missed now and then: {cuts:?}");
    // Every corpse was cut or is still held: a miss keeps it.
    assert_eq!(corpses[0], cuts[0].0 + held(&sim, "corpse_hare"));
    assert_eq!(corpses[1], cuts[1].0 + held(&sim, "corpse_boar"));
    assert!(held(&sim, "venison") > 0 && held(&sim, "hide") > 0);
    let butchering = sim.content.skills.names.get("butchering").unwrap();
    assert!(sim.world.skill(butchering) > Pts::points(20));
}

#[test]
fn a_cut_lengthens_the_wait_only_past_the_next_foes_own() {
    let kill = |butcher: bool| {
        let mut sim = fighting(40, 7, Some("hare"));
        let on = Command::Setting(SettingCmd::Butcher(butcher));
        assert_eq!(sim.apply(&on), Ok(Vec::new()));
        while count(&advance(&mut sim, 1), |c| {
            matches!(c, CombatEvent::Killed { .. })
        }) == 0
        {}
        let steps = sim.plan(action(&sim, "cut_hare"), None).unwrap().steps;
        (
            fight(&sim).between.length(),
            steps,
            held(&sim, "corpse_hare"),
        )
    };
    let (wait, cut, corpses) = kill(true);
    // Three seconds until the next hare; a cut takes longer.
    assert!(cut > 180 && wait.abs_diff(cut) <= 1, "{wait} {cut}");
    assert_eq!(corpses, 0);
    // The player's say: it stays, and nothing waits for it.
    let (wait, _, corpses) = kill(false);
    assert_eq!((wait, corpses), (180, 1));
}

#[test]
fn a_hopeless_corpse_waits_for_a_better_hand() {
    let mut sim = at(2, 7);
    let boar = item(&sim, "corpse_boar");
    let content = sim.content.clone();
    sim.world.grant(&content, boar, 2, Ql(300_000));
    let cut = action(&sim, "cut_boar");
    let chance = sim.plan(cut, None).unwrap().chance;
    assert!(chance < rules::butchery::LEAST, "{chance:?}");
    assert_eq!(rules::butchery::best(&sim), None);
    let hare = item(&sim, "corpse_hare");
    sim.world.grant(&content, hare, 1, Ql(300_000));
    assert_eq!(rules::butchery::best(&sim), Some(action(&sim, "cut_hare")));
}

#[test]
fn a_cut_golden() {
    let mut sim = at(20, 7);
    let content = sim.content.clone();
    sim.world
        .grant(&content, item(&sim, "corpse_boar"), 1, Ql(300_000));
    let plan = sim.plan(action(&sim, "cut_boar"), None).unwrap();
    // success(20 - 30) = 50% - 48% x 10 / 40
    assert_eq!(plan.chance, Chance(380_000_000));
    // The corpse's quality, or what the skill allows: 5 + 95 x 20%.
    assert_eq!(plan.target, Ql(240_000));
    sim.world.skills.fill(Pts::points(90));
    let plan = sim.plan(action(&sim, "cut_boar"), None).unwrap();
    assert_eq!(plan.target, Ql(300_000));
    // A knife helps: tool_bonus(QL 50) 5 points, and 5 of quality.
    let knife = item(&sim, "flayer");
    sim.world.grant(&content, knife, 1, Ql(500_000));
    let plan = sim.plan(action(&sim, "cut_boar"), None).unwrap();
    assert_eq!(plan.target, Ql(350_000));
}

#[test]
fn butchering_with_no_end_goes_through_every_kind() {
    let mut sim = at(90, 3);
    let content = sim.content.clone();
    for (name, n) in [("corpse_hare", 6), ("corpse_boar", 5)] {
        sim.world.grant(&content, item(&sim, name), n, Ql(300_000));
    }
    let best = rules::butchery::best(&sim).unwrap();
    let start = |until| Command::Start {
        action: best,
        target: None,
        until,
    };
    // So many of one kind stay with it.
    let mut one = sim.clone();
    one.apply(&start(Until::Count(50))).unwrap();
    advance(&mut one, HOUR);
    assert_eq!(
        (held(&one, "corpse_boar"), held(&one, "corpse_hare")),
        (0, 6)
    );
    sim.apply(&start(Until::Forever)).unwrap();
    let events = advance(&mut sim, HOUR);
    assert_eq!(held(&sim, "corpse_hare") + held(&sim, "corpse_boar"), 0);
    assert_eq!(sim.world.activity, Activity::Idle);
    let stops = events.iter().filter(|e| matches!(e, Event::Stopped { .. }));
    assert_eq!(stops.count(), 1);
}

#[test]
fn corpses_take_no_slot_and_a_full_bank_never_ends_a_fight() {
    let mut sim = fighting(20, 5, Some("hare"));
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let events = advance(&mut sim, 2 * HOUR);
    assert!(sim.world.stats.kills > 50);
    let left = |events: &[Event]| -> u64 {
        let counts = events.iter().map(|e| match e {
            Event::LeftBehind { count, .. } => *count,
            _ => 0,
        });
        counts.sum()
    };
    assert_eq!(left(&events), 0);
    // Venison is no pantry food here: no room to cut, so they wait.
    assert!(
        held(&sim, "corpse_hare") > 20,
        "{}",
        held(&sim, "corpse_hare")
    );
    // The rats' logs are left behind, and the fight goes on.
    let edge = Command::Fight(FightCmd::Engage {
        area: area(&sim, "edge"),
        creature: None,
    });
    sim.apply(&edge).unwrap();
    let events = advance(&mut sim, 2 * HOUR);
    assert!(left(&events) > 0);
    assert_eq!(held(&sim, "log_birch"), 0);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
}

#[test]
fn a_rest_heals_by_the_table() {
    // Minutes from 70 to 20: four wounds a minute, twice that in a rest, and
    // on a meal of protein by 1.25 and by 2 + 3 more.
    for (food, steps) in [(None, 450), (Some("stew"), 255), (Some("steak"), 144)] {
        let mut sim = at(20, 3);
        sim.world.body.wounds = Ql(700_000);
        sim.world.body.heal = Countdown::new(900);
        let content = sim.content.clone();
        if let Some(food) = food {
            let food = item(&sim, food);
            sim.world.grant(&content, food, 1, Ql(500_000));
            sim.world.body.auto_eat.insert(food);
        }
        let command = engage(&sim, None);
        sim.apply(&command).unwrap();
        // The first period began before the meal was eaten.
        let first = sim.world.body.heal.remaining();
        advance(&mut sim, first + 48 * steps);
        assert!(fight(&sim).resting, "{food:?}: {:?}", sim.world.body);
        assert_eq!(rules::body::heal_every(&content, &sim.world), steps);
        advance(&mut sim, steps);
        assert!(!fight(&sim).resting, "{food:?}: {:?}", sim.world.body);
        assert_eq!(sim.world.body.wounds, Ql(200_000));
    }
}

#[test]
fn in_a_fight_the_food_with_the_most_protein_goes_first() {
    let mut sim = at(20, 3);
    let content = sim.content.clone();
    for food in ["stew", "steak", "bread"] {
        let food = item(&sim, food);
        sim.world.grant(&content, food, 1, Ql(500_000));
        sim.world.body.auto_eat.insert(food);
    }
    let next = |sim: &Sim| rules::body::next_food(sim).map(|key| key.item);
    // At work the stew: it has the most in it.
    assert_eq!(next(&sim), Some(item(&sim, "stew")));
    let command = engage(&sim, None);
    sim.apply(&command).unwrap();
    assert_eq!(
        sim.world.body.meal.as_ref().map(|m| m.item),
        Some(item(&sim, "steak"))
    );
}

/// A blow that fells no one but beats the character back at once.
fn beaten_back(sim: &mut Sim) -> Vec<Event> {
    let mut all = Vec::new();
    while fight(sim).foe.is_none() {
        all.extend(advance(sim, 1));
    }
    while matches!(&sim.world.activity, Activity::Fighting(f) if f.foe.is_some()) {
        sim.world.body.wounds = Ql(699_999);
        all.extend(advance(sim, 1));
        if let Activity::Fighting(fight) = &mut sim.world.activity
            && let Some(foe) = &mut fight.foe
        {
            // It never falls.
            foe.wounds = rules::units::Wounds::ZERO;
        }
    }
    all
}

#[test]
fn a_foe_too_hard_is_dropped_for_the_easiest_and_that_one_stops_it() {
    let mut sim = fighting(2, 9, Some("boar"));
    let (hare, boar) = (creature(&sim, "hare"), creature(&sim, "boar"));
    for n in 1..rest::TRIES {
        beaten_back(&mut sim);
        assert_eq!((fight(&sim).beaten, fight(&sim).pick), (n, Some(boar)));
    }
    let events = beaten_back(&mut sim);
    let settled = CombatEvent::Settled {
        from: boar,
        to: hare,
    };
    assert_eq!(count(&events, |c| *c == settled), 1);
    assert_eq!((fight(&sim).beaten, fight(&sim).pick), (0, Some(hare)));
    beaten_back(&mut sim);
    assert_eq!(fight(&sim).beaten, 1);
    // A kill forgets it.
    let kills = sim.world.stats.kills;
    while sim.world.stats.kills == kills {
        advance(&mut sim, 1);
    }
    assert_eq!(fight(&sim).beaten, 0);
    // Then the easiest of the place before, and only then nothing.
    let (edge, rat) = (area(&sim, "edge"), creature(&sim, "large_rat"));
    let mut events = Vec::new();
    for _ in 0..rest::TRIES {
        events = beaten_back(&mut sim);
    }
    let settled = CombatEvent::Settled {
        from: hare,
        to: rat,
    };
    assert_eq!(count(&events, |c| *c == settled), 1);
    assert_eq!((fight(&sim).area, fight(&sim).pick), (edge, Some(rat)));
    for _ in 0..rest::TRIES {
        events = beaten_back(&mut sim);
    }
    assert_eq!(sim.world.activity, Activity::Idle);
    let why = StopReason::Rule(combat::STOPPED_BEATEN.into());
    assert!(events.contains(&Event::Stopped { why }));
}

#[test]
fn twelve_hours_with_a_great_beast_end_in_a_fight() {
    // Won over some bouts or given up: something falls all night.
    let mut sim = beast_open(12, 3);
    let command = engage(&sim, Some("old_boar"));
    sim.apply(&command).unwrap();
    let events = advance(&mut sim, 12 * HOUR);
    assert!(count(&events, |c| matches!(c, CombatEvent::Settled { .. })) <= 1);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
    assert!(sim.world.stats.kills > 100, "{}", sim.world.stats.kills);
}

#[test]
fn a_great_beast_no_bout_harms_is_given_up() {
    let mut sim = beast_open(12, 3);
    let command = engage(&sim, Some("old_boar"));
    sim.apply(&command).unwrap();
    let (hare, old) = (creature(&sim, "hare"), creature(&sim, "old_boar"));
    // The first bout is what the others are measured by.
    for n in 0..rest::BEAST_TRIES {
        beaten_back(&mut sim);
        assert_eq!((fight(&sim).beaten, fight(&sim).pick), (n, Some(old)));
    }
    let settled = CombatEvent::Settled {
        from: old,
        to: hare,
    };
    let events = beaten_back(&mut sim);
    assert_eq!(count(&events, |c| *c == settled), 1);
    assert_eq!((fight(&sim).beaten, fight(&sim).pick), (0, Some(hare)));
}

#[test]
fn a_great_beast_opens_after_enough_kills_and_falls_over_several_bouts() {
    let mut sim = at(20, 7);
    let wood = area(&sim, "wood");
    let old = creature(&sim, "old_boar");
    let lair = |sim: &Sim| hunt::lair(&sim.content, &sim.world, wood).unwrap().1;
    assert_eq!(lair(&sim), Lair::Closed { kills: 0, of: 5 });
    let command = engage(&sim, Some("old_boar"));
    assert_eq!(
        sim.apply(&command),
        Err(Refusal::Rule(combat::REFUSED_CLOSED))
    );
    let any = engage(&sim, None);
    sim.apply(&any).unwrap();
    let mut events = Vec::new();
    while sim.world.stats.kills < 5 {
        events.extend(advance(&mut sim, 1));
    }
    let opened = CombatEvent::BeastOpened { beast: old };
    assert_eq!(count(&events, |c| *c == opened), 1);
    assert_eq!(lair(&sim), Lair::Open);
    let before = sim.world.clone();
    let damage = |sim: &Sim| {
        let foe = Foe {
            creature: old,
            prefix: None,
            wounds: rules::units::Wounds::ZERO,
            swing: Countdown::new(1),
        };
        swing::character(&sim.content, &sim.world, &foe)
            .unwrap()
            .0
            .mults[1]
    };
    let plain = damage(&sim);
    sim.apply(&command).unwrap();
    let mut events = Vec::new();
    while sim
        .world
        .hunt
        .beasts
        .get(&old)
        .is_none_or(|b| b.beaten == 0)
    {
        events.extend(advance(&mut sim, 60));
        assert!(
            sim.world.now.0 < before.now.0 + u64::from(12 * HOUR),
            "never"
        );
    }
    let bouts = count(&events, |c| matches!(c, CombatEvent::Fled));
    assert!(bouts >= 1, "{bouts}");
    // Its trophy came in locked, and what it gives holds for good.
    let jaw = item(&sim, "jaw");
    let mut owned = sim.world.bank.instances.values().filter(|i| i.item == jaw);
    assert!(owned.next().is_some_and(|i| i.locked));
    assert_eq!(damage(&sim).0, plain.0 + 200);
    // The fight goes on with anything else; it is away for twenty hours.
    assert_eq!(fight(&sim).pick, None);
    let Lair::Away(left) = lair(&sim) else {
        panic!("{:?}", lair(&sim));
    };
    assert!(left.0 <= hunt::AWAY.0 && left.0 > hunt::AWAY.0 - 60);
    assert_eq!(
        sim.check(&command),
        Err(Refusal::Rule(combat::REFUSED_AWAY))
    );
    sim.world.now = sim.world.now.plus(hunt::AWAY.0);
    assert_eq!(sim.check(&command), Ok(()));
}

#[test]
fn a_great_beast_heals_while_it_is_left() {
    let mut sim = beast_open(20, 7);
    let old = creature(&sim, "old_boar");
    let hurt = hunt::Beast {
        wounds: rules::units::Wounds(3_000_000),
        ..hunt::Beast::default()
    };
    sim.world.hunt.beasts.insert(old, hurt);
    let wounds = |minutes: u64| {
        let mut sim = sim.clone();
        sim.world.now = Steps::secs(60 * minutes);
        hunt::wounds(&sim.content, &sim.world, old)
    };
    // One in a hundred of 650 a minute.
    assert_eq!(wounds(0), rules::units::Wounds(3_000_000));
    assert_eq!(wounds(10), rules::units::Wounds(3_000_000 - 650_000));
    assert_eq!(wounds(50), rules::units::Wounds::ZERO);
    // Its wounds are kept through a save.
    let command = engage(&sim, Some("old_boar"));
    sim.world.now = Steps::secs(600);
    sim.apply(&command).unwrap();
    assert_eq!(
        fight(&sim).foe.as_ref().unwrap().wounds,
        rules::units::Wounds(2_350_000)
    );
    assert_eq!(saved(&sim).world, sim.world);
}

#[test]
fn an_alpha_has_more_health_and_leaves_twice_as_much() {
    let mut sim = fighting(40, 7, Some("boar"));
    let alpha = sim.content.prefixes.names.get("alpha").unwrap();
    let Activity::Fighting(fight) = &mut sim.world.activity else {
        panic!("not fighting");
    };
    let foe = fight.foe.as_mut().unwrap();
    foe.prefix = Some(alpha);
    assert_eq!(
        combat::health(&sim.content, foe),
        rules::units::Wounds(450_000)
    );
    foe.wounds = rules::units::Wounds(449_999);
    while sim.world.stats.kills == 0 {
        advance(&mut sim, 1);
    }
    let cut = held(&sim, "venison") > 0;
    assert_eq!(held(&sim, "corpse_boar"), if cut { 1 } else { 2 });
    assert_eq!(held(&sim, "ear"), 1);
    assert_eq!(rules::records::times(&sim.world, "alpha"), 1);
}

#[test]
fn a_style_changes_both_sides_and_trains_its_own_skill() {
    let mut sim = at(20, 7);
    let style = |mode| Command::Fight(FightCmd::Style(mode));
    let foe = |prefix: Option<PrefixId>, sim: &Sim| Foe {
        creature: creature(sim, "boar"),
        prefix,
        wounds: rules::units::Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let sides = |sim: &Sim| {
        let foe = foe(None, sim);
        let (mine, ..) = swing::character(&sim.content, &sim.world, &foe).unwrap();
        let its = swing::foe(&sim.content, &sim.world, &foe);
        (mine.eff.0 / 100_000, mine.mults[1], its.defense.0 / 100_000)
    };
    // 30 + 20 / 10 + 50% of 20; Slash finds a boar soft.
    assert_eq!(sides(&sim), (240, Mult(10_000), 420));
    let (mine, ..) = swing::character(&sim.content, &sim.world, &foe(None, &sim)).unwrap();
    assert_eq!(mine.mults[2], Mult(12_500));
    sim.apply(&style(FightMode::Onslaught)).unwrap();
    assert_eq!(sides(&sim), (290, Mult(12_000), 320));
    sim.apply(&style(FightMode::Guard)).unwrap();
    assert_eq!(sides(&sim), (210, Mult(8_000), 520));
    let command = engage(&sim, None);
    sim.apply(&command).unwrap();
    advance(&mut sim, HOUR);
    let points = |sim: &Sim, name| sim.world.skill(sim.content.skills.names.get(name).unwrap());
    assert!(points(&sim, "guard") > Pts::points(20));
    assert_eq!(points(&sim, "normal_fighting"), Pts::points(20));
    // Not open yet.
    let mut young = at(14, 7);
    assert_eq!(
        young.apply(&style(FightMode::Guard)),
        Err(Refusal::Rule(combat::REFUSED_STYLE))
    );
    // A new weapon is three fifths as good as its fighter.
    let hatchet = young.content.skills.names.get("hatchet").unwrap();
    young.world.skills.fill(Pts::points(50));
    young.world.skills[usize::from(hatchet.0)] = Pts::points(1);
    // 30 + 50 / 10 + the hatchet's 2
    assert_eq!(sides(&young).0, 370);
}

#[test]
fn a_bounty_counts_every_kill_pays_once_and_comes_again() {
    let mut sim = fighting(20, 7, None);
    assert_eq!(sim.world.hunt.board, [], "it opens with the first blow");
    advance(&mut sim, 300);
    let board = sim.world.hunt.board.clone();
    let on: Vec<_> = board.iter().filter_map(|s| s.bounty).collect();
    // Two creatures have a price: never two of one.
    assert_eq!((board.len(), on.len()), (board::SLOTS, 2));
    assert_ne!(on[0].creature, on[1].creature);
    for bounty in &on {
        assert!((12..=30).contains(&bounty.of), "{bounty:?}");
        let each = sim.content.creatures.get(bounty.creature).bounty.0;
        let pays = bounty.pays(&sim.content).0;
        assert!(pays >= each * u64::from(bounty.of) && pays.is_multiple_of(5));
    }
    let start = sim.world.coins.0;
    let mut paid = 0;
    let mut times = 0;
    for event in advance(&mut sim, 6 * HOUR) {
        if let Event::Combat(CombatEvent::BountyPaid { coins, .. }) = event {
            paid += coins.0;
            times += 1;
        }
    }
    assert!(times >= 4, "{times}");
    assert_eq!(sim.world.coins.0, start + paid);
}

#[test]
fn a_bounty_can_be_swapped_and_then_not_for_a_while() {
    let mut sim = fighting(20, 7, None);
    advance(&mut sim, 300);
    let swap = |at| Command::Fight(FightCmd::Swap(at));
    let board = sim.world.hunt.board.clone();
    let empty = board.iter().position(|s| s.bounty.is_none()).unwrap();
    let hash = sim.hash();
    assert_eq!(
        sim.apply(&swap(u8::try_from(empty).unwrap())),
        Err(Refusal::Unknown)
    );
    // Both creatures are on the board: nothing else to ask for.
    let none = Err(Refusal::Rule(board::REFUSED_NO_OTHER));
    assert_eq!(sim.apply(&swap(0)), none);
    assert_eq!(sim.hash(), hash);
    let was = board[0].bounty.unwrap().creature;
    sim.world.hunt.board.truncate(1);
    let before = sim.world.rng.world.clone();
    sim.apply(&swap(0)).unwrap();
    let now = sim.world.hunt.board[0].bounty.unwrap();
    assert_ne!(now.creature, was);
    let mut after = before;
    for _ in 0..BOUNTY_DRAWS {
        after.next_u32();
    }
    assert_eq!(sim.world.rng.world, after);
    let wait = Err(Refusal::Rule(board::REFUSED_SWAPPED));
    assert_eq!(sim.check(&swap(0)), wait);
    sim.world.now = sim.world.now.plus(board::SWAP_WAIT.0);
    assert_eq!(sim.check(&swap(0)), Ok(()));
}

fn saved(sim: &Sim) -> Sim {
    let made = shuyi_core::made::Made::new("tests", shuyi_core::made::ContentHash(1));
    let meta = rules::save::SaveMeta {
        saved_at_ms: 0,
        newest_wall_ms: 0,
        orphans: std::collections::BTreeMap::default(),
        guide: String::new(),
    };
    let text = rules::save::to_text(sim, &made, &meta);
    let (back, _, notes) =
        rules::save::from_text(with_hunt(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!notes.stopped);
    back
}

#[test]
fn a_night_with_all_of_it_is_the_same_live_away_split_and_saved() {
    for (level, seed) in [(12, 1), (20, 2), (45, 3)] {
        let mut live = beast_open(level, seed);
        // Fragile enough to fall now and then.
        live.world.body.wounds = Ql(500_000);
        let command = engage(&live, Some("old_boar"));
        live.apply(&command).unwrap();
        let mut away = live.clone();
        let mut split = live.clone();
        let events = advance(&mut live, 6 * HOUR);
        away.apply(&Command::Away { seconds: 6 * 3_600 }).unwrap();
        let mut report = None;
        for steps in [1, 70_001, 200_000, 3, 6 * HOUR] {
            away = saved(&away);
            for e in away.apply(&Command::CatchUp { steps }).unwrap() {
                if let Event::AwayOver(r) = e {
                    report = Some(*r);
                }
            }
        }
        assert_eq!(away.hash(), live.hash());
        for n in 0..6 * 60 {
            split.apply(&Command::Advance { steps: 3_600 }).unwrap();
            if n % 50 == 0 {
                split = saved(&split);
            }
        }
        assert_eq!(split.hash(), live.hash());
        let report = report.unwrap();
        let of = |f: fn(&CombatEvent) -> bool| u32::try_from(count(&events, f)).unwrap();
        assert_eq!(report.rests, of(|c| matches!(c, CombatEvent::Fled)));
        let paid = of(|c| matches!(c, CombatEvent::BountyPaid { .. }));
        assert_eq!(report.bounties, paid);
        assert!(report.rests > 0, "level {level}");
    }
}

#[test]
fn something_beside_the_character_can_fell_the_foe() {
    let mut sim = fighting(20, 7, Some("hare"));
    let mut all = All::default();
    combat::struck(&mut sim, Ql(50_000), &mut all);
    assert_eq!(
        fight(&sim).foe.as_ref().unwrap().wounds,
        rules::units::Wounds(50_000)
    );
    combat::struck(&mut sim, Ql(50_000), &mut all);
    assert_eq!(
        count(&all.0, |c| matches!(c, CombatEvent::Killed { .. })),
        1
    );
    assert!(fight(&sim).foe.is_none());
    // With none standing it strikes nothing.
    combat::struck(&mut sim, Ql(50_000), &mut all);
    assert_eq!(sim.world.stats.kills, 1);
}

#[test]
fn a_thing_saved_before_it_stacked_joins_its_stack() {
    // The hide was single once: a save with one loads it on the stack.
    let mut sim = at(20, 7);
    let hide = item(&sim, "hide");
    let id = sim.world.new_instance();
    let mut single = rules::state::Instance::new(hide, Ql(300_000));
    single.locked = true;
    sim.world.bank.instances.insert(id, single);
    let back = saved(&sim);
    assert_eq!(held(&back, "hide"), 1);
    assert!(back.world.bank.stacks_of(hide).all(|(_, s)| s.locked));
    assert!(!back.world.bank.instances.contains_key(&id));
}

/// The time to the next level that a fight's page shows is what the fight takes,
/// near enough, whatever the luck.
#[test]
fn the_time_to_the_next_level_of_a_fight_is_about_right() {
    for (level, foe) in [(5, "hare"), (20, "hare"), (20, "boar"), (40, "boar")] {
        let mut told = 0;
        let mut took = 0;
        for seed in 0..12 {
            let mut sim = fighting(level, seed, Some(foe));
            let fighting = sim.content.tuning.combat.fighting.unwrap();
            let Some((next, steps)) = combat::pace::to_next(&sim, fighting) else {
                panic!("nothing told");
            };
            assert_eq!(u32::from(next), level + 1);
            told += steps;
            let from = sim.world.now;
            while sim.world.skill(fighting).whole() < next {
                advance(&mut sim, 600);
            }
            took += sim.world.now.0 - from.0;
        }
        let share = told * 100 / took;
        assert!((70..=140).contains(&share), "{level} {foe}: {share}%");
    }
}

#[test]
fn a_fight_tells_no_time_for_what_it_does_not_teach() {
    let mut sim = at(20, 1);
    let fighting = sim.content.tuning.combat.fighting.unwrap();
    assert_eq!(combat::pace::to_next(&sim, fighting), None, "no fight");
    sim = self::fighting(20, 1, Some("hare"));
    let other = sim.content.skills.names.get("woodcutting").unwrap();
    assert_eq!(combat::pace::to_next(&sim, other), None);
}

#[test]
fn starting_a_rest_again_and_again_cuts_nothing_faster() {
    // Badly hurt, with corpses waiting: a rest begins with a cut.
    let mut sim = at(90, 7);
    let content = sim.content.clone();
    sim.world.body.wounds = Ql(800_000);
    let hare = item(&sim, "corpse_hare");
    sim.world.grant(&content, hare, 40, Ql(300_000));
    let command = engage(&sim, None);
    for _ in 0..30 {
        sim.apply(&command).unwrap();
        sim.apply(&Command::Fight(FightCmd::Flee)).unwrap();
    }
    assert!(held(&sim, "corpse_hare") >= 39, "no time has passed");
    // Rested out, they are cut one after another as before.
    sim.apply(&command).unwrap();
    advance(&mut sim, HOUR / 10);
    assert!(held(&sim, "corpse_hare") < 10);
}

#[test]
fn two_away_reports_joined_keep_the_fights_numbers() {
    let one = |n| rules::away::AwayReport {
        rests: n,
        bounties: n + 1,
        ..rules::away::AwayReport::default()
    };
    let mut report = one(1);
    report.join(one(10));
    assert_eq!((report.rests, report.bounties), (11, 13));
}
