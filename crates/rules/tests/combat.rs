//! Combat v1 (`docs/architecture.md` §10.5, ticket 0208): engaging an area
//! kills its creatures, trains the weapon's skill, Normal fighting and
//! Fighting, and fills the bank; swings as checks (goldens); the draws
//! each event takes; the flee line and death; natural healing; refusals;
//! a day of combat for the bench. Ticket 0219: shields block, and what is
//! worn is used.

use std::sync::Arc;

use rules::combat::{self, CombatEvent, FightCmd, swing};
use rules::content::fixtures::{TINY, tiny};
use rules::content::kinds::loot::{LootDef, LootRow};
use rules::content::{Content, ContentFile};
use rules::gear::GearCmd;
use rules::state::{Activity, StackKey};
use rules::{
    AreaId, Chance, Command, CreatureId, Event, ItemId, Mult, Pts, Ql, Refusal, Sim, Sink, SkillId,
};
use shuyi_core::{SimRng, TurnRules};

/// Keeps every event (the live sink keeps a capped number).
#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn skill(sim: &Sim, name: &str) -> SkillId {
    sim.content
        .skills
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no skill {name}"))
}

fn engage(creature: Option<CreatureId>) -> Command {
    Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature,
    })
}

/// A new world on the tiny content fighting at the edge of the wood.
fn fighting(seed: u64) -> Sim {
    let mut sim = Sim::new(tiny(), seed);
    if let Err(r) = sim.apply(&engage(None)) {
        panic!("engage refused: {r:?}");
    }
    sim
}

/// Advances `sim` by `steps`, keeping every event.
fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut all = All::default();
    if let Err(r) = sim.apply_to(&Command::Advance { steps }, &mut all) {
        panic!("time refused: {r:?}");
    }
    all.0
}

fn combat_events(events: &[Event]) -> Vec<&CombatEvent> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Combat(c) => Some(c),
            _ => None,
        })
        .collect()
}

#[test]
fn engaging_with_a_hatchet_kills_rats_trains_and_fills_the_bank() {
    let mut sim = fighting(7);
    let before = sim.world.clone();
    let events = advance(&mut sim, 30 * 60 * 60);
    let rat = sim.content.creatures.names.get("large_rat").expect("rat");
    let kills = combat_events(&events)
        .into_iter()
        .filter(|c| matches!(c, CombatEvent::Killed { creature, .. } if *creature == rat))
        .count();
    assert!(kills >= 10, "{kills} kills in half an hour");
    assert_eq!(sim.world.stats.kills, u64::try_from(kills).unwrap());
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
    for name in ["hatchet", "fighting"] {
        let s = skill(&sim, name);
        assert!(sim.world.skill(s) > before.skill(s), "{name} didn't rise");
    }
    // Woodcutting isn't trained by fighting.
    let wc = skill(&sim, "woodcutting");
    assert_eq!(sim.world.skill(wc), before.skill(wc));
    let log = sim.content.items.names.get("log_birch").expect("log");
    assert!(sim.world.bank.count(StackKey::common(log)) > 0, "no drops");
    assert_eq!(sim.world.coins, before.coins);
}

