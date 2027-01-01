//! Combat on the game's own content (ticket 0208): the woodland edge,
//! fought with the starting sword and shield, kills rats, trains the sword,
//! Normal fighting and Fighting, and fills the bank with drops; how likely a
//! new character is to win against each of its creatures (ticket 0219).

use rules::combat::{CombatEvent, FightCmd};
use rules::gear::GearCmd;
use rules::state::Activity;
use rules::units::Wounds;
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
    let skills: Vec<_> = ["swords", "fighting"]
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
            let owned = item.and_then(|item| sim.world.bank.instances.of(item).next());
            let (id, _) = owned.unwrap_or_else(|| panic!("no {tool}"));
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
        assert!(
            painted(&h, &foe.drops) || !game::has_private_files(),
            "{}: {}",
            foe.name,
            foe.drops
        );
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
    assert!(
        beasts.len() >= 5 || !game::has_private_files(),
        "{}",
        beasts.len()
    );
    for (species, def) in beasts {
        let level = def.level.whole().max(5);
        let mut sim = Sim::new(content.clone(), 1);
        sim.world.skills.fill(rules::Pts::points(level.into()));
        let (_, sword) = swords.iter().rev().find(|(at, _)| *at <= level).unwrap();
        let sword = content.items.names.get(sword).unwrap();
        let ql = Ql(u32::from(level) * Ql::SCALE);
        sim.world.grant(&content, sword, 1, ql);
        let held = sim.world.bank.instances.of(sword);
        let (id, _) = held.max_by_key(|(_, i)| i.ql).unwrap();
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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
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
    let PageView::Combat(page) = &view.page else {
        panic!("not combat");
    };
    let names: Vec<String> = page.you.styles.iter().map(|s| s.label.clone()).collect();
    let mut hint = |over: (u16, u32), locked: Option<&str>| {
        let PageView::Combat(page) = &mut view.page else {
            panic!("not combat");
        };
        page.place.locked = locked.map(str::to_owned);
        view.hover = Some(HoverRef {
            widget: over.0,
            item: over.1,
        });
        game::shell::hint::of(&view, &game::text::Text::of(&ctx))
    };
    let styles = &content.tuning.combat.styles;
    assert_eq!(names, ["Balanced", "Aggressive", "Defensive"]);
    assert_eq!(styles.len(), names.len());
    for ((n, style), name) in (STYLE..).zip(styles).zip(&names) {
        let words = hint((widget::BUTTON.0, n), None);
        assert!(words.starts_with(&format!("{name}: ")), "{words}");
        if n == STYLE {
            continue;
        }
        let from = format!(" From Fighting {}", style.from.whole());
        assert!(words.ends_with(&from), "{words}");
    }
    let foe = (widget::CREATURE.0, target(0, 1));
    assert_eq!(hint(foe, None), "Click to fight only this creature");
    assert_eq!(hint(foe, Some("Needs this")), "Needs this");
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
            "Alpha: 50% more health, 50% more damage, 10% more defense, twice the drops",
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

/// Lets the fight of `h` go on with no input, the pointer where it is, for ten seconds
/// at least and until some blows were seen: at every fourth frame, `frames` of them at
/// most, the words drawn are the wounds of both sides as the rules have them. Returns how
/// many different wounds of a foe were drawn.
fn told_as_it_is(h: &mut crate::H, frames: u32, what: &str) -> usize {
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..frames {
        if n > 150 && seen.len() > 3 {
            break;
        }
        // A hurt character would rest most of the time.
        let shell = h
            .screen_mut::<game::shell::Shell>()
            .unwrap_or_else(|| panic!("no shell"));
        let body = &mut shell.session_mut().sim.world.body;
        if body.wounds > Ql(50 * Ql::SCALE) {
            body.wounds = Ql::ZERO;
        }
        h.steps(4);
        let shell = h
            .screen::<game::shell::Shell>()
            .unwrap_or_else(|| panic!("no shell"));
        let sim = &shell.session().sim;
        let fmt = game::fmt::Fmt::from_text(|key| h.ctx().text(key).to_owned());
        let words = |now: Wounds, of: Wounds| {
            let (now, of) = (fmt.ql(now.0), fmt.ql(of.0));
            let parts = [("wounds", &now as _), ("of", &of as _)];
            h.ctx().text_with("combat.wounds", &parts)
        };
        let Activity::Fighting(fight) = &sim.world.activity else {
            continue;
        };
        let own = words(sim.world.body.wounds.into(), Ql::MAX.into());
        assert!(painted(h, &own), "{what}: the character's {own}");
        let Some(foe) = &fight.foe else { continue };
        let its = words(foe.wounds, rules::combat::health(&sim.content, foe));
        assert!(painted(h, &its), "{what}: the foe's {its}");
        seen.insert(foe.wounds);
    }
    seen.len()
}

#[test]
fn the_wounds_drawn_are_the_fights_wherever_the_pointer_rests() {
    use game::skin::widget;
    // One creature is fought by a click on it, or any of the place's; then nothing is
    // touched, the pointer on the row clicked or on a creature that may come.
    for (slot, rests) in [(1, 1), (0, 0), (0, 1)] {
        let mut h = crate::in_the_world();
        h.show_debug("click_sidebar_combat");
        h.steps(3);
        let row = |slot| game::pages::combat::target(0, slot);
        crate::click_hit(&mut h, widget::CREATURE, row(slot));
        let (x, y) = crate::hit_px(&h, widget::CREATURE, row(rests)).expect("its row");
        h.point(x, y);
        h.steps(2);
        let what = format!("slot {slot}, the pointer on {rests}");
        let seen = told_as_it_is(&mut h, 1_350, &what);
        let shell = h.screen::<game::shell::Shell>().expect("the shell");
        let doing = &shell.session().sim.world.activity;
        assert!(seen > 2, "{what}: {seen} blows were seen, {doing:?}");
    }
    // A camp's defenders, one after another.
    let mut h = crate::in_the_world();
    h.show_debug("cheat_skill_50");
    h.steps(2);
    h.show_debug("click_sidebar_combat__place_0__creature_1");
    h.steps(30);
    h.show_debug("cheat_camp");
    h.steps(10);
    h.show_debug("click_button_40");
    let (x, y) =
        crate::hit_px(&h, widget::CREATURE, game::pages::combat::target(0, 1)).unwrap_or_default();
    h.point(x, y);
    assert!(told_as_it_is(&mut h, 1_350, "a camp") > 2);
}

/// Whether the page of `h` tells of the creature under the pointer in the foe's place.
fn tells_of_another(h: &crate::H) -> bool {
    let shell = h.screen::<game::shell::Shell>();
    let shell = shell.unwrap_or_else(|| panic!("no shell"));
    let game::view::PageView::Combat(view) = &shell.view().page else {
        panic!("not combat");
    };
    view.preview.is_some()
}

/// While a fight runs its panel is the fight's, wherever the pointer rests: on the row
/// that is fought, on another creature's and off the list; between two foes and at rest
/// too (ticket 0759).
#[test]
fn the_panel_is_the_live_foes_wherever_the_pointer_rests() {
    use game::skin::widget;
    let row = |slot| game::pages::combat::target(0, slot);
    // Nothing is fought: the pointer tells of the creature under it.
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_combat");
    h.steps(3);
    let (x, y) = crate::hit_px(&h, widget::CREATURE, row(2)).expect("its row");
    h.point(x, y);
    h.steps(2);
    assert!(tells_of_another(&h), "no word of what might be fought");

    for rests in [Some(1), Some(2), Some(3), None] {
        let mut h = crate::in_the_world();
        h.show_debug("click_sidebar_combat");
        h.steps(3);
        crate::click_hit(&mut h, widget::CREATURE, row(1));
        let at = rests.map(|slot| crate::hit_px(&h, widget::CREATURE, row(slot)));
        let (x, y) = at.map_or((2, 2), |at| at.expect("its row"));
        h.point(x, y);
        h.steps(2);
        let what = format!("the pointer on {rests:?}");
        let seen = told_as_it_is(&mut h, 1_350, &what);
        assert!(seen > 2, "{what}: {seen} blows were seen");
        // Its waits and its rest are the fight's as well.
        for wounds in [Ql::ZERO, Ql(95 * Ql::SCALE)] {
            let shell = h.screen_mut::<game::shell::Shell>().expect("the shell");
            let world = &mut shell.session_mut().sim.world;
            let Activity::Fighting(fight) = &mut world.activity else {
                panic!("{what}: no fight");
            };
            fight.foe = None;
            world.body.wounds = wounds;
            for _ in 0..30 {
                h.steps(1);
                assert!(!tells_of_another(&h), "{what}: not the fight");
            }
        }
    }
}

/// The wounds the character steps back at are picked on the fight page, and what the
/// page tells of each creature follows at once (ticket 0757).
#[test]
fn the_wounds_to_step_back_at_are_picked_by_mouse() {
    use game::pages::combat::CombatView;
    use game::pages::step_back::LINE;
    use game::skin::widget;
    use game::view::PageView;
    fn page(h: &crate::H) -> &CombatView {
        let shell = h.screen::<game::shell::Shell>().expect("the shell");
        let PageView::Combat(page) = &shell.view().page else {
            panic!("not combat");
        };
        page
    }
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_combat");
    h.steps(3);
    assert_eq!(page(&h).you.step_back.words, "Rest at 70 wounds");
    let told = [(0, 50), (2, 90), (1, 70)].map(|(row, line)| {
        crate::click_hit(&mut h, widget::BUTTON, LINE);
        h.steps(2);
        let menu = page(&h).you.step_back.menu.as_ref().expect("the menu");
        assert_eq!(menu.rows.len(), 3);
        crate::click_hit(&mut h, widget::MODAL, row);
        h.steps(2);
        let page = page(&h);
        assert!(page.you.step_back.menu.is_none());
        assert_eq!(page.you.step_back.words, format!("Rest at {line} wounds"));
        assert_eq!(page.you.flee_at, line * 10_000);
        let foes = page.place.foes.iter();
        foes.map(|foe| foe.threat.clone()).collect::<Vec<_>>()
    });
    assert_ne!(told[0], told[1]);
    // Any other number is typed: the nearest there may be counts, once it is done.
    crate::click_hit(&mut h, widget::BUTTON, LINE);
    h.steps(2);
    for (typed, words, rests) in [("63", "63", 63), ("250", "99", 99), ("7", "7", 30)] {
        crate::click_hit(&mut h, widget::MODAL, game::shell::modal::hit::NUMBER);
        h.steps(2);
        h.type_text(typed);
        h.steps(2);
        let menu = page(&h).you.step_back.menu.as_ref().expect("the menu");
        assert!(menu.number.typing && menu.number.words == words, "{menu:?}");
        h.keys("Enter");
        h.steps(2);
        assert_eq!(
            page(&h).you.step_back.words,
            format!("Rest at {rests} wounds")
        );
        let menu = page(&h).you.step_back.menu.as_ref().expect("the menu");
        assert!(menu.rows.iter().all(|(row, _)| !row.lit));
    }
    crate::click_hit(&mut h, widget::MODAL, 1);
    h.steps(2);
    let foe = game::pages::combat::target(page(&h).row, 1);
    // An emptied field keeps the old number, by Enter and by a click elsewhere.
    for enter in [true, false] {
        crate::click_hit(&mut h, widget::BUTTON, LINE);
        h.steps(2);
        crate::click_hit(&mut h, widget::MODAL, game::shell::modal::hit::NUMBER);
        h.steps(2);
        h.keys("Backspace");
        h.steps(2);
        let menu = page(&h).you.step_back.menu.as_ref().expect("the menu");
        assert!(menu.number.typing && menu.number.words.is_empty());
        if enter {
            h.keys("Enter");
            h.steps(2);
        }
        crate::click_hit(&mut h, widget::CREATURE, foe);
        h.steps(2);
        assert!(page(&h).you.step_back.menu.is_none());
        assert_eq!(page(&h).you.step_back.words, "Rest at 70 wounds");
    }
    assert_eq!(page(&h).you.bands, [500_000, 700_000, 1_000_000]);
    // A click beside the open menu shuts it, and does nothing else.
    crate::click_hit(&mut h, widget::BUTTON, LINE);
    h.steps(2);
    crate::click_hit(&mut h, widget::CREATURE, foe);
    h.steps(2);
    assert!(page(&h).you.step_back.menu.is_none() && page(&h).fight.is_none());
}
