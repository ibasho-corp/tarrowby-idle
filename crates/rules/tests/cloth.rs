//! Work clothes (ticket 0341) and the medicine bag (ticket 0342).

use std::sync::Arc;

use proptest::prelude::*;
use rules::combat::FightCmd;
use rules::content::fixtures::TINY;
use rules::content::kinds::item::CureKind;
use rules::content::{Content, ContentFile};
use rules::event::Discard;
use rules::gear::GearCmd;
use rules::medicine::{self, MedicineCmd, MedicineEvent, Pick};
use rules::state::{Activity, Until};
use rules::units::{Pts, Ql, Steps};
use rules::{
    ActionId, AreaId, Command, Event, InstanceId, ItemId, Refusal, Sim, SkillId, VecSink, body,
    mods, save, wardrobe,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// Three aprons, a pack, dressings, a salve and two tonics.
const CLOTH: &str = r#"(
    skills: [(id: "first_aid", kind: Main, icon: "a"), (id: "healing", kind: Main, icon: "h")],
    items: [
        (id: "wood_apron", weight: "1kg", value: "0.09c", icon: "a", equip: (slot: "work_body", counts: Points, mods: [
            (target: Speed(Skill("carpentry")), op: Pct("-0.04%")),
            (target: Speed(Skill("woodcutting")), op: Pct("-0.02%"))])),
        (id: "field_apron", weight: "1kg", value: "0.09c", icon: "b", equip: (slot: "work_body", counts: Points,
            mods: [(target: Speed(Skill("woodcutting")), op: Pct("-0.04%"))])),
        (id: "pack", weight: "1kg", value: "0.09c", icon: "c", equip: (slot: "back", counts: Points,
            mods: [(target: Double(Group("gathering")), op: Pct("0.5%"))])),
        (id: "rag", stack: true, weight: "1g", value: "0.01c", icon: "r", cure: (kind: Dressing, level: "0", heals: "10")),
        (id: "lint", stack: true, weight: "1g", value: "0.01c", icon: "l", cure: (kind: Dressing, level: "90", heals: "14")),
        (id: "balm", stack: true, weight: "1g", value: "0.01c", icon: "s",
         cure: (kind: Salve, level: "0", lasts: "15m", mods: [(target: Healing, op: Pct("1%"))])),
        (id: "bitters", stack: true, weight: "1g", value: "0.01c", icon: "t",
         cure: (kind: Tonic, level: "0", lasts: "30m", mods: [(target: SwingSpeed, op: Pct("-0.5%"))])),
        (id: "cordial", stack: true, weight: "1g", value: "0.01c", icon: "t",
         cure: (kind: Tonic, level: "0", lasts: "30m", mods: [(target: Defense, op: Add("0.1"))])),
    ],
    shops: [(id: "giver", offers: [
        (give: Item(item: "wood_apron", ql: "50"), price: "1.00c"), (give: Item(item: "pack", ql: "50"), price: "1.00c"),
        (give: Item(item: "field_apron", ql: "50"), price: "1.00c")]),
        (id: "school", lessons: (price: "500.00c", growth: "135%", most: 10, level: "50", gain: "2%"))],
    tuning: [Medicine((dressing: "first_aid", salve: "healing", busy: "90s"))],
    text: {
        "skill.first_aid": "First aid", "skill.healing": "Healing", "shop.giver": "Giver",
        "shop.school": "School",
        "item.wood_apron": "Wood apron", "item.wood_apron.about": "An apron.",
        "item.field_apron": "Field apron", "item.field_apron.about": "An apron.",
        "item.pack": "Pack", "item.pack.about": "A pack.", "item.rag": "Rag", "item.rag.about": "A rag.",
        "item.lint": "Lint", "item.lint.about": "Lint.", "item.balm": "Balm", "item.balm.about": "A balm.",
        "item.bitters": "Bitters", "item.bitters.about": "Bitters.",
        "item.cordial": "Cordial", "item.cordial.about": "A cordial.",
    },
)"#;