#[test]
fn a_swing_is_a_check_golden() {
    let mut sim = Sim::new(tiny(), 7);
    sim.apply(&engage(None)).expect("engage");
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("not fighting");
    };
    let mut foe = fight.foe.clone().expect("a foe");
    foe.prefix = None;
    let (mine, _, weapon_skill) =
        swing::character(&sim.content, &sim.world, &foe).expect("a weapon");
    assert_eq!(weapon_skill, skill(&sim, "hatchet"));
    // hatchet 1 + Fighting 1 / 10 + tool_bonus(QL 20) 2 + char_bonus(10) 0
    assert_eq!(mine.eff, Pts(3_100_000));
    assert_eq!(mine.defense, Pts::points(3));
    // success(+0.1) = 50% + 48% x 0.1 / 40
    assert_eq!(mine.hit, Chance(501_200_000));
    assert_eq!(mine.crit, Chance(50_000_000));
    assert_eq!(mine.damage, (Ql(20_000), Ql(60_000)));
    // ql_damage(20) = 0.7; Might at its base: x1; no armour against Slash.
    assert_eq!(mine.mults, [Mult(7_000), Mult(10_000), Mult(10_000)]);
    assert_eq!(mine.steps, 180);
    // A hardy rat's defense is 20% higher.
    let hardy = sim.content.prefixes.names.get("hardy").expect("hardy");
    foe.prefix = Some(hardy);
    let (vs_hardy, _, _) = swing::character(&sim.content, &sim.world, &foe).expect("a weapon");
    assert_eq!(vs_hardy.defense, Pts(3_600_000));

    let theirs = swing::foe(&sim.content, &sim.world, &foe);
    assert_eq!(theirs.eff, Pts::points(4));
    // defense 30 + Fighting 1 / 10
    assert_eq!(theirs.defense, Pts(30_100_000));
    // success(-26.1) = 50% - 48% x 26.1 / 40
    assert_eq!(theirs.hit, Chance(186_800_000));
    assert_eq!(theirs.damage, (Ql(5_000), Ql(20_000)));
    assert_eq!(theirs.mults, [Mult(10_000)]);
    assert_eq!(theirs.steps, 144);
}

