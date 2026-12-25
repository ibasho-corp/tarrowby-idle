//! Combat on the game's own content (ticket 0208): the woodland edge,
//! fought with the starting sword and shield, kills rats, trains the sword,
//! Normal fighting and Fighting, and fills the bank with drops; how likely a
//! new character is to win against each of its creatures (ticket 0219).

use rules::combat::{CombatEvent, FightCmd};
use rules::gear::GearCmd;
use rules::state::Activity;
use rules::{Command, Event, Ql, Sim, Sink};

/// Counts the kills of one creature.
struct Kills(rules::CreatureId, u32);

impl Sink for Kills {
    fn push(&mut self, e: Event) {
        if let Event::Combat(CombatEvent::Killed { creature, .. }) = e
            && creature == self.0
        {
            self.1 += 1;
        }
    }
}

#[test]
fn the_woodland_edge_fought_with_a_sword_kills_rats_trains_and_drops() {
    let content = game::stages::own(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(content, 7);
    let c = &sim.content;
    let area = c
        .areas
        .names
        .get("woodland_edge")
        .expect("the woodland edge");
    let rat = c.creatures.names.get("large_rat").expect("the large rat");
    let skills: Vec<_> = ["swords", "footwork", "fighting"]
        .map(|s| c.skills.names.get(s).expect("a combat skill"))
        .into();
    let stacks = sim.world.bank.stacks.len();
    let before = sim.world.clone();
    let (weapon, _) = rules::combat::weapon(c, &sim.world).expect("a weapon");
    let sword = c.items.names.get("shortsword").expect("the sword");
    assert_eq!(sim.world.bank.instances[&weapon].item, sword);
    let mut kills = Kills(rat, 0);
    sim.apply_to(
        &Command::Fight(FightCmd::Engage {
            area,
            creature: Some(rat),
        }),
        &mut kills,
    )
    .expect("engages");
    // Ten minutes, a second at a time, while the fight lasts.
    for _ in 0..600 {
        if !matches!(sim.world.activity, Activity::Fighting(_)) {
            break;
        }
        sim.apply_to(&Command::Advance { steps: 60 }, &mut kills)
            .expect("time passes");
    }
    assert!(kills.1 >= 3, "{} rats in ten minutes", kills.1);
    for s in skills {
        assert!(sim.world.skill(s) > before.skill(s), "{s:?} didn't rise");
    }
    assert!(sim.world.bank.stacks.len() > stacks, "no drops");
    assert_eq!(sim.world.coins, before.coins);
}

/// What a new character fights with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum With {
    /// One of the tools, and no shield: as before ticket 0219.
    Tool(&'static str),
    /// The sword and the shield it starts with.
    Start,
}

/// Of a hundred fresh characters with `with` who fight one `creature`
/// unwounded, how many kill it before they flee, and the wounds it leaves
/// them on average.
fn wins(creature: &str, with: With) -> (u32, u32) {
    let content = game::stages::own(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
    let foe = content.creatures.names.get(creature);
    let foe = foe.unwrap_or_else(|| panic!("no {creature}"));
    let area = content.areas.names.get("woodland_edge");
    let area = area.unwrap_or_else(|| panic!("no woodland"));
    let run = |sim: &mut Sim, command: Command, sink: &mut dyn Sink| {
        sim.apply_to(&command, sink)
            .unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    };
    let fight = |seed: u64| {
        let mut sim = Sim::new(content.clone(), seed);
        if let With::Tool(tool) = with {
            let worn = std::mem::take(&mut sim.world.equipped);
            sim.world
                .bank
                .instances
                .retain(|id, _| !worn.values().any(|w| w == id));
            let item = content.items.names.get(tool);
            let mut all = sim.world.bank.instances.iter();
            let owned = all.find(|(_, i)| Some(i.item) == item);
            let (&id, _) = owned.unwrap_or_else(|| panic!("no {tool}"));
            let wear = Command::Gear(GearCmd::Wear(id));
            run(&mut sim, wear, &mut rules::event::Discard);
        }
        let mut kills = Kills(foe, 0);
        let engage = Command::Fight(FightCmd::Engage {
            area,
            creature: Some(foe),
        });
        run(&mut sim, engage, &mut kills);
        let fights = |sim: &Sim| matches!(&sim.world.activity, Activity::Fighting(f) if !f.resting);
        while kills.1 == 0 && fights(&sim) {
            run(&mut sim, Command::Advance { steps: 30 }, &mut kills);
        }
        (u32::from(kills.1 > 0), sim.world.body.wounds.0 / Ql::SCALE)
    };
    let all: Vec<(u32, u32)> = (0..100).map(fight).collect();
    let won = all.iter().map(|&(won, _)| won).sum();
    (
        won,
        all.iter().map(|&(_, wounds)| wounds).sum::<u32>() / 100,
    )
}

#[test]
fn a_new_character_is_safer_with_the_sword_and_the_shield_but_not_safe() {
    let foes = ["large_rat", "wild_boar", "black_wolf", "brown_bear"];
    let with = |with| foes.map(|foe| wins(foe, with));
    let [hatchet, start] = [With::Tool("hatchet"), With::Start].map(with);
    let [rat, boar, wolf, last] = start;
    assert!(rat.0 == 100 && rat.1 <= 2, "a rat is easy: {rat:?}");
    // The boar falls, but takes a fifth or so of what the character has
    // before it flees: not three in a row.
    assert!(boar.0 >= 95 && (12..=25).contains(&boar.1), "{boar:?}");
    assert!(boar.1 < hatchet[1].1);
    assert!(wolf.0 < 25 && last.0 == 0, "{start:?}");
    let safer = start
        .iter()
        .zip(&hatchet)
        .all(|(now, then)| now.0 >= then.0);
    assert!(safer, "{start:?} against {hatchet:?}");
}

/// Every word of `words` is painted, whatever lines they are on.
fn painted(h: &crate::H, words: &str) -> bool {
    let runs = h.game().buffer().texts();
    let all: String = runs.iter().flat_map(|run| [&*run.text, " "]).collect();
    all.contains(words)
}

#[test]
fn the_list_shows_all_that_a_creature_leaves() {
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_combat");
    h.steps(3);
    let shell = h.screen::<game::shell::Shell>().expect("the shell");
    let game::view::PageView::Combat(view) = &shell.view().page else {
        panic!("not combat");
    };
    let foes: Vec<_> = view.place.foes.clone();
    assert!(foes.len() > 3);
    for (n, foe) in foes.iter().enumerate() {
        // Its side of the page tells of the one the pointer is over.
        let item = game::pages::combat::target(0, n + 1);
        let (x, y) = crate::hit_px(&h, game::skin::widget::CREATURE, item).unwrap();
        h.point(x, y);
        h.steps(2);
        assert!(painted(&h, &foe.drops), "{}: {}", foe.name, foe.drops);
    }
}

/// What a tamed beast adds to a fight (ticket 0356): of what the character
/// deals with a sword of its level, a part worth having and never the most.
#[test]
fn a_beast_beside_you_is_a_help_and_not_the_fighter() {
    use rules::ranch::beside;
    let content = game::stages::own(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
    let swords = [
        (0, "shortsword"),
        (20, "longsword_iron"),
        (45, "longsword_steel"),
        (70, "longsword_sky_steel"),
    ];
    let mut beasts: Vec<_> = content.species.iter().collect();
    beasts.retain(|(_, s)| s.beast.is_some());
    assert!(beasts.len() >= 5, "{}", beasts.len());
    for (species, def) in beasts {
        let level = def.level.whole().max(5);
        let mut sim = Sim::new(content.clone(), 1);
        sim.world.skills.fill(rules::Pts::points(level.into()));
        let (_, sword) = swords.iter().rev().find(|(at, _)| *at <= level).unwrap();
        let sword = content.items.names.get(sword).unwrap();
        let ql = Ql(u32::from(level) * Ql::SCALE);
        sim.world.grant(&content, sword, 1, ql);
        let mut held = sim.world.bank.instances.iter();
        let (&id, _) = held.rfind(|(_, i)| i.item == sword).unwrap();
        let wear = Command::Gear(GearCmd::Wear(id));
        sim.apply_to(&wear, &mut rules::event::Discard).unwrap();
        // The creature nearest its level, of those hunted: a camp's defenders
        // block and wear armor.
        let far = |c: &rules::content::kinds::creature::CreatureDef| {
            c.defense.0.abs_diff(rules::Pts::points(level.into()).0 / 2)
        };
        let (creature, _) = content
            .creatures
            .iter()
            .filter(|(_, c)| c.role.is_none())
            .min_by_key(|(_, c)| far(c))
            .unwrap();
        let standing = rules::combat::Foe {
            creature,
            prefix: None,
            wounds: rules::units::Wounds::ZERO,
            swing: shuyi::core::timer::Countdown::new(1),
        };
        let swing = rules::combat::swing::character(&content, &sim.world, &standing);
        let swing = swing.unwrap().0;
        let mean = |lo: u64, hi: u64, hit: u32, steps: u32| {
            lo.midpoint(hi) * u64::from(hit) / u64::from(steps.max(1)) / 1_000
        };
        let of = |ql: Ql| rules::units::apply_mults(ql.0.into(), &swing.mults);
        let own = mean(
            of(swing.damage.0),
            of(swing.damage.1),
            swing.hit.0,
            swing.steps,
        );
        let animal = rules::ranch::Animal::beast(species, 50);
        let guard = rules::combat::guard_of(&content, &standing, def.beast.as_ref().unwrap().kind);
        let part = |bond: u32| {
            let animal = rules::ranch::Animal {
                bond,
                ..animal.clone()
            };
            let beast = (&animal, def.beast.as_ref().unwrap());
            let strike = beside::strike_of(&content, &sim.world, beast, guard);
            let (lo, hi) = strike.damage;
            mean(lo.0.into(), hi.0.into(), strike.hit.0, strike.every) * 100 / own.max(1)
        };
        let (new, bonded) = (part(0), part(u32::MAX));
        assert!((12..=30).contains(&new), "{}: {new}%", def.id);
        assert!(bonded <= 40, "{}: {bonded}%", def.id);
    }
}

/// A beast may kill a foe that arrows still fly at: the next comes all the
/// same.
#[test]
fn an_archer_with_a_beast_goes_on_fighting() {
    use rules::ranch::{Animal, RanchCmd};
    let content = game::stages::own(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.skills.fill(rules::Pts::points(60));
    for (item, def) in content.items.iter() {
        let bow = def.tool.is_some() && def.id.ends_with("bow");
        if bow || def.id == "feathered_arrow" {
            let n = if bow { 1 } else { 5_000 };
            sim.world.grant(&content, item, n, Ql(60 * Ql::SCALE));
        }
    }
    let beasts = content.species.iter().filter(|(_, s)| s.beast.is_some());
    let (species, _) = beasts.last().expect("a beast");
    let id = rules::AnimalId(0);
    let animal = Animal::beast(species, 100);
    (sim.world.ranch.next, sim.world.ranch.animals) = (1, [(id, animal)].into());
    let along = Command::Ranch(RanchCmd::Beside { animal: Some(id) });
    let area = content.areas.names.get("woodland_edge").expect("an area");
    let rat = content.creatures.names.get("large_rat").expect("a rat");
    let engage = Command::Fight(FightCmd::Engage {
        area,
        creature: Some(rat),
    });
    let mut kills = Kills(rat, 0);
    let mut shot = false;
    for command in [along, engage] {
        sim.apply_to(&command, &mut kills).expect("begins");
    }
    for _ in 0..1_200 {
        sim.apply_to(&Command::Advance { steps: 30 }, &mut kills)
            .expect("time passes");
        shot |= matches!(&sim.world.activity, Activity::Fighting(f) if f.volley.is_some());
    }
    assert!(shot, "no arrow flew");
    assert!(kills.1 > 60, "{} rats in ten minutes", kills.1);
}

#[test]
fn the_hint_row_says_from_when_a_style_opens_and_why_a_creature_waits() {
    use game::pages::combat::{STYLE, target};
    use game::skin::widget;
    use game::view::{HoverRef, PageView};
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_combat");
    h.steps(3);
    let shell = h.screen::<game::shell::Shell>().expect("the shell");
    let content = &shell.session().sim.content;
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut view = shell.view().clone();
    let mut hint = |over: (u16, u32), locked: Option<&str>, lair: Option<&str>| {
        let PageView::Combat(page) = &mut view.page else {
            panic!("not combat");
        };
        page.place.locked = locked.map(str::to_owned);
        page.place.foes[0].lair = lair.map(str::to_owned);
        view.hover = Some(HoverRef {
            widget: over.0,
            item: over.1,
        });
        game::shell::hint::of(&view, &game::text::Text::of(&ctx))
    };
    let styles = &content.tuning.combat.styles;
    assert_eq!(styles.len(), 2);
    for (n, style) in (1..).zip(styles) {
        let words = hint((widget::BUTTON.0, STYLE + n), None, None);
        let from = format!(" From Fighting {}", style.from.whole());
        assert!(words.ends_with(&from), "{words}");
    }
    let focus = hint((widget::BUTTON.0, game::pages::combat::FOCUS), None, None);
    assert!(focus.starts_with("Focus: up to 10%"), "{focus}");
    let foe = (widget::CREATURE.0, target(0, 1));
    assert_eq!(hint(foe, None, None), "Click to fight only this creature");
    assert_eq!(hint(foe, None, Some("Back in 3h")), "Back in 3h");
    assert_eq!(hint(foe, Some("Needs this"), None), "Needs this");
}

#[test]
fn the_focus_bar_fills_with_the_foe_and_the_page_shows_what_it_gives() {
    let mut h = crate::in_the_world();
    h.show_debug("cheat_skill_50");
    h.show_debug("click_sidebar_combat__place_0__creature_4");
    h.steps(3);
    let you = |h: &crate::H| {
        let shell = h.screen::<game::shell::Shell>().expect("the shell");
        let game::view::PageView::Combat(page) = &shell.view().page else {
            panic!("not combat");
        };
        let foe = page.fight.as_ref().and_then(|f| f.foe.clone());
        (page.you.clone(), foe.is_some())
    };
    let (fresh, _) = you(&h);
    let focus = fresh.focus.expect("focus");
    assert_eq!((focus.total, focus.gives.as_str()), (3_600, "+0%"));
    h.steps(20 * 60);
    let (later, stands) = you(&h);
    assert!(stands, "it fell in twenty seconds");
    let focus = later.focus.expect("focus");
    assert!((1_190..1_215).contains(&focus.done), "{}", focus.done);
    assert_eq!(focus.gives, "+3%");
    // What the page says of a blow counts it.
    let damage = |facts: &[game::pages::combat::FactView]| facts[1].value.clone();
    assert_ne!(damage(&fresh.facts), damage(&later.facts));
}

#[test]
fn the_word_of_a_foes_condition_tells_what_it_changes() {
    use game::pages::combat::CONDITION;
    use game::skin::widget;
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_combat__place_0__creature_4");
    h.steps(2);
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut said = |id: &str| {
        let shell = h.screen_mut::<game::shell::Shell>().expect("the shell");
        let sim = &mut shell.session_mut().sim;
        let prefix = sim.content.prefixes.names.get(id)?;
        let Activity::Fighting(fight) = &mut sim.world.activity else {
            panic!("no fight");
        };
        fight.foe.as_mut().expect("a foe").prefix = Some(prefix);
        h.steps(1);
        let shell = h.screen::<game::shell::Shell>().expect("the shell");
        let mut view = shell.view().clone();
        view.hover = Some(game::view::HoverRef {
            widget: widget::BUTTON.0,
            item: CONDITION,
        });
        Some(game::shell::hint::of(&view, &game::text::Text::of(&ctx)))
    };
    let words = [
        ("hardy", "Hardy: 20% more defense"),
        ("sickly", "Sickly: 20% less damage, 10% less defense"),
        ("young", "Young: 25% less health, 10% less damage"),
        ("old", "Old: 25% more health, attacks 10% slower"),
        ("wary", "Wary: 15% more defense, 10% less damage"),
        ("frenzied", "Frenzied: attacks 20% faster, 10% less defense"),
        (
            "alpha",
            "Alpha: 50% more health, 50% more damage, 10% more defense, twice the loot",
        ),
    ];
    for (id, words) in words {
        // The public files have the first two.
        if let Some(said) = said(id) {
            assert_eq!(said, words);
        } else {
            assert!(!["hardy", "sickly"].contains(&id), "no {id}");
        }
    }
}