fn content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("cloth.ron", CLOTH)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn sim() -> Sim {
    Sim::new(content(), 5)
}

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id);
    found.unwrap_or_else(|| panic!("{id}")).0
}

fn skill(sim: &Sim, id: &str) -> SkillId {
    let found = sim.content.skills.find(id);
    found.unwrap_or_else(|| panic!("{id}")).0
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id);
    found.unwrap_or_else(|| panic!("{id}")).0
}

/// Puts `count` of `id` at quality `at` in the bank; the first's number.
fn give(sim: &mut Sim, id: &str, count: u32, at: u32) -> InstanceId {
    let content = Arc::clone(&sim.content);
    let first = InstanceId(sim.world.next_instance);
    let item = item(sim, id);
    sim.world.grant(&content, item, count, ql(at));
    first
}

fn left(sim: &Sim, id: &str) -> u64 {
    let item = item(sim, id);
    sim.world.bank.stacks_of(item).map(|(_, s)| s.count).sum()
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    sink.events
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let steps = seconds * 60;
    run(sim, &Command::Advance { steps })
}

fn worn_for(sim: &Sim, id: &str) -> Vec<InstanceId> {
    let def = sim.content.actions.get(action(sim, id));
    wardrobe::worn(&sim.content, &sim.world, def)
}

fn steps_of(sim: &Sim, id: &str) -> u32 {
    let plan = sim.plan(action(sim, id), None);
    plan.unwrap_or_else(|why| panic!("{id}: {why:?}")).steps
}

#[test]
fn the_clothes_that_help_most_are_worn_for_each_work() {
    let mut sim = sim();
    let bare = [
        steps_of(&sim, "fell_birch"),
        steps_of(&sim, "saw_plank_birch"),
    ];
    let wood = give(&mut sim, "wood_apron", 1, 50);
    assert_eq!(worn_for(&sim, "fell_birch"), [wood], "better than none");
    let field = give(&mut sim, "field_apron", 1, 50);
    let pack = give(&mut sim, "pack", 1, 50);
    // One of a slot: the two aprons don't add up.
    assert_eq!(worn_for(&sim, "fell_birch"), [field, pack]);
    assert_eq!(worn_for(&sim, "saw_plank_birch"), [wood, pack]);
    // 50 times 0.04% is 2% more jobs an hour.
    let quick = |steps: u32| u32::try_from(u64::from(steps) * 10_000 / 10_200).unwrap();
    assert_eq!(steps_of(&sim, "fell_birch"), quick(bare[0]));
    assert_eq!(steps_of(&sim, "saw_plank_birch"), quick(bare[1]));
    // A lock keeps a thing from being sold, not from being worn; a far better
    // one takes its place.
    sim.world.bank.instances.get_mut(&field).unwrap().locked = true;
    assert_eq!(worn_for(&sim, "fell_birch")[0], field);
    let better = give(&mut sim, "field_apron", 1, 90);
    assert_eq!(worn_for(&sim, "fell_birch")[0], better);
    // It never costs skill: gain goes by time.
    let hour = |sim: &Sim| {
        sim.plan(action(sim, "fell_birch"), None)
            .unwrap()
            .gain_per_hour
            .0
    };
    let with = hour(&sim);
    sim.world.bank.instances.clear();
    let content = Arc::clone(&sim.content);
    let hatchet = item(&sim, "hatchet");
    sim.world.grant(&content, hatchet, 1, ql(20));
    let without = hour(&sim);
    assert!(with.abs_diff(without) * 100 <= without, "{with} {without}");
}

#[test]
fn work_clothes_are_never_put_on_by_hand_and_no_fight_wears_them() {
    let mut sim = sim();
    let pack = give(&mut sim, "pack", 1, 50);
    let wear = Command::Gear(GearCmd::Wear(pack));
    assert!(matches!(sim.check(&wear), Err(Refusal::Rule(_))));
    let shop = sim.content.shops.find("giver").unwrap().0;
    let buy = rules::shop::ShopCmd::Buy {
        shop,
        offer: 0,
        count: 1,
    };
    run(&mut sim, &Command::Shop(buy));
    assert!(sim.world.equipped.is_empty(), "not even a bought one");
    assert!(!rules::gear::fights_with(&sim.content, &sim.world).contains(&pack));
}