#[test]
fn the_first_blows_of_seed_7_are_frozen() {
    let mut sim = fighting(7);
    let events = advance(&mut sim, 20 * 60);
    let blows: Vec<String> = combat_events(&events)
        .into_iter()
        .map(|c| match c {
            CombatEvent::Swung {
                hit, crit, damage, ..
            } => format!("me {hit} {crit} {}", damage.0),
            CombatEvent::Struck {
                hit, crit, damage, ..
            } => {
                format!("it {hit} {crit} {}", damage.0)
            }
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(blows, GOLDEN_BLOWS, "{blows:#?}");
}

/// The combat events of the first 20 s of seed 7 on the tiny content.
const GOLDEN_BLOWS: [&str; 14] = [
    "it true false 18597",
    "me false false 0",
    "it false false 0",
    "me true false 36651",
    "it false false 0",
    "me true false 28458",
    "it false false 0",
    "me true false 17535",
    "it false false 0",
    "it false false 0",
    "me false false 0",
    "it false false 0",
    "me true false 31386",
    "it false false 0",
];

#[test]
fn a_loot_roll_golden() {
    let meat = ItemId(1);
    let bone = ItemId(2);
    let table = LootDef {
        id: "t".to_owned(),
        rolls: 2,
        nothing: 50,
        entries: vec![LootRow {
            item: meat,
            weight: 50,
            count: (1, 3),
            ql: None,
        }],
        always: vec![LootRow {
            item: bone,
            weight: 1,
            count: (1, 2),
            ql: Some((Ql(300_000), Ql(400_000))),
        }],
    };
    let drop_ql = Ql(200_000);
    let low = 0u32;
    let high = u32::MAX;
    // Nothing, then meat (the most of it); the bone from the first roll's
    // count draw (the least of it).
    let drops = rules::loot::drops(&table, Mult::ONE, drop_ql, &[[low, low], [high, high]]);
    let got: Vec<(ItemId, u64, Ql)> = drops.iter().map(|d| (d.item, d.count, d.ql)).collect();
    assert_eq!(
        got,
        [(meat, 3, drop_ql), (bone, 1, Ql(300_000))],
        "{drops:?}"
    );
    // The middle of the draws: nothing at x1.0 (weights 50:50) ...
    let mid = u32::MAX / 2 - 1_000;
    let plain = rules::loot::drops(&table, Mult::ONE, drop_ql, &[[mid, 0]]);
    assert_eq!(plain.iter().filter(|d| d.item == meat).count(), 0);
    // ... meat with a loot bonus of x1.5 (nothing weighs 33 against 50).
    let lucky = rules::loot::drops(&table, Mult(15_000), drop_ql, &[[mid, 0]]);
    assert_eq!(lucky.iter().filter(|d| d.item == meat).count(), 1);
}

/// `rng` after `n` raw draws.
fn after(rng: &SimRng, n: usize) -> SimRng {
    let mut r = rng.clone();
    for _ in 0..n {
        r.next_u32();
    }
    r
}

#[test]
fn a_swing_draws_four_a_loot_roll_two_a_spawn_two() {
    let mut sim = Sim::new(tiny(), 11);
    let start = sim.world.rng.clone();
    sim.apply(&engage(None)).expect("engage");
    assert_eq!(sim.world.rng.world, after(&start.world, 2), "a spawn");
    assert_eq!(sim.world.rng.combat, start.combat);
    // The rat swings first (2.4 s), then the character (3 s).
    let rng = sim.world.rng.clone();
    advance(&mut sim, 144);
    assert_eq!(
        sim.world.rng.combat,
        after(&rng.combat, 4),
        "the foe's swing"
    );
    advance(&mut sim, 36);
    assert_eq!(
        sim.world.rng.combat,
        after(&rng.combat, 8),
        "the character's swing"
    );
    // Over half an hour: each swing 4, each kill one loot roll (2) and one
    // spawn (2), and nothing else.
    let rng = sim.world.rng.clone();
    let events = advance(&mut sim, 30 * 60 * 60);
    let c = combat_events(&events);
    let swings = c
        .iter()
        .filter(|e| matches!(e, CombatEvent::Swung { .. } | CombatEvent::Struck { .. }))
        .count();
    let kills = c
        .iter()
        .filter(|e| matches!(e, CombatEvent::Killed { .. }))
        .count();
    let spawns = c
        .iter()
        .filter(|e| matches!(e, CombatEvent::Spawned { .. }))
        .count();
    assert!(kills > 0);
    assert_eq!(sim.world.rng.combat, after(&rng.combat, 4 * swings));
    assert_eq!(sim.world.rng.loot, after(&rng.loot, 2 * kills));
    assert_eq!(sim.world.rng.world, after(&rng.world, 2 * spawns));
    assert_eq!(sim.world.rng.work, rng.work);
}

/// The tiny content with the character's defense at 0 and the flee line
/// at 100: rats wound it, and it fights to the death.
fn deadly() -> Arc<Content> {
    let text = TINY
        .replace("defense: \"30\"", "defense: \"0\"")
        .replace("flee_at: \"70\"", "flee_at: \"100\"");
    let file = ContentFile {
        path: "deadly.ron",
        text: &text,
    };
    Arc::new(Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}")))
}

/// Advances `sim` a step at a time until it stops fighting (at most an
/// hour); says every event.
fn until_not_fighting(sim: &mut Sim) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..60 * 60 * 60 {
        all.extend(advance(sim, 1));
        if !matches!(sim.world.activity, Activity::Fighting(_)) {
            return all;
        }
    }
    panic!("still fighting after an hour");
}

/// The tiny content with shields: a good one worn from the start, whose
/// chance to block is `block` at skill 0 and all of it at 100.
fn shielded(block: &str) -> Arc<Content> {
    let shield = |id: &str| {
        format!(
            r#"(id: "{id}", tags: ["shield"], weight: "2kg", value: "40.00c", icon: "{id}",
             equip: (slot: "off_hand", shield: "buckler")),"#
        )
    };
    let text = TINY
        .replace(
            r#"        (id: "saw", tags: ["tool"],"#,
            &format!(
                "{}{}        (id: \"saw\", tags: [\"tool\"],",
                shield("buckler"),
                shield("board")
            ),
        )
        .replace(
            r#"        (id: "fighting", kind: Combat,"#,
            r#"        (id: "shields", kind: Combat, icon: "s"),
        (id: "buckler", kind: Combat, parent: "shields", parent_share: "20%", icon: "b"),
        (id: "fighting", kind: Combat,"#,
        )
        .replace(
            r#"("saw", "20")], coins"#,
            r#"("saw", "20"), ("board", "30")], worn: [("buckler", "20")], coins"#,
        )
        .replace(
            r#"flee_at: "70""#,
            &format!(
                r#"flee_at: "70", block: [("0", "{block}"), ("100", "100%")], block_gain: "1""#
            ),
        )
        .replace(
            r#""item.log_{m}": "#,
            r#""skill.shields": "Shields", "skill.buckler": "Buckler", "item.buckler": "Buckler",
        "item.buckler.about": "A shield.", "item.board": "Board", "item.board.about": "A board.",
        "item.log_{m}": "#,
        );
    let file = ContentFile {
        path: "shielded.ron",
        text: &text,
    };
    Arc::new(Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}")))
}

#[test]
fn a_shield_blocks_by_its_skill_and_quality_golden() {
    let mut sim = Sim::new(shielded("0%"), 7);
    let buckler = skill(&sim, "buckler");
    // buckler 1 + Shields 1 / 10 + tool_bonus(QL 20) 2
    let block = |sim: &Sim| swing::block(&sim.content, &sim.world);
    assert_eq!(block(&sim), Some((buckler, Chance(31_000_000))));
    sim.world.skills[usize::from(buckler.0)] = Pts::points(50);
    assert_eq!(block(&sim), Some((buckler, Chance(521_000_000))));
    // Worn, it helps less; gone, the other shield takes its place.
    let (worn, _) = combat::shield(&sim.content, &sim.world).expect("a shield");
    let held = sim
        .world
        .bank
        .instances
        .get_mut(&worn)
        .expect("it is owned");
    held.ql = Ql(held.ql.0 / 2);
    assert_eq!(block(&sim), Some((buckler, Chance(511_000_000))));
    sim.world.bank.instances.remove(&worn);
    assert_eq!(block(&sim), Some((buckler, Chance(531_000_000))));
    // With none, nothing is blocked.
    let bare = Sim::new(tiny(), 7);
    assert_eq!(block(&bare), None);
}

#[test]
fn a_block_takes_the_whole_blow_and_trains_the_shields_skill() {
    // Everything that would hit is blocked.
    let mut sim = Sim::new(shielded("100%"), 7);
    sim.apply(&engage(None)).expect("engage");
    let before = sim.world.clone();
    let events = advance(&mut sim, 10 * 60 * 60);
    let struck = combat_events(&events).into_iter().filter_map(|c| match *c {
        CombatEvent::Struck {
            hit,
            blocked,
            damage,
            ..
        } => Some((hit, blocked, damage)),
        _ => None,
    });
    let blows: Vec<(bool, bool, Ql)> = struck.collect();
    assert!(
        blows
            .iter()
            .all(|&(hit, _, wounds)| !hit && wounds == Ql::ZERO)
    );
    assert!(blows.iter().any(|&(_, blocked, _)| blocked));
    assert!(blows.iter().any(|&(_, blocked, _)| !blocked), "a miss");
    assert_eq!(sim.world.body.wounds, Ql::ZERO);
    for name in ["buckler", "shields"] {
        let s = skill(&sim, name);
        assert!(sim.world.skill(s) > before.skill(s), "{name} didn't rise");
    }

    // The same blows fall with no shield, and only then teach it nothing:
    // a block draws no luck of its own.
    let mut bare = Sim::new(shielded("100%"), 7);
    let shields = [("buckler"), ("board")].map(|n| bare.content.items.names.get(n));
    let bank = &mut bare.world.bank.instances;
    bank.retain(|_, i| !shields.contains(&Some(i.item)));
    bare.apply(&engage(None)).expect("engage");
    let events = advance(&mut bare, 10 * 60 * 60);
    let hits = combat_events(&events)
        .into_iter()
        .filter(|c| matches!(c, CombatEvent::Struck { hit: true, .. }))
        .count();
    assert_eq!(hits, blows.iter().filter(|b| b.1).count());
    assert_eq!(bare.world.rng, sim.world.rng);
}

#[test]
fn what_is_worn_is_used_and_kept() {
    let mut sim = Sim::new(shielded("0%"), 5);
    let wear = |id| Command::Gear(GearCmd::Wear(id));
    let owned = |sim: &Sim, name: &str| {
        let item = sim.content.items.names.get(name);
        let mut all = sim.world.bank.instances.iter();
        *all.find(|(_, i)| Some(i.item) == item).expect(name).0
    };
    let (buckler, board, saw) = (
        owned(&sim, "buckler"),
        owned(&sim, "board"),
        owned(&sim, "saw"),
    );
    let in_use = |sim: &Sim| combat::shield(&sim.content, &sim.world).map(|(id, _)| id);
    // Worn from the start, though a better one is owned.
    assert_eq!(in_use(&sim), Some(buckler));
    let sell = |id| {
        Command::Bank(rules::bank_cmd::BankCmd::Sell {
            what: rules::Holding::Instance(id),
            count: 1,
        })
    };
    assert!(sim.check(&sell(buckler)).is_err(), "what is worn is kept");
    let hash = sim.hash();
    let unknown = wear(rules::ids::InstanceId(900));
    assert_eq!(sim.apply(&unknown), Err(Refusal::Unknown));
    let no_gear = Err(Refusal::Rule(rules::gear::REFUSED_NOT_WORN));
    assert_eq!(sim.apply(&wear(saw)), no_gear);
    assert_eq!(sim.hash(), hash);
    sim.apply(&wear(board)).expect("worn");
    assert_eq!(in_use(&sim), Some(board));
    assert_eq!(sim.check(&sell(owned(&sim, "buckler"))), Ok(()));
    // The weapon in the other hand is the hatchet still.
    let (weapon, _) = combat::weapon(&sim.content, &sim.world).expect("a weapon");
    assert_eq!(weapon, owned(&sim, "hatchet"));
}

#[test]
fn at_the_flee_line_the_character_steps_back_and_goes_on() {
    let mut sim = fighting(3);
    let tuning = &sim.content.tuning.combat;
    let (flee_at, return_at) = (tuning.flee_at, tuning.return_at);
    sim.world.body.wounds = Ql(flee_at.0 - 1);
    let (mut fled, mut rested) = (false, false);
    for _ in 0..60 * 60 * 60 {
        let wounds = sim.world.body.wounds;
        for event in advance(&mut sim, 1) {
            assert!(!matches!(event, Event::Stopped { .. }), "{event:?}");
            match event {
                Event::Combat(CombatEvent::Fled) => {
                    assert!(sim.world.body.wounds >= flee_at);
                    fled = true;
                }
                Event::Combat(CombatEvent::Rested) => {
                    assert!(fled && sim.world.body.wounds <= return_at, "{wounds:?}");
                    rested = true;
                }
                _ => {}
            }
        }
        let Activity::Fighting(fight) = &sim.world.activity else {
            panic!("the fight ended: {:?}", sim.world.activity);
        };
        assert!(!(fight.resting && fight.foe.is_some()), "a foe in a rest");
        if rested {
            assert!(fight.foe.is_some(), "the next one comes at once");
            return;
        }
    }
    panic!("no rest in an hour");
}

#[test]
fn a_fight_can_begin_with_a_rest() {
    let mut sim = Sim::new(tiny(), 3);
    sim.world.body.wounds = Ql(80 * Ql::SCALE);
    sim.apply(&engage(None)).expect("engage");
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("not fighting");
    };
    assert!(fight.resting && fight.foe.is_none());
    // From 80 to 20 at twice the pace, one wound each 7.5 s; none after the
    // last.
    let events = advance(&mut sim, 60 * 450);
    assert!(events.contains(&Event::Combat(CombatEvent::Rested)));
    assert_eq!(sim.world.body.wounds, sim.content.tuning.combat.return_at);
}

