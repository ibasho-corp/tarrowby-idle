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
        // (A boar and a bear leave too much for it until corpses come with the content.)
        if foe.drops.len() > 40 {
            continue;
        }
        let item = game::pages::combat::target(0, n + 1);
        let (x, y) = crate::hit_px(&h, game::skin::widget::CREATURE, item).unwrap();
        h.point(x, y);
        h.steps(2);
        assert!(painted(&h, &foe.drops), "{}: {}", foe.name, foe.drops);
    }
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
    let foe = (widget::CREATURE.0, target(0, 1));
    assert_eq!(hint(foe, None, None), "Click to fight only this creature");
    assert_eq!(hint(foe, None, Some("Back in 3h")), "Back in 3h");
    assert_eq!(hint(foe, Some("Needs this"), None), "Needs this");
}