#[test]
fn a_pack_finds_double_and_wears_with_the_work_it_helps() {
    let mut sim = sim();
    let pack = give(&mut sim, "pack", 1, 80);
    give(&mut sim, "field_apron", 1, 80);
    let def = sim.content.actions.get(action(&sim, "fell_birch"));
    let double = mods::again(&sim.content, &sim.world, def, |t| {
        matches!(t, mods::Target::Double(_))
    });
    assert_eq!(double.0, 400_000_000, "80 times half a percent");
    let start = Command::Start {
        action: action(&sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    // The same luck without the pack.
    let mut without = sim.clone();
    without.world.bank.instances.remove(&pack);
    let got = |sim: &mut Sim| {
        run(sim, &start);
        pass(sim, 1_200);
        sim.world.stats.got
    };
    let (with, without) = (got(&mut sim), got(&mut without));
    assert!(with * 10 > without * 13, "{with} and {without}");
    for name in ["pack", "field_apron"] {
        let mut owned = sim.world.bank.instances.of_with(item(&sim, name));
        let (_, held, n) = owned.next().unwrap();
        assert!(n == 1 && held.ql < ql(80), "it wears");
        assert!(owned.next().is_none());
    }
}

/// Pelts were single things once: a save from then has them in a stack.
#[test]
fn single_things_that_stack_now_join_one_stack() {
    let extra = |stack: &str| {
        format!(
            r#"(items: [(id: "fur", {stack}weight: "1g", value: "0.01c", icon: "f")],
            text: {{"item.fur": "Fur", "item.fur.about": "A fur."}})"#
        )
    };
    let build = |stack: &str| {
        let own = extra(stack);
        let files = [("tiny.ron", TINY), ("cloth.ron", CLOTH), ("fur.ron", &own)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
    };
    let mut sim = Sim::new(build(""), 5);
    give(&mut sim, "fur", 2, 20);
    give(&mut sim, "fur", 1, 50);
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, _, _) = save::from_text(build("stack: true, "), &text).unwrap();
    let fur = item(&back, "fur");
    assert!(back.world.bank.instances.values().all(|i| i.item != fur));
    let stacks: Vec<_> = back.world.bank.stacks_of(fur).collect();
    assert_eq!((stacks.len(), stacks[0].1.count), (1, 3));
    assert_eq!(stacks[0].1.ql(), ql(30));
}

/// A sim in a fight, hard to beat and with `wounds`.
fn fighting(sim: &mut Sim, wounds: u32) {
    let hardy = Pts::points(60);
    for id in ["fighting", "hatchet"] {
        let id = skill(sim, id);
        sim.world.skills[usize::from(id.0)] = hardy;
    }
    let engage = FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    };
    run(sim, &Command::Fight(engage));
    sim.world.body.wounds = ql(wounds);
}

fn used(events: &[Event]) -> Vec<(CureKind, ItemId, Ql, bool)> {
    let one = |e: &Event| match *e {
        Event::Medicine(MedicineEvent::Used {
            kind,
            item,
            heals,
            well,
        }) => Some((kind, item, heals, well)),
        _ => None,
    };
    events.iter().filter_map(one).collect()
}