#[test]
fn death_wears_gear_and_keeps_coins_and_items() {
    let mut sim = Sim::new(deadly(), 5);
    sim.apply(&engage(None)).expect("engage");
    let (weapon, _) = combat::weapon(&sim.content, &sim.world).expect("a weapon");
    sim.world.body.wounds = Ql(Ql::MAX.0 - 1);
    let coins = sim.world.coins;
    let before = sim.world.bank.instances.clone();
    let events = until_not_fighting(&mut sim);
    let Activity::Dead { timer, .. } = sim.world.activity else {
        panic!("not dead: {:?}", sim.world.activity);
    };
    assert_eq!(timer.length(), 60 * 60);
    assert_eq!(sim.world.coins, coins);
    assert_eq!(sim.world.stats.deaths, 1);
    let tuning = &sim.content.tuning.combat;
    assert_eq!(sim.world.body.wounds, tuning.wounds_after_death);
    let item = before[&weapon].item;
    let held = sim.world.bank.instances.of(item);
    let held: Vec<_> = held.map(|(_, i)| i.clone()).collect();
    let [hatchet] = &held[..] else {
        panic!("{held:?}");
    };
    // Ten minutes' worth, each a hundredth of what is left, and the fight's.
    let left = (0..10).fold(before[&weapon].ql, |ql, _| Ql(ql.0 - ql.0 / 100));
    assert!(hatchet.ql <= left && hatchet.ql.0 > left.0 * 9 / 10);
    assert_eq!(hatchet.best, before[&weapon].best);
    // The saw isn't a weapon: untouched.
    let others = |all: &rules::state::Singles| {
        let others = all.values().filter(|i| i.item != item).cloned();
        others.collect::<Vec<_>>()
    };
    assert_eq!(others(&sim.world.bank.instances), others(&before));
    assert_ne!(others(&before).len(), 0);
    assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Combat(CombatEvent::Died { .. })))
    );
    // Dead, nothing can start; a minute later the character is back.
    assert_eq!(sim.check(&engage(None)), Err(Refusal::Busy));
    assert_eq!(sim.check(&Command::Stop), Err(Refusal::Busy));
    let mut home = sim.clone();
    advance(&mut sim, 60 * 60);
    // In the fight it fell in, healing first.
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("not back: {:?}", sim.world.activity);
    };
    assert!(fight.resting && fight.beaten == 1);
    // Unless the player says no.
    home.apply(&Command::Fight(FightCmd::Flee)).expect("home");
    advance(&mut home, 60 * 60);
    assert_eq!(home.world.activity, Activity::Idle);
    assert_eq!(home.check(&engage(None)), Ok(()));
}

