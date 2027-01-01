//! The trap slot on the fight page (ticket 0737), all by mouse: which trap, for which
//! foes, what the foe is in, and the way to where traps are made.

use game::pages::bench_list::BenchMenu;
use game::pages::combat::{CombatView, THREAT, target};
use game::pages::traps::{TrapsView, does, item};
use game::shell::Shell;
use game::skin::widget;
use game::view::PageView;
use rules::combat::threat::Threat;
use rules::content::kinds::item::TrapDef;
use rules::{ItemId, Ql, Sim};

use crate::{H, click_hit, hit_px, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

fn page(h: &H) -> &PageView {
    &shell(h).view().page
}

fn fight(h: &H) -> &CombatView {
    let PageView::Combat(view) = page(h) else {
        panic!("not combat");
    };
    view
}

fn slot(h: &H) -> &TrapsView {
    let slot = fight(h).you.traps.as_ref();
    slot.unwrap_or_else(|| panic!("no slot"))
}

/// The fight page with traps of every kind held; none on the public files alone.
fn with_traps(all: &str) -> Option<H> {
    let mut h = in_the_world();
    sim(&h).content.items.find("jaw_trap_iron")?;
    for debug in all.split(',').chain(["click_sidebar_combat"]) {
        h.show_debug(debug);
        h.steps(3);
    }
    Some(h)
}

/// Opens the menu of kinds and clicks the row of the trap `id`, or of none.
fn pick(h: &mut H, id: Option<&str>) -> Option<ItemId> {
    let id = id.and_then(|id| Some(sim(h).content.items.find(id)?.0));
    click_hit(h, widget::BUTTON, item::KIND);
    h.steps(2);
    let menu = slot(h).kinds.as_ref();
    let rows = menu.map_or(&[][..], |menu| &menu.rows);
    let row = (0..).zip(rows).find(|(_, row)| row.item == id);
    let row = row.unwrap_or_else(|| panic!("no such row")).0;
    click_hit(h, widget::MODAL, row);
    h.steps(2);
    id
}

fn smithing_of_traps(h: &H) -> bool {
    let PageView::Workbench(view) = page(h) else {
        return false;
    };
    let shown = view.detail.as_ref().map(|d| d.name.as_str());
    shown.is_some_and(|name| name.ends_with("trap"))
}

#[test]
fn with_no_trap_the_slot_leads_to_where_they_are_made() {
    let Some(mut h) = with_traps("cheat_skill_50") else {
        return;
    };
    assert!(slot(&h).lack.is_some());
    assert!(hit_px(&h, widget::BUTTON, item::KIND).is_none());
    let buffer = h.game().buffer();
    let from = hit_px(&h, widget::BUTTON, item::FROM).expect("the setting");
    let mut needs = buffer
        .hits()
        .iter()
        .filter(|hit| hit.widget == widget::NEED);
    // The slot is beside the setting: the food has a way of its own.
    let way = needs.find(|hit| (hit.rect.y..hit.rect.y + hit.rect.h).contains(&from.1));
    let way = way.expect("a way").rect;
    h.click(way.x + 4, way.y + 4);
    h.steps(3);
    assert!(smithing_of_traps(&h));
}

#[test]
fn a_trap_and_its_foes_are_picked_by_mouse() {
    let Some(mut h) = with_traps("cheat_traps,cheat_skill_50") else {
        return;
    };
    assert_eq!(slot(&h).name, "No trap");
    let jaws = pick(&mut h, Some("jaw_trap_iron"));
    assert_eq!(sim(&h).world.hunt.traps.item, jaws);
    assert!(slot(&h).kinds.is_none() && slot(&h).name == "Iron jaw trap");

    // Each of the four, by the words the player reads.
    let all = [
        ("All fights", Threat::Easy),
        ("Fair and up", Threat::Fair),
        ("Hard and up", Threat::Hard),
        ("Deadly only", Threat::Deadly),
    ];
    for (n, (words, from)) in (0..4).zip(all).rev() {
        click_hit(&mut h, widget::BUTTON, item::FROM);
        h.steps(2);
        let menu = slot(&h).foes.as_ref().expect("the menu");
        assert_eq!(menu.rows.len(), 4);
        click_hit(&mut h, widget::MODAL, n);
        h.steps(2);
        assert_eq!(slot(&h).from, words);
        assert_eq!(sim(&h).world.hunt.traps.from, from);
    }

    // A click beside an open menu shuts it, and does nothing else.
    click_hit(&mut h, widget::BUTTON, item::KIND);
    h.steps(2);
    let foe = target(fight(&h).row, 1);
    click_hit(&mut h, widget::CREATURE, foe);
    h.steps(2);
    assert!(slot(&h).kinds.is_none() && fight(&h).fight.is_none());

    pick(&mut h, None);
    assert_eq!(sim(&h).world.hunt.traps.item, None);

    // The last row goes to where they are made.
    click_hit(&mut h, widget::BUTTON, item::KIND);
    h.steps(2);
    let rows = slot(&h).kinds.as_ref().expect("the menu").rows.len();
    assert_eq!(rows, 10);
    click_hit(&mut h, widget::MODAL, u32::try_from(rows).unwrap());
    h.steps(3);
    assert!(smithing_of_traps(&h));
    assert_ne!(shell(&h).ui().bench.menu, Some(BenchMenu::Trap));
}

#[test]
fn the_foe_in_a_trap_says_so_and_the_log_tells_of_it() {
    for (id, on, told) in [
        (
            "spike_trap_iron",
            "Spiked: 17.33 wounds",
            "Iron spike trap: 17.33 wounds",
        ),
        (
            "jaw_trap_iron",
            "Snared: 14% slower",
            "Iron jaw trap: 14% slower attacks",
        ),
        (
            "net_trap_iron",
            "Next 4 attacks miss",
            "Iron net trap: next 4 attacks miss",
        ),
    ] {
        let Some(mut h) = with_traps("cheat_traps,cheat_skill_50,click_sidebar_combat__place_0")
        else {
            return;
        };
        pick(&mut h, Some(id));
        let had: u64 = slot(&h).left.as_deref().unwrap().parse().unwrap();
        // The bear stands long enough to be looked at.
        click_hit(&mut h, widget::CREATURE, target(0, 4));
        h.steps(3);
        let view = fight(&h);
        let foe = view
            .fight
            .as_ref()
            .and_then(|f| f.foe.as_ref())
            .expect("a foe");
        let caught = foe.caught.as_ref().expect("in the trap");
        assert_eq!(caught.words, on);
        let log: Vec<&str> = view.blows.iter().map(|b| b.words.as_str()).collect();
        assert!(log.contains(&told), "{log:?}");
        assert_eq!(slot(&h).left.as_deref(), Some(&*(had - 1).to_string()));
        // Of spikes the slot says the wounds for this creature.
        if id == "spike_trap_iron" {
            let does = "Iron spike trap: Wounds the creature for 17.33";
            assert_eq!(slot(&h).does, does);
        }
    }
}

/// Where the trap changes how strong a creature is for the player, its row and its panel
/// show the trap by the word, and the hint has the word without one.
#[test]
fn the_word_for_how_strong_a_creature_is_counts_the_trap() {
    let Some(mut h) = with_traps("cheat_traps,cheat_skill_50") else {
        return;
    };
    let words = |h: &H| {
        let foes = fight(h).place.foes.iter();
        let words = foes.map(|foe| foe.threat.as_ref().unwrap().word.clone());
        words.collect::<Vec<_>>()
    };
    let bare = words(&h);
    assert!(
        fight(&h)
            .place
            .foes
            .iter()
            .all(|foe| foe.threat.as_ref().unwrap().trap.is_none())
    );
    pick(&mut h, Some("net_trap_iron"));
    let row = fight(&h).row;
    let mut less = 0;
    for (n, was) in bare.iter().enumerate() {
        let threat = fight(&h).place.foes[n].threat.clone().unwrap();
        let without = threat.trap.map(|trap| trap.without);
        let told = (threat.word != *was).then(|| format!("{was} without a trap"));
        assert_eq!(without, told);
        let Some(told) = told else { continue };
        less += 1;
        let (x, y) = hit_px(&h, widget::CREATURE, target(row, n + 1)).unwrap();
        h.point(x, y);
        h.steps(2);
        let said = |h: &H| {
            let texts = h.game().buffer().texts();
            texts.iter().any(|run| run.text.starts_with(&told))
        };
        assert!(said(&h), "the row's hint");
        click_hit(&mut h, widget::CREATURE, target(row, n + 1));
        h.steps(2);
        let (x, y) = hit_px(&h, widget::BUTTON, THREAT).expect("the word");
        h.point(x, y);
        h.steps(2);
        assert!(said(&h), "the panel's hint");
    }
    assert!(less > 0, "{bare:?}");
}

#[test]
fn the_last_trap_is_told_of_and_the_slot_keeps_the_kind() {
    let Some(mut h) = with_traps("cheat_skill_50,click_sidebar_combat__place_0") else {
        return;
    };
    let shell = h.screen_mut::<Shell>().expect("the shell");
    let sim = &mut shell.session_mut().sim;
    let content = sim.content.clone();
    let trap = content.items.find("net_trap_iron").expect("a net").0;
    sim.world.grant(&content, trap, 1, Ql(50 * Ql::SCALE));
    h.steps(2);
    pick(&mut h, Some("net_trap_iron"));
    click_hit(&mut h, widget::CREATURE, target(0, 1));
    h.steps(3);
    assert!(slot(&h).out && slot(&h).left.as_deref() == Some("0"));
    assert_eq!(slot(&h).name, "Iron net trap");
    let texts = h.game().buffer().texts();
    let said = texts
        .iter()
        .any(|run| run.text.contains("No iron net trap left"));
    assert!(
        said,
        "{:?}",
        texts.iter().map(|run| &*run.text).collect::<Vec<_>>()
    );
}

/// The menu, the bank's sheet and the recipe's say the same of one trap.
#[test]
fn every_sheet_says_what_a_trap_does_in_the_same_words() {
    let Some(h) = with_traps("cheat_traps") else {
        return;
    };
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let (text, fmt) = (game::text::Text::of(&ctx), game::fmt::Fmt::of(&ctx));
    let sim = sim(&h);
    for (id, def) in sim.content.items.iter() {
        let Some(trap) = def.trap else { continue };
        let ql = Ql(37 * Ql::SCALE);
        let words = does(trap, ql, &text, &fmt);
        let recipe = game::pages::wear_facts::short(sim, id, ql, &text, &fmt);
        assert_eq!(recipe.as_ref(), Some(&words), "{}", def.id);
        let sheet = game::pages::wear_facts::facts(sim, id, ql, &text, &fmt);
        assert!(sheet.iter().any(|fact| fact.value == words), "{}", def.id);
        let kind = match trap {
            TrapDef::Takes(_) => "of the creature's health",
            TrapDef::Wounds(_) => panic!("{} says wounds", def.id),
            TrapDef::Slows(_) => "slower",
            TrapDef::Misses(_) => "miss",
        };
        assert!(words.contains(kind), "{words}");
    }
}

/// What goes on after the fight is said beside the trap's slot, inside the page.
#[test]
fn a_fight_with_a_trap_says_what_goes_on_after_it() {
    let Some(mut h) =
        with_traps("cheat_traps,cheat_skill_50,click_card_0__sidebar_combat__place_0")
    else {
        return;
    };
    pick(&mut h, Some("spike_trap_iron"));
    click_hit(&mut h, widget::CREATURE, target(0, 1));
    h.steps(3);
    let then = fight(&h).then.clone();
    let then = then.unwrap_or_else(|| panic!("nothing after it"));
    assert_eq!(then, "Then back to: Birch tree");
    let texts = h.game().buffer().texts();
    let at = |words: &str| {
        let run = texts.iter().find(|run| *run.text == *words);
        run.unwrap_or_else(|| panic!("{words} isn't drawn"))
    };
    assert_eq!(at("Iron spike trap").text, *slot(&h).name);
    // The page's inside ends above its stitches.
    let line = at(&then).rect;
    assert!(line.y + line.h <= 692, "{line:?}");
}