#[test]
fn a_dressing_goes_on_at_the_line_and_keeps_the_hands_busy() {
    let mut sim = sim();
    let first_aid = skill(&sim, "first_aid");
    sim.world.skills[usize::from(first_aid.0)] = Pts::points(60);
    give(&mut sim, "rag", 3, 50);
    fighting(&mut sim, 30);
    // 30 wounds is under the line of 50: nothing until they are at it.
    assert_eq!(used(&pass(&mut sim, 60)), []);
    sim.world.body.wounds = ql(58);
    let events = pass(&mut sim, 60);
    let all = used(&events);
    let [(CureKind::Dressing, _, heals, well)] = all[..] else {
        panic!("one in a minute: {all:?}");
    };
    // The page says what it does: 10 x 1 x (0.8 + 0.5 x 0.6).
    let cure = sim
        .content
        .items
        .get(item(&sim, "rag"))
        .cure
        .clone()
        .unwrap();
    let whole = Ql(110_000);
    assert_eq!(heals, if well { whole } else { Ql(whole.0 / 2) });
    let says = medicine::heals(&sim.content, &sim.world, &cure, ql(50));
    assert!(says.0.abs_diff(whole.0) < 100, "{says:?}");
    assert!(sim.world.skill(first_aid) > Pts::points(60), "it teaches");
    assert_eq!(left(&sim, "rag"), 2);
    // The hands are free after a minute and a half, and a rag goes on again if
    // the wounds are still there.
    sim.world.body.wounds = ql(66);
    assert_eq!(used(&pass(&mut sim, 60)).len(), 1);
}

#[test]
fn the_player_says_which_and_when_and_a_locked_stack_is_kept() {
    let mut sim = sim();
    let (rag, lint) = (item(&sim, "rag"), item(&sim, "lint"));
    give(&mut sim, "rag", 5, 50);
    give(&mut sim, "lint", 5, 50);
    let next = |sim: &Sim| {
        let found = medicine::next(&sim.content, &sim.world, CureKind::Dressing);
        found.map(|(key, _)| key.item)
    };
    // Lint heals more, but half of it is lost on hands that know nothing.
    assert_eq!(next(&sim), Some(rag));
    let first_aid = skill(&sim, "first_aid");
    sim.world.skills[usize::from(first_aid.0)] = Pts::points(95);
    assert_eq!(next(&sim), Some(lint));
    let pick = |pick| {
        Command::Medicine(MedicineCmd::Pick {
            kind: CureKind::Dressing,
            pick,
        })
    };
    run(&mut sim, &pick(Pick::Item(rag)));
    assert_eq!(next(&sim), Some(rag));
    let key = *sim
        .world
        .bank
        .stacks
        .keys()
        .find(|k| k.item == rag)
        .unwrap();
    sim.world.bank.stacks.get_mut(&key).unwrap().locked = true;
    assert_eq!(next(&sim), None, "locked, and nothing else was asked for");
    run(&mut sim, &pick(Pick::None));
    assert_eq!(next(&sim), None);
    run(&mut sim, &pick(Pick::Best));
    assert_eq!(next(&sim), Some(lint));
    // The line is one of three, and a tonic has no best.
    run(&mut sim, &Command::Medicine(MedicineCmd::Line(30)));
    fighting(&mut sim, 32);
    assert_eq!(used(&pass(&mut sim, 30)).len(), 1);
    for wrong in [
        MedicineCmd::Line(31),
        MedicineCmd::Use(ItemId(9_999)),
        MedicineCmd::Pick {
            kind: CureKind::Tonic,
            pick: Pick::Best,
        },
        MedicineCmd::Pick {
            kind: CureKind::Salve,
            pick: Pick::Item(rag),
        },
    ] {
        let wrong = Command::Medicine(wrong);
        assert_eq!(sim.check(&wrong), Err(Refusal::Unknown), "{wrong:?}");
    }
}

#[test]
fn the_last_one_is_told_once_and_the_fight_goes_on() {
    let mut sim = sim();
    give(&mut sim, "rag", 1, 50);
    fighting(&mut sim, 60);
    let mut events = pass(&mut sim, 30);
    sim.world.body.wounds = ql(60);
    events.extend(pass(&mut sim, 100));
    let out = |e: &&Event| matches!(e, Event::Medicine(MedicineEvent::Out { .. }));
    assert_eq!(events.iter().filter(out).count(), 1);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
}