#[test]
fn a_fight_to_the_death_happens_without_help() {
    let mut sim = Sim::new(deadly(), 9);
    sim.apply(&engage(None)).expect("engage");
    let events = until_not_fighting(&mut sim);
    assert!(matches!(sim.world.activity, Activity::Dead { .. }));
    let died = |e: &&Event| matches!(e, Event::Combat(CombatEvent::Died { .. }));
    assert_eq!(events.iter().filter(died).count(), 1);
    // It goes back, and falls again.
    let events = advance(&mut sim, 6 * 60 * 60 * 60);
    assert!(events.iter().filter(died).count() > 1);
    assert_ne!(sim.world.activity, Activity::Idle);
}

#[test]
fn natural_healing_takes_a_wound_away_every_period() {
    let mut sim = Sim::new(tiny(), 1);
    let body = &sim.content.tuning.body;
    let (every, by) = (body.heal_every, body.heal_by);
    sim.world.body.wounds = Ql(10 * Ql::SCALE);
    // A loaded wound with no clock heals at once and starts the clock.
    advance(&mut sim, 1);
    assert_eq!(sim.world.body.wounds, Ql(10 * Ql::SCALE - by.0));
    advance(&mut sim, every - 1);
    assert_eq!(sim.world.body.wounds, Ql(10 * Ql::SCALE - by.0));
    advance(&mut sim, 1);
    assert_eq!(sim.world.body.wounds, Ql(10 * Ql::SCALE - 2 * by.0));
    advance(&mut sim, every * 20);
    assert_eq!(sim.world.body.wounds, Ql::ZERO);
    // Healed, the clock is still: nothing is due.
    let hash = sim.hash();
    let now = sim.world.now;
    advance(&mut sim, 1);
    assert_eq!(sim.world.now.0, now.0 + 1);
    let mut was = sim.clone();
    was.world.now = now;
    assert_eq!(was.hash(), hash);
}

#[test]
fn engage_is_refused_when_it_cant_go() {
    let mut sim = Sim::new(tiny(), 1);
    let hash = sim.hash();
    let bad_area = Command::Fight(FightCmd::Engage {
        area: AreaId(sim.content.areas.len()),
        creature: None,
    });
    assert_eq!(sim.apply(&bad_area), Err(Refusal::Unknown));
    let bad_creature = engage(Some(CreatureId(sim.content.creatures.len())));
    assert_eq!(sim.apply(&bad_creature), Err(Refusal::Unknown));
    assert_eq!(
        sim.apply(&Command::Fight(FightCmd::Flee)),
        Err(Refusal::Rule(combat::REFUSED_NOT_FIGHTING))
    );
    assert_eq!(sim.hash(), hash, "a refusal changes nothing");
    sim.world.bank.instances.clear();
    assert_eq!(
        sim.apply(&engage(None)),
        Err(Refusal::Rule(combat::REFUSED_NO_WEAPON))
    );
}

#[test]
fn engaging_one_creature_fights_only_it_and_flee_stops() {
    let mut sim = Sim::new(tiny(), 2);
    let rat = sim.content.creatures.names.get("large_rat").expect("rat");
    sim.apply(&engage(Some(rat))).expect("engage");
    let events = advance(&mut sim, 10 * 60 * 60);
    assert!(combat_events(&events).iter().all(|e| match e {
        CombatEvent::Spawned { creature, .. } | CombatEvent::Killed { creature, .. } =>
            *creature == rat,
        _ => true,
    }));
    sim.apply(&Command::Fight(FightCmd::Flee)).expect("flee");
    assert_eq!(sim.world.activity, Activity::Idle);
}