#[test]
fn a_salve_goes_on_after_a_kill_and_wounds_heal_faster() {
    let mut sim = sim();
    let content = Arc::clone(&sim.content);
    let every = body::heal_every(&content, &sim.world);
    give(&mut sim, "balm", 5, 50);
    fighting(&mut sim, 40);
    let events = pass(&mut sim, 300);
    let salves = used(&events);
    let kills = events.iter().any(|e| {
        let killed = rules::combat::CombatEvent::Killed {
            creature: rules::CreatureId(0),
            prefix: None,
        };
        *e == Event::Combat(killed)
    });
    assert!(kills);
    assert!(matches!(salves[..], [(CureKind::Salve, ..)]), "{salves:?}");
    // 100 times 1%: twice as fast.
    assert_eq!(body::heal_every(&content, &sim.world), every / 2);
    // Its clock stands still without wounds.
    sim.world.activity = Activity::Idle;
    sim.world.body.wounds = Ql::ZERO;
    let clock = |sim: &Sim| sim.world.medicine.on[&CureKind::Salve].left.remaining();
    let was = clock(&sim);
    pass(&mut sim, 3_600);
    assert_eq!(clock(&sim), was);
}

/// Beaten back until there is nothing easier to fight: the wounds it stops
/// with are seen to, as after a death.
#[test]
fn a_salve_goes_on_when_the_fight_is_given_up() {
    let mut sim = sim();
    give(&mut sim, "balm", 50, 50);
    fighting(&mut sim, 10);
    let mut events = Vec::new();
    for _ in 0..20_000 {
        let Activity::Fighting(fight) = &mut sim.world.activity else {
            break;
        };
        if let Some(foe) = &mut fight.foe {
            // It never falls, and the next blow is one too many.
            foe.wounds = rules::units::Wounds::ZERO;
            sim.world.body.wounds = Ql(699_999);
            sim.world.medicine.on.clear();
        }
        events = pass(&mut sim, 1);
    }
    assert!(sim.world.activity.is_idle());
    assert!(events.iter().any(|e| matches!(e, Event::Stopped { .. })));
    assert!(sim.world.medicine.on.contains_key(&CureKind::Salve));
}

#[test]
fn a_tonic_is_drunk_by_itself_once_picked_and_lasts_the_fighting() {
    let mut sim = sim();
    give(&mut sim, "bitters", 3, 50);
    fighting(&mut sim, 0);
    assert_eq!(used(&pass(&mut sim, 60)), [], "none until one is picked");
    let bitters = item(&sim, "bitters");
    let pick = MedicineCmd::Pick {
        kind: CureKind::Tonic,
        pick: Pick::Item(bitters),
    };
    run(&mut sim, &Command::Medicine(pick));
    let slow = rules::combat::swing::character_steps(&sim.content, &sim.world).unwrap();
    assert_eq!(used(&pass(&mut sim, 60)).len(), 1);
    let quick = rules::combat::swing::character_steps(&sim.content, &sim.world).unwrap();
    assert_eq!(quick, slow * 10_000 / 15_000, "half as many swings again");
    assert_eq!(left(&sim, "bitters"), 2);
}

/// A fight begun badly hurt starts with a rest: the tonic waits for a foe.
#[test]
fn a_tonic_is_not_drunk_before_a_foe_is_there() {
    let mut sim = sim();
    give(&mut sim, "bitters", 3, 50);
    let bitters = item(&sim, "bitters");
    let pick = MedicineCmd::Pick {
        kind: CureKind::Tonic,
        pick: Pick::Item(bitters),
    };
    run(&mut sim, &Command::Medicine(pick));
    sim.world.body.wounds = ql(80);
    fighting(&mut sim, 80);
    assert_eq!(left(&sim, "bitters"), 3, "it rests first");
    let mut foe = false;
    for _ in 0..3_600 {
        pass(&mut sim, 1);
        foe = matches!(&sim.world.activity, Activity::Fighting(f) if f.foe.is_some());
        assert_eq!(left(&sim, "bitters"), if foe { 2 } else { 3 });
        if foe {
            break;
        }
    }
    assert!(foe, "it is back in the fight within the hour");
}