#[test]
fn a_fight_saves_and_loads_mid_swing() {
    let mut sim = fighting(4);
    advance(&mut sim, 1_000);
    let made = shuyi_core::made::Made::new("tests", shuyi_core::made::ContentHash(1));
    let meta = rules::save::SaveMeta {
        saved_at_ms: 0,
        newest_wall_ms: 0,
        orphans: std::collections::BTreeMap::default(),
        opened: String::new(),
        guide: String::new(),
    };
    let text = rules::save::to_text(&sim, &made, &meta);
    let (mut back, _, notes) = rules::save::from_text(tiny(), &text).expect("loads");
    assert!(!notes.stopped);
    assert_eq!(back.world, sim.world);
    advance(&mut back, 5_000);
    advance(&mut sim, 5_000);
    assert_eq!(back.hash(), sim.hash());
}

#[test]
fn a_day_of_combat_for_the_bench() {
    let mut sim = combat::bench_fight(tiny(), 0x0601).expect("engages");
    let events = advance(&mut sim, 24 * 60 * 60 * 60);
    assert!(
        matches!(sim.world.activity, Activity::Fighting(_)),
        "the bench's fighter stopped: {:?}",
        events
            .iter()
            .rev()
            .find(|e| matches!(e, Event::Stopped { .. }))
    );
    assert!(sim.world.stats.kills > 1_000, "{}", sim.world.stats.kills);
}

#[test]
fn quickness_makes_the_swing_quicker() {
    let base = fighting(7);
    let plain = swing::character_steps(&base.content, &base.world);
    let text = TINY.replace(
        r#"(id: "reason", group: "wits", start: "10", base: "10")"#,
        r#"(id: "reason", group: "wits", start: "20", base: "10",
            per_point: [(target: SwingSpeed, op: Pct("-1%"))])"#,
    );
    assert_ne!(text, TINY);
    let file = ContentFile {
        path: "quick.ron",
        text: &text,
    };
    let content = Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}"));
    let quick = Sim::new(Arc::new(content), 7);
    let swing = swing::character_steps(&quick.content, &quick.world);
    // Ten points of 1%.
    assert_eq!(swing, plain.map(|steps| steps * 9 / 10));
}

/// The fight `sim` is in.
fn fight(sim: &Sim) -> &combat::Fight {
    match &sim.world.activity {
        Activity::Fighting(fight) => fight,
        other => panic!("{other:?}"),
    }
}

#[test]
fn choosing_the_foe_that_stands_leaves_it_as_it_is() {
    let mut sim = fighting(7);
    // Part way: the first swing has landed or missed, the foe's is near.
    advance(&mut sim, 200);
    let before = sim.world.clone();
    let foe = fight(&sim).foe.clone().expect("a foe");
    for creature in [Some(foe.creature), None, Some(foe.creature)] {
        sim.apply(&engage(creature)).expect("engage");
        assert_eq!(fight(&sim).pick, creature);
    }
    sim.apply(&engage(None)).expect("engage");
    assert_eq!(sim.world, before, "its wounds and every clock too");
}

#[test]
fn no_way_out_of_a_fight_brings_the_next_foe_sooner() {
    let ways: [&[Command]; 3] = [
        &[Command::Fight(FightCmd::Flee)],
        &[Command::Stop],
        &[Command::Start {
            action: rules::ActionId(0),
            target: None,
            until: rules::state::Until::Forever,
        }],
    ];
    // With a foe standing, and right after one died.
    for killed in [false, true] {
        for way in ways {
            let mut sim = fighting(7);
            if killed {
                while fight(&sim).foe.is_some() {
                    advance(&mut sim, 1);
                }
            } else {
                advance(&mut sim, 30);
            }
            let rat = sim.content.creatures.names.get("large_rat").expect("rat");
            let respawn = sim.content.creatures.get(rat).respawn;
            for command in way {
                sim.apply(command).expect("a way out");
            }
            let from = sim.world.now.0;
            sim.apply(&engage(Some(rat))).expect("engage");
            assert!(fight(&sim).foe.is_none(), "{killed} {way:?}");
            let kills = sim.world.stats.kills;
            while fight(&sim).foe.is_none() {
                advance(&mut sim, 1);
            }
            assert_eq!(
                sim.world.now.0 - from,
                u64::from(respawn),
                "{killed} {way:?}"
            );
            assert_eq!(sim.world.stats.kills, kills);
        }
    }
    // After the wait has passed, a foe comes at once.
    let mut sim = fighting(7);
    sim.apply(&Command::Stop).expect("stop");
    advance(&mut sim, 3_600);
    sim.apply(&engage(None)).expect("engage");
    assert!(fight(&sim).foe.is_some());
}

#[test]
fn a_creature_may_take_more_than_a_hundred_wounds() {
    let text = TINY.replace(r#"wounds_max: "20""#, r#"wounds_max: "480""#);
    assert_ne!(text, TINY);
    let file = ContentFile {
        path: "tiny.ron",
        text: &text,
    };
    let content = Arc::new(Content::build(&[file]).expect("it builds"));
    let mut sim = Sim::new(content, 7);
    for skill in &mut sim.world.skills {
        *skill = Pts::points(90);
    }
    sim.apply(&engage(None)).expect("engage");
    let mut most = 0;
    while sim.world.stats.kills == 0 {
        most = fight(&sim).foe.as_ref().map_or(most, |f| f.wounds.0);
        advance(&mut sim, 1);
    }
    assert!(most > 100 * Ql::SCALE, "it stood at {most}");
}