/// A second click takes no second one of the same tonic; another tonic is
/// the player's choice.
#[test]
fn a_tonic_at_work_is_not_drunk_again_by_hand() {
    let mut sim = sim();
    give(&mut sim, "bitters", 3, 50);
    give(&mut sim, "cordial", 1, 50);
    let bitters = Command::Medicine(MedicineCmd::Use(item(&sim, "bitters")));
    run(&mut sim, &bitters);
    let on = Refusal::Rule(medicine::REFUSED_TONIC_ON);
    assert_eq!(sim.check(&bitters), Err(on));
    assert_eq!(left(&sim, "bitters"), 2);
    let cordial = Command::Medicine(MedicineCmd::Use(item(&sim, "cordial")));
    run(&mut sim, &cordial);
    assert_eq!(left(&sim, "cordial"), 0);
}

/// What ran out while away and came back (a jar was done) has not run out,
/// in one report or in two joined.
#[test]
fn an_away_report_says_what_ran_out_and_stayed_out() {
    use rules::away::AwayReport;
    let sim = sim();
    let rag = item(&sim, "rag");
    let used = [
        Event::Used {
            key: rules::state::StackKey::common(rag),
            count: 1,
        },
        Event::Medicine(MedicineEvent::Used {
            kind: CureKind::Dressing,
            item: rag,
            heals: ql(8),
            well: true,
        }),
    ];
    let out = Event::Medicine(MedicineEvent::Out {
        kind: CureKind::Dressing,
        item: rag,
    });
    let report = |events: &[Event]| {
        let mut report = AwayReport {
            credited: Steps(600),
            ..AwayReport::default()
        };
        rules::Sink::now(&mut report, Steps(60));
        for e in events {
            rules::Sink::push(&mut report, e.clone());
        }
        report
    };
    let gone = report(&[used[0].clone(), used[1].clone(), out.clone()]);
    assert_eq!(gone.ran_out.get(&rag), Some(&Steps(60)));
    let more = report(&[
        used[0].clone(),
        used[1].clone(),
        out,
        used[0].clone(),
        used[1].clone(),
    ]);
    assert!(more.ran_out.is_empty(), "there was more of it");
    let mut joined = report(&[]);
    joined.join(gone.clone());
    assert_eq!(joined.ran_out.get(&rag), Some(&Steps(660)));
    joined.join(more);
    assert!(joined.ran_out.is_empty());
    joined.join(gone);
    joined.join(report(&[]));
    assert_eq!(joined.ran_out.get(&rag), Some(&Steps(1_860)));
}

#[test]
fn one_can_be_used_by_hand_out_of_a_fight() {
    let mut sim = sim();
    give(&mut sim, "rag", 2, 50);
    let rag = Command::Medicine(MedicineCmd::Use(item(&sim, "rag")));
    let unhurt = Refusal::Rule(medicine::REFUSED_UNHURT);
    assert_eq!(sim.check(&rag), Err(unhurt));
    sim.world.body.wounds = ql(3);
    run(&mut sim, &rag);
    assert_eq!(sim.world.body.wounds, Ql::ZERO, "never below none");
    sim.world.body.wounds = ql(3);
    let busy = Refusal::Rule(medicine::REFUSED_HANDS_BUSY);
    assert_eq!(sim.check(&rag), Err(busy));
    pass(&mut sim, 90);
    sim.world.body.wounds = ql(3);
    run(&mut sim, &rag);
    assert_eq!(left(&sim, "rag"), 0);
    // One salve at a time.
    give(&mut sim, "balm", 2, 50);
    let balm = Command::Medicine(MedicineCmd::Use(item(&sim, "balm")));
    sim.world.body.wounds = ql(30);
    run(&mut sim, &balm);
    let on = Refusal::Rule(medicine::REFUSED_SALVE_ON);
    assert_eq!(sim.check(&balm), Err(on));
}

/// Ten lessons (ticket 0698) bring a fifth more of what a cure teaches.
#[test]
fn healing_counts_its_lessons() {
    let taught = |n: u32| {
        let mut sim = sim();
        let healing = skill(&sim, "healing");
        sim.world.lessons.learned.insert(healing, n);
        give(&mut sim, "balm", 1, 50);
        sim.world.body.wounds = ql(30);
        let was = sim.world.skill(healing).0;
        let balm = Command::Medicine(MedicineCmd::Use(item(&sim, "balm")));
        run(&mut sim, &balm);
        sim.world.skill(healing).0 - was
    };
    let bare = taught(0);
    assert!(bare > 0);
    assert!(taught(10).abs_diff(bare * 6 / 5) <= 1);
}

#[test]
fn a_cure_must_do_something() {
    for wrong in [
        r#"cure: (kind: Dressing, level: "0")"#,
        r#"cure: (kind: Tonic, level: "0", lasts: "1m")"#,
        r#"cure: (kind: Salve, level: "0", mods: [(target: Healing, op: Pct("1%"))])"#,
    ] {
        let text = format!(
            r#"(items: [(id: "x", stack: true, weight: "1g", value: "0.01c", icon: "x", {wrong})],
                text: {{"item.x": "X", "item.x.about": "X."}})"#
        );
        let files = [("tiny.ron", TINY), ("x.ron", text.as_str())];
        let files = files.map(|(path, text)| ContentFile { path, text });
        assert!(Content::build(&files).is_err(), "{wrong}");
    }
}

/// A sim in a fight with some of everything, all of it asked for.
fn stocked(seed: u64, wounds: u32) -> Sim {
    let mut sim = Sim::new(content(), seed);
    for id in ["rag", "lint", "balm", "bitters", "cordial"] {
        give(&mut sim, id, 4, 20 + wounds / 2);
    }
    give(&mut sim, "field_apron", 1, 40);
    let pick = MedicineCmd::Pick {
        kind: CureKind::Tonic,
        pick: Pick::Item(item(&sim, "cordial")),
    };
    run(&mut sim, &Command::Medicine(pick));
    run(&mut sim, &Command::Medicine(MedicineCmd::Line(30)));
    fighting(&mut sim, wounds);
    sim
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// However a stretch is cut, and whether it is live or away, the bag, the
    /// clothes and the fight come to the same.
    #[test]
    fn cut_anywhere_or_away_it_is_one_world(
        seed in any::<u64>(), wounds in 0u32..68, cuts in prop::collection::vec(1u32..40_000, 1..6),
    ) {
        let whole: u32 = cuts.iter().sum::<u32>() / 60 * 60;
        let mut one = stocked(seed, wounds);
        let (mut cut, mut away) = (one.clone(), one.clone());
        run(&mut one, &Command::Advance { steps: whole });
        let mut left = whole;
        for steps in cuts {
            let steps = steps.min(left);
            run(&mut cut, &Command::Advance { steps });
            left -= steps;
        }
        prop_assert_eq!(&one.world, &cut.world);
        run(&mut away, &Command::Away { seconds: u64::from(whole / 60) });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: 7_777 });
        }
        prop_assert_eq!(&one.world, &away.world);
        prop_assert!(one.world.body.wounds <= Ql::MAX);
    }

    /// A save in the middle of it comes back whole.
    #[test]
    fn a_bag_in_use_comes_back_from_a_save(seed in any::<u64>(), steps in 0u32..60_000) {
        let mut sim = stocked(seed, 45);
        sim.apply_to(&Command::Advance { steps }, &mut Discard).unwrap();
        let made = Made::new("tests", ContentHash(sim.content.fingerprint));
        let text = save::to_text(&sim, &made, &save::SaveMeta::default());
        let (back, _, notes) = save::from_text(content(), &text).unwrap();
        prop_assert_eq!(notes, save::LoadNotes::default());
        prop_assert_eq!(back.world, sim.world);
    }
}
