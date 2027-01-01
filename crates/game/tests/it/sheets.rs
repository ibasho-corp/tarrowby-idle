//! The combat page, the Arms and Tools sheets, the character page and the
//! settings page (ticket 0407): each page's view built on a fixture world
//! (fresh, in a fight, after a death) with a golden of each, then the
//! pages through the Harness on the game's own content, driven by clicks
//! alone (the game is mouse only, ADR-0011). Every check reads a view, the
//! world or the frame's hits, never cells.

use std::path::Path;
use std::sync::Arc;

use game::fmt::Fmt;
use game::pages::character::{self, CharacterBody};
use game::pages::combat::{self, LootLine, Threat};
use game::pages::settings::VolumePart;
use game::pages::{hunt, settings, sheet};
use game::shell::Shell;
use game::shell::intent::{Intent, PageRef};
use game::shell::state::UiState;
use game::skin::widget;
use game::text::Text;
use game::view::PageView;
use game::view::overlay::ToastKind;
use game::view::sidebar::RowKind;
use rules::cheat::CheatCmd;
use rules::combat::{CombatEvent, FightCmd};
use rules::content::ContentFile;
use rules::content::fixtures::TINY;
use rules::content::kinds::page::PageLayout;
use rules::state::{Activity, Rarity, StackKey};
use rules::units::Ql;
use rules::{Command, Content, Event, Sim};
use serde::Serialize;
use shuyi::core::timer::Countdown;
use shuyi::platform::ChosenFile;
use shuyi::prelude::test::Harness;
use shuyi::prelude::{Rect, SystemEvent};
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;
use shuyi::ui::platform_facts::{FilePicker, PlatformFacts, StoragePlace};

use crate::in_the_world as shell;

/// The fixture's pages on top of the rules' tiny content: a combat page,
/// a sheet (whose last host no tab names) and a character page.
// Stand-in ids and words for tests, invented.
const PAGES: &str = r#"(
    groups: [(id: "combat", sort: 20, icon: "group_combat"),
             (id: "character", sort: 30, icon: "group_character")],
    pages: [
        (id: "combat", group: "combat", layout: Combat, hosts: ["fighting", "normal_fighting"],
         icon: "page_combat", sort: 10, tabs: [(id: "areas", skills: ["fighting"])]),
        (id: "arms", group: "combat", layout: Sheet, hosts: ["hatchet", "fighting"],
         icon: "page_arms", sort: 20, tabs: [(id: "axes", skills: ["hatchet"])]),
        (id: "character", group: "character", layout: Character, hosts: ["woodcutting"],
         icon: "page_character", sort: 10,
         tabs: [(id: "characteristics"), (id: "skill_tree"), (id: "knacks")]),
    ],
    text: {
        "group.combat": "Combat", "group.character": "Character",
        "page.combat": "Combat", "page.arms": "Arms", "page.character": "Character",
        "tab.combat.areas": "Areas", "tab.arms.axes": "Axes",
        "tab.character.characteristics": "Characteristics",
        "tab.character.skill_tree": "Skill tree", "tab.character.knacks": "Knacks",
        "char_group.brawn": "Brawn", "char_group.wits": "Craft",
        "prefix.hardy": "Hardy",
    },
)"#;

/// The fixture content: the tiny content and its pages.
fn content() -> Arc<Content> {
    let files = [
        ContentFile {
            path: "tiny.ron",
            text: TINY,
        },
        ContentFile {
            path: "pages.ron",
            text: PAGES,
        },
    ];
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("the fixture builds: {e:?}")))
}

/// A fresh fixture world.
fn fresh() -> Sim {
    Sim::new(content(), 11)
}

/// A fixture world fighting large rats at the edge, two seconds in.
fn fighting() -> Sim {
    let mut sim = fresh();
    let c = &sim.content;
    let area = c
        .areas
        .names
        .get("edge")
        .unwrap_or_else(|| panic!("no edge"));
    let rat = c
        .creatures
        .names
        .get("large_rat")
        .unwrap_or_else(|| panic!("no rat"));
    let engage = Command::Fight(FightCmd::Engage {
        area,
        creature: Some(rat),
    });
    sim.apply_to(&engage, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("doesn't engage: {e:?}"));
    sim.apply_to(&Command::Advance { steps: 120 }, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("time doesn't pass: {e:?}"));
    sim
}

/// A fixture world whose character died a moment ago.
fn dead() -> Sim {
    let mut sim = fresh();
    sim.world.activity = Activity::Dead {
        timer: Countdown::new(3_600),
        fight: None,
    };
    sim.world.stats.deaths = 1;
    sim
}

/// The shell's state on tab `tab` of the content page `page`.
fn on_tab(page: &str, tab: u8) -> UiState {
    let mut ui = UiState::on(PageRef::from_id(page));
    ui.tabs.insert(ui.page.clone(), tab);
    ui
}

/// The combat page's state with `line` remembered of the fight.
fn after(line: &LootLine) -> UiState {
    UiState {
        loot: line.clone(),
        ..on_tab("combat", 0)
    }
}

/// The game's context, and English numbers.
fn ctx() -> shuyi::prelude::Ctx<game::Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// The golden `tests/views/<name>.ron` of `view`, written again with
/// `UPDATE_VIEWS=1`.
fn golden(name: &str, view: &impl Serialize) {
    let pretty = ron::ser::PrettyConfig::default().new_line("\n");
    let text = ron::ser::to_string_pretty(view, pretty).unwrap_or_else(|e| panic!("{e}")) + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/views/{name}.ron"));
    if std::env::var_os("UPDATE_VIEWS").is_some() {
        std::fs::write(&path, &text).unwrap_or_else(|e| panic!("{e}"));
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; write it with UPDATE_VIEWS=1 and read it",
            path.display()
        )
    });
    assert_eq!(text, want.replace("\r\n", "\n"), "{name}");
}

/// The great beast that is here is told of with all there is to know, and a click
/// fights it; once it is fought there is nothing left to click.
#[test]
fn a_great_beast_can_be_fought_while_it_is_here() {
    let ctx = ctx();
    let fmt = Fmt::of(&ctx);
    let mut sim = Sim::new(rules::content::fixtures::with_hunt(), 7);
    let content = Arc::clone(&sim.content);
    let text = Text::over(&ctx, &content.text);
    let build = |sim: &Sim| hunt::build(sim, &on_tab("combat", 1), &text, &fmt);
    let click = |view: &hunt::BeastsView| {
        let mut pointer = PointerInput::at(0, 0);
        let place = Rect::new(0, 0, 1, 1);
        pointer.clicked = Some(Hit::new(place, widget::CREATURE, 0));
        hunt::input(view, &mut on_tab("combat", 1), &pointer)
    };
    let view = build(&sim);
    let beast = &view.beasts[0];
    assert_eq!((view.beasts.len(), beast.id.as_str()), (1, "old_boar"));
    assert_eq!((beast.note.as_str(), beast.prize), ("From Fighting 10", 5));
    assert!(!beast.known && view.here.is_none());
    assert_eq!(view.none, "The first one comes from Fighting 10.");
    assert_eq!(click(&view), []);

    sim.world.skills.fill(rules::Pts::points(20));
    let view = build(&sim);
    assert!(view.beasts[0].known);
    assert_eq!(view.beasts[0].note, "Not beaten yet");
    let none = |sim: &Sim| build(sim).none;
    assert!(
        view.none
            .contains("6 to 18 hours after you reach Fighting 10"),
        "{}",
        view.none
    );
    sim.world.hunt.uniques.shown = 1;
    assert!(none(&sim).contains("1 to 2.5 days after"), "{}", none(&sim));
    sim.world.hunt.uniques.shown = 0;
    // The rules of the fight are told where there is one.
    assert_eq!(view.about, "");
    let boar = content.creatures.names.get("old_boar").expect("a boar");
    let come = Command::Cheat(CheatCmd::Beast(boar));
    sim.apply_to(&come, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("refused: {e:?}"));
    let view = build(&sim);
    assert!(view.beasts.is_empty() && view.none.is_empty());
    assert!(view.about.contains("heals fully if you lose"));
    let here = view.here.as_ref().expect("it is here");
    let facts: Vec<_> = here.facts.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(
        facts,
        [
            "Chance to win",
            "Rounds left",
            "Time to beat",
            "Stays",
            "Skill / hr",
            "Its Damage Type",
            "First win (permanent)"
        ]
    );
    assert_eq!(here.facts[1].value, "10 of 10");
    assert_eq!(here.facts[3].value, "about 3 days");
    assert_eq!(here.facts[6].value, "2.0% more damage");
    assert_eq!(here.health, "Health left: 650 of 650");
    let [Intent::Run(command)] = &click(&view)[..] else {
        panic!("no command");
    };
    sim.apply_to(command, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("refused: {e:?}"));
    let view = build(&sim);
    let here = view.here.as_ref().expect("it is here");
    assert!(!here.fight.enabled, "it is fought already");
    assert_eq!(here.facts[3].value, "while you fight it");
    assert_eq!(click(&view), []);
    // The other content has none.
    let bare = fresh();
    let view = hunt::build(&bare, &on_tab("combat", 1), &text, &fmt);
    assert!(view.beasts.is_empty() && view.here.is_none() && !view.none.is_empty());
}

#[test]
fn the_combat_page_follows_the_fight() {
    let ctx = ctx();
    let fmt = Fmt::of(&ctx);
    let sim = fresh();
    let text = Text::over(&ctx, &sim.content.text);
    let view = combat::build(&sim, &on_tab("combat", 0), &text, &fmt);
    assert_eq!(view.path.len(), 1);
    assert_eq!(view.place.id, "edge");
    assert_eq!(view.place.foes[0].id, "large_rat");
    assert_eq!(view.place.locked, None);
    assert_eq!(view.fight, None);
    assert!(!view.flee.enabled);
    assert_eq!(view.you.wounds, 0);
    let weapon = view.you.weapon.as_ref().expect("a weapon");
    assert_eq!(
        (weapon.name.as_str(), weapon.ql.as_str()),
        ("Hatchet", "20.00")
    );
    assert!(view.place.foes[0].threat.is_some());
    golden("combat_fresh", &view);

    let sim = fighting();
    let text = Text::over(&ctx, &sim.content.text);
    let view = combat::build(&sim, &on_tab("combat", 0), &text, &fmt);
    assert!(view.flee.enabled);
    assert!(view.place.active && view.place.foes[0].active);
    let fight = view.fight.clone().expect("a fight");
    let Activity::Fighting(rules_fight) = &sim.world.activity else {
        panic!("not fighting");
    };
    match (&fight.foe, &rules_fight.foe) {
        (Some(shown), Some(foe)) => {
            assert_eq!(shown.wounds, foe.wounds.0);
            let swing = shown.swing.as_ref().map(|s| s.done);
            assert_eq!(swing, Some(foe.swing.elapsed()));
            assert_eq!(shown.name, "Large rat");
            assert_eq!(shown.prefix.is_some(), shown.prefix_word.is_some());
            // How often, with what and how hard, then what it takes less of.
            assert_eq!(shown.facts.len(), 5, "{:?}", shown.facts);
            assert_eq!(shown.facts[1].label, "Its Damage");
            let takes = shown.facts[3..].iter();
            let takes: Vec<_> = takes
                .map(|f| (f.label.as_str(), f.value.as_str()))
                .collect();
            assert_eq!(takes, [("Resistance", ""), ("Blunt hits", "-5%")]);
            assert_eq!(
                view.you.swing.as_ref().map(|s| s.done),
                Some(rules_fight.swing.elapsed())
            );
        }
        (None, None) => assert!(fight.next.is_some()),
        other => panic!("the view and the world disagree: {other:?}"),
    }
    golden("combat_fighting", &view);

    let sim = dead();
    let text = Text::over(&ctx, &sim.content.text);
    let view = combat::build(&sim, &on_tab("combat", 0), &text, &fmt);
    assert_eq!(view.fight, None);
    let left = view.dead.clone().expect("dead");
    assert_eq!((left.done, left.total), (0, 3_600));
    golden("combat_dead", &view);
}

#[test]
fn a_rest_says_how_long_it_takes() {
    let ctx = ctx();
    let fmt = Fmt::of(&ctx);
    let mut sim = fresh();
    sim.world.body.wounds = Ql(700_000);
    sim.world.body.heal = Countdown::new(sim.content.tuning.body.heal_every);
    let text = Text::over(&ctx, &ctx.game.own.text);
    let mut discard = rules::event::Discard;
    let area = sim.content.areas.names.get("edge").expect("the edge");
    let engage = Command::Fight(FightCmd::Engage {
        area,
        creature: None,
    });
    sim.apply_to(&engage, &mut discard).expect("engages");
    let build = |sim: &Sim| combat::build(sim, &on_tab("combat", 0), &text, &fmt);
    let fight = build(&sim).fight.expect("a fight");
    let rest = fight.rest.expect("a rest");
    assert_eq!((rest.bar.done, rest.bar.total), (0, 500_000));
    // Fifty wounds, one each seven and a half seconds.
    assert_eq!(rest.bar.left, fmt.duration_steps(50 * 450));
    let mut pass = |steps| {
        let command = Command::Advance { steps };
        sim.apply_to(&command, &mut discard).expect("time passes");
        build(&sim).fight.expect("a fight")
    };
    assert!(pass(50 * 450 - 1).rest.is_some());
    let fight = pass(1);
    assert!(fight.rest.is_none() && fight.foe.is_some());
}

#[test]
fn the_loot_line_is_the_last_kills_drops() {
    let sim = fresh();
    let c = &sim.content;
    let rat = c.creatures.names.get("large_rat").expect("the rat");
    let hardy = c.prefixes.names.get("hardy").expect("hardy");
    let log = c.items.names.get("log_birch").expect("a log");
    let key = StackKey {
        item: log,
        rarity: Rarity::Common,
        tier: 0,
    };
    let mut line = LootLine::default();
    let got = |count| Event::Got {
        key,
        count,
        ql: Ql(200_000),
    };
    let killed = Event::Combat(CombatEvent::Killed {
        creature: rat,
        prefix: Some(hardy),
    });
    let struck = Event::Combat(CombatEvent::Spawned {
        creature: rat,
        prefix: None,
    });
    combat::note(
        &mut line,
        &sim,
        &[got(9), killed.clone(), got(2), struck, got(5)],
    );
    assert_eq!(line.creature, Some(rat));
    assert_eq!(line.items, [(log, 2, Ql(200_000))]);
    // Something bought or gathered later is no loot of the last kill.
    combat::note(&mut line, &sim, &[killed.clone(), got(2)]);
    combat::note(&mut line, &sim, &[got(7)]);
    assert_eq!(line.items, [(log, 2, Ql(200_000))]);
}

#[test]
fn the_spoils_add_up_over_a_fight_and_the_next_one_starts_afresh() {
    let ctx = ctx();
    let sim = fighting();
    let c = &sim.content;
    let rat = c.creatures.names.get("large_rat").expect("the rat");
    let log = c.items.names.get("log_birch").expect("a log");
    let key = StackKey {
        item: log,
        rarity: Rarity::Common,
        tier: 0,
    };
    let killed = Event::Combat(CombatEvent::Killed {
        creature: rat,
        prefix: None,
    });
    let spawned = Event::Combat(CombatEvent::Spawned {
        creature: rat,
        prefix: None,
    });
    let got = |count| Event::Got {
        key,
        count,
        ql: Ql(200_000),
    };
    let swung = |damage| {
        Event::Combat(CombatEvent::Swung {
            hit: damage > 0,
            crit: false,
            blocked: false,
            damage: Ql(damage),
        })
    };
    let mut line = LootLine::default();
    combat::note(
        &mut line,
        &sim,
        &[swung(0), swung(30_000), killed.clone(), got(2), got(1)],
    );
    combat::note(&mut line, &sim, &[spawned.clone(), killed, got(4)]);
    let text = Text::over(&ctx, &sim.content.text);
    let view = combat::build(&sim, &after(&line), &text, &Fmt::of(&ctx));
    let spoils = &view.spoils.items;
    assert_eq!(spoils.len(), 1, "one tray to an item: {spoils:?}");
    assert_eq!(spoils[0].count, "7");
    assert_eq!(spoils[0].gained.as_deref(), Some("+4"), "the last kill's");
    let marks: Vec<(&str, bool)> = view
        .blows
        .iter()
        .map(|b| (b.mark.as_str(), b.mine))
        .collect();
    assert_eq!(marks, [("3.00", true), ("miss", true)], "newest first");
    for _ in 0..20 {
        combat::note(&mut line, &sim, &[swung(10_000)]);
    }
    assert_eq!(line.blows.len(), combat::BLOWS);

    // The fight over, they stay to be read until the next one's first foe.
    combat::note(&mut line, &fresh(), &[]);
    assert_eq!(line.spoils.len(), 1);
    combat::note(&mut line, &sim, &[spawned]);
    assert_eq!(line, LootLine::default());
}

#[test]
fn a_block_is_told_as_one() {
    let ctx = ctx();
    let sim = fighting();
    let struck = |blocked| {
        Event::Combat(CombatEvent::Struck {
            hit: false,
            crit: false,
            blocked,
            damage: Ql(0),
        })
    };
    let mut line = LootLine::default();
    combat::note(&mut line, &sim, &[struck(false), struck(true)]);
    let text = Text::over(&ctx, &sim.content.text);
    let view = combat::build(&sim, &after(&line), &text, &Fmt::of(&ctx));
    let blows: Vec<(&str, &str)> = view
        .blows
        .iter()
        .map(|b| (b.mark.as_str(), b.words.as_str()))
        .collect();
    let want = [("block", "You block its hit"), ("miss", "It misses you")];
    assert_eq!(blows, want, "newest first");
}

#[test]
fn stronger_creatures_are_the_greater_threat() {
    let ctx = ctx();
    let content = ctx.game.own.clone();
    let threats = |sim: &Sim| -> Vec<Threat> {
        let text = Text::over(&ctx, &sim.content.text);
        let ui = UiState {
            place: Some(0),
            ..on_tab("combat", 0)
        };
        let view = combat::build(sim, &ui, &text, &Fmt::of(&ctx));
        assert_eq!(view.place.id, "woodland_edge");
        let foes = &view.place.foes;
        ["large_rat", "wild_boar", "black_wolf", "brown_bear"]
            .map(|id| {
                let foe = foes.iter().find(|f| f.id == id).expect("the creature");
                foe.threat.as_ref().expect("a weapon to measure by").level
            })
            .into()
    };
    let mut sim = Sim::new(content, 7);
    let new = threats(&sim);
    assert!(new.is_sorted(), "{new:?}");
    assert!(new[0] < new[3], "{new:?}");
    // Skill makes every one of them less of a threat.
    sim.world.skills.fill(rules::units::Pts::points(60));
    let skilled = threats(&sim);
    assert!(skilled.iter().zip(&new).all(|(a, b)| a <= b), "{skilled:?}");
    assert!(skilled[1] < new[1], "{skilled:?} {new:?}");
}

#[test]
fn a_sheet_shows_every_hosted_skill_by_tab() {
    let ctx = ctx();
    let mut sim = fresh();
    let hatchet = sim.content.skills.names.get("hatchet").expect("hatchet");
    sim.world.skills[usize::from(hatchet.0)] = rules::units::Pts(23_456_789);
    let text = Text::over(&ctx, &sim.content.text);
    let (arms, _) = sim.content.pages.find("arms").expect("arms");
    let view = sheet::build(&sim, arms, &on_tab("arms", 0), &text, &Fmt::of(&ctx));
    assert_eq!(view.groups.len(), 2, "the axes, then the untabbed host");
    assert_eq!(view.groups[0].name, "Axes");
    assert_eq!(view.groups[1].id, "");
    let ids: Vec<&str> = view.skill_ids().collect();
    assert_eq!(ids, ["hatchet", "fighting"]);
    let row = &view.groups[0].skills[0];
    assert_eq!(
        (row.whole.as_str(), row.decimals.as_str()),
        ("23", ".456789")
    );
    golden("sheet_arms", &view);
}

/// The skill list is the game's own (ticket 0222): each skill trains one
/// characteristic most and another half as much, and a skill with no work
/// yet has a name, a sentence and a page that waits for it.
#[test]
fn every_skill_trains_two_characteristics_and_those_to_come_wait() {
    let mut h = shell();
    let content = h.ctx().game.own.clone();
    assert_eq!(content.skills.len(), 48);
    for (_, skill) in content.skills.iter() {
        let [(main, most), (second, least)] = skill.chars[..] else {
            panic!("{}: {:?}", skill.id, skill.chars);
        };
        assert_ne!(main, second, "{}", skill.id);
        assert_eq!(most.0, 2 * least.0, "{}", skill.id);
        // Its id is the name it shows, so the files hold our names alone.
        let name = content.text.get(&format!("skill.{}", skill.id));
        // But for the spelling: an id keeps its own.
        let name = name.map(|name| name.to_lowercase().replace(' ', "_"));
        let name = name.map(|name| name.replace("armor", "armour"));
        assert_eq!(name.as_ref(), Some(&skill.id));
    }
    h.steps(1);
    let rows = the_shell(&h).view().sidebar.rows.clone();
    for id in ["roadbuilding", "ghost_hunting", "storytelling"] {
        assert!(content.skills.find(id).is_some(), "{id}");
        let about = content.text.get(&format!("skill.{id}.about"));
        assert!(about.is_some_and(|text| text.ends_with('.')), "{id}");
        assert!(content.pages.find(id).is_some(), "{id}");
        // Roads have work, and a padlock at first; the others have none yet.
        let row = rows.iter().find(|row| row.id == id);
        let locked = row.map(|row| row.locked.is_some());
        let roads = (id == "roadbuilding").then_some(true);
        assert_eq!(locked, roads, "{id}");
    }
}

/// The Arms page tells of the sword in hand and of the shield, and puts
/// another weapon in hand at a click.
#[test]
fn the_arms_page_shows_what_is_in_hand_and_changes_it() {
    let mut h = shell();
    open(&mut h, "arms");
    let arms = |h: &H| match the_shell(h).view().page.clone() {
        PageView::Sheet(view) => view,
        other => panic!("{other:?}"),
    };
    let held = |h: &H| {
        let detail = arms(h).detail.expect("a skill told of");
        let held = detail.held.expect("something held for it");
        (detail.skill.id, held.name, held.in_hand)
    };
    let of = |skill: &str, name: &str, on| (skill.to_owned(), name.to_owned(), Some(on));
    assert_eq!(held(&h), of("swords", "Iron shortsword", true));
    let pick = |h: &mut H, skill: &str| {
        let at = arms(h).skill_ids().position(|s| s == skill);
        let at = u32::try_from(at.expect(skill)).expect("a few skills");
        click(h, widget::RECIPE, at);
    };
    pick(&mut h, "shields");
    assert_eq!(held(&h), of("shields", "Wooden buckler", true));
    pick(&mut h, "axes");
    assert_eq!(held(&h), of("axes", "Iron hatchet", false));
    click(&mut h, widget::BUTTON, sheet::WEAR);
    assert_eq!(
        the_shell(&h).view().hint,
        "Click to use this item in fights"
    );
    assert_eq!(held(&h), of("axes", "Iron hatchet", true));
    open(&mut h, "combat");
    let PageView::Combat(view) = the_shell(&h).view().page.clone() else {
        panic!("not the combat page");
    };
    assert_eq!(view.you.weapon.expect("a weapon").name, "Iron hatchet");
    assert_eq!(view.you.figure, "you.axes.shield");
}

#[test]
fn the_character_page_shows_the_sets_and_the_tree() {
    let ctx = ctx();
    let fmt = Fmt::of(&ctx);
    let sim = fresh();
    let text = Text::over(&ctx, &sim.content.text);
    let view = character::build(&sim, "character", &on_tab("character", 0), &text, &fmt);
    assert_eq!(view.tabs.len(), 3);
    assert!(view.tabs[0].current);
    let CharacterBody::Characteristics(sets) = &view.body else {
        panic!("{:?}", view.body);
    };
    let names: Vec<&str> = sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Brawn", "Craft"]);
    assert_eq!(sets[0].chars[0].text, "10.000");
    let profile = view.profile.as_ref().expect("the character so far");
    assert_eq!(profile.hands.len(), 1, "a weapon and no shield");
    // Its best skills: highest first, and none it never used.
    let best = &profile.best;
    assert!(best.len() <= character::BEST);
    assert!(best.windows(2).all(|w| w[0].level >= w[1].level));
    assert!(best.iter().all(|s| (s.level.whole, s.level.micro) > (1, 0)));
    golden("character_sets", &view);

    let view = character::build(&sim, "character", &on_tab("character", 1), &text, &fmt);
    let CharacterBody::Tree(rows) = &view.body else {
        panic!("{:?}", view.body);
    };
    let tree: Vec<(&str, u8)> = rows.iter().map(|r| (r.id.as_str(), r.depth)).collect();
    assert_eq!(
        tree,
        [
            ("fighting", 0),
            ("hatchet", 0),
            ("woodcutting", 0),
            ("carpentry", 1),
        ]
    );
    golden("character_tree", &view);

    let view = character::build(&sim, "character", &on_tab("character", 2), &text, &fmt);
    assert!(
        matches!(view.body, CharacterBody::Empty(_)),
        "{:?}",
        view.body
    );
}

#[test]
fn settings_offers_what_the_platform_can_do() {
    let ctx = ctx();
    let text = Text::over(&ctx, &ctx.game.own.text);
    let mut ui = UiState::on(PageRef::Settings);
    let desktop = PlatformFacts::default();
    let view = settings::build(&ui, &text, &desktop);
    assert_eq!(view.import, None, "no picker on a desktop");
    assert_eq!(view.web_note, None);
    assert!(view.toasts.iter().all(|t| t.on));
    assert_eq!(view.toasts.len(), ToastKind::ALL.len());
    // The version grows with every build handed out.
    let mut named = view.clone();
    assert!(named.version.contains(game::app_info::APP.version));
    named.version = "Version 1.2.3".to_owned();
    golden("settings_desktop", &named);

    ui.toasts.set_on(ToastKind::Rare, false);
    let web = PlatformFacts::default()
        .with_file_picker(FilePicker::Opens)
        .with_storage_place(StoragePlace::Browser {
            prefix: "tarrowby/".to_owned(),
        });
    let view = settings::build(&ui, &text, &web);
    assert!(view.import.is_some());
    assert!(view.web_note.is_some());
    let off: Vec<ToastKind> = view
        .toasts
        .iter()
        .filter(|t| !t.on)
        .map(|t| t.kind)
        .collect();
    assert_eq!(off, [ToastKind::Rare]);
}

/// The game in the Harness.
type H = Harness<game::Data>;

/// The shell in `h`.
fn the_shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

/// The middle of the hit of `widget`'s `item` in the frame shown.
fn hit_px(h: &H, widget: shuyi::ui::frame::WidgetKey, item: u32) -> (i32, i32) {
    let hit = h
        .game()
        .buffer()
        .hits()
        .iter()
        .find(|hit| hit.widget == widget && hit.item == item)
        .copied()
        .unwrap_or_else(|| panic!("no hit {widget:?} {item} in the frame"));
    (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2)
}

/// Clicks the hit of `widget`'s `item`.
fn click(h: &mut H, widget: shuyi::ui::frame::WidgetKey, item: u32) {
    let (x, y) = hit_px(h, widget, item);
    h.click(x, y);
}

/// Opens the content page of layout `layout` (its first) by clicking its
/// sidebar row; says its id.
fn open_layout(h: &mut H, layout: PageLayout) -> String {
    let id = h
        .ctx()
        .game
        .own
        .pages
        .iter()
        .find(|(_, p)| p.layout == layout)
        .map_or_else(|| panic!("no {layout:?} page"), |(_, p)| p.id.clone());
    open(h, &id);
    id
}

/// Opens page `id` by clicking its sidebar row (not its group's, which
/// may share its id).
fn open(h: &mut H, id: &str) {
    let row = the_shell(h)
        .view()
        .sidebar
        .rows
        .iter()
        .position(|r| r.kind != RowKind::Group && r.id == id)
        .unwrap_or_else(|| panic!("{id} isn't in the sidebar"));
    crate::click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
    assert_eq!(the_shell(h).view().header.page, id);
}

#[test]
fn clicking_an_area_engages_and_flee_stops() {
    let mut h = shell();
    open_layout(&mut h, PageLayout::Combat);
    let PageView::Combat(view) = the_shell(&h).view().page.clone() else {
        panic!("not the combat page");
    };
    let first = &view.place;
    assert_eq!(first.locked, None, "the woodland is open from the start");
    // A click on the area's first creature fights it alone.
    click(&mut h, widget::CREATURE, combat::target(0, 1));
    let sim = &the_shell(&h).session().sim;
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("not fighting: {:?}", sim.world.activity);
    };
    assert_eq!(fight.pick.map(|c| c.0), Some(first.foes[0].creature));
    h.steps(90);
    let PageView::Combat(view) = the_shell(&h).view().page.clone() else {
        panic!("not the combat page");
    };
    let shown = view.fight.expect("the panel shows the fight");
    let Activity::Fighting(fight) = &the_shell(&h).session().sim.world.activity else {
        panic!("the fight stopped");
    };
    assert_eq!(
        shown.foe.as_ref().map(|f| f.wounds),
        fight.foe.as_ref().map(|f| f.wounds.0)
    );
    assert!(view.flee.enabled);
    click(&mut h, widget::BUTTON, combat::FLEE);
    let sim = &the_shell(&h).session().sim;
    assert_eq!(sim.world.activity, Activity::Idle);
    // A click on the area itself fights any of its creatures.
    click(&mut h, widget::CREATURE, combat::target(0, 0));
    assert_eq!(
        the_shell(&h).view().hint,
        "Click to fight any creature here"
    );
    let Activity::Fighting(fight) = &the_shell(&h).session().sim.world.activity else {
        panic!("not fighting");
    };
    assert_eq!(fight.pick, None);
}

#[test]
fn arms_and_tools_show_every_hosted_skill_and_character_its_tree() {
    let mut h = shell();
    let sheets: Vec<String> = h
        .ctx()
        .game
        .own
        .pages
        .iter()
        .filter(|(_, p)| p.layout == PageLayout::Sheet)
        .map(|(_, p)| p.id.clone())
        .collect();
    // The Tools page is of tools, not of skills (ticket 0715).
    assert_eq!(sheets, ["arms"]);
    for id in &sheets {
        open(&mut h, id);
        let PageView::Sheet(view) = the_shell(&h).view().page.clone() else {
            panic!("{id} isn't a sheet");
        };
        let content = &h.ctx().game.own;
        let (_, def) = content.pages.find(id).expect("the page");
        let shown: Vec<&str> = view.skill_ids().collect();
        // Those something raises, a count of the rest and the first of them.
        let begun = game::pages::begun(&the_shell(&h).session().sim);
        for &host in &def.hosts {
            let name = content.skills.get(host).id.as_str();
            assert_eq!(shown.contains(&name), begun.contains(&host), "{id}: {name}");
        }
        let left = def.hosts.iter().filter(|s| !begun.contains(s)).count();
        assert!(!shown.is_empty(), "{id}");
        let title = &view.next_title;
        assert!(
            left == 0 || title.contains(&left.to_string()),
            "{id}: {title}"
        );
        assert_eq!(view.next.len(), left.min(game::pages::NEXT), "{id}");
        assert!(view.next.iter().all(|s| !shown.contains(&s.id.as_str())));
        // The page names as many as it counts.
        let words = h.game().buffer().texts();
        for skill in &view.next {
            let there = words.iter().any(|run| run.text == skill.name && !run.cut);
            assert!(there, "{id}: {}", skill.name);
        }
        // Each says where it rises, and the sheet tells of one of them.
        assert!(view.rises.values().all(|pages| !pages.is_empty()), "{id}");
        assert!(view.detail.is_some(), "{id}");
        assert!(!view.held.is_empty(), "{id}: what is held for them");
    }
    let id = open_layout(&mut h, PageLayout::Character);
    let PageView::Character(view) = the_shell(&h).view().page.clone() else {
        panic!("not the character page");
    };
    let CharacterBody::Characteristics(sets) = &view.body else {
        panic!("{id} opens on {:?}", view.body);
    };
    let chars: usize = sets.iter().map(|s| s.chars.len()).sum();
    assert_eq!(chars, usize::from(h.ctx().game.own.chars.len()));
    let tree = view
        .tabs
        .iter()
        .position(|t| t.id == character::SKILL_TREE)
        .expect("a skill tree tab");
    click(&mut h, widget::TAB, u32::try_from(tree).unwrap_or(0));
    let PageView::Character(view) = the_shell(&h).view().page.clone() else {
        panic!("not the character page");
    };
    let CharacterBody::Tree(rows) = &view.body else {
        panic!("{:?}", view.body);
    };
    let all = usize::from(h.ctx().game.own.skills.len());
    let begun = game::pages::begun(&the_shell(&h).session().sim);
    assert_eq!(rows.len(), begun.len());
    assert!(rows.len() < all && !view.next.is_empty());
    // The skills of our own still to come first, in the order they are built,
    // each with its sentence; the list scrolls on into them.
    let told: Vec<&str> = view.next.iter().take(2).map(|s| s.id.as_str()).collect();
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(told, ["ghost_hunting", "storytelling"]);
    let (told, rest) = view.next.split_at(2);
    assert!(told.iter().all(|s| s.about.is_some()), "{told:?}");
    assert!(rest.iter().all(|s| s.about.is_none()), "{rest:?}");
    let lines = rows.len().div_ceil(2) + 1 + told.len() + rest.len().div_ceil(2);
    let scroll = the_shell(&h).view().scroll;
    assert_eq!(usize::from(scroll.of), lines);
    // A skill that has risen is always one of them.
    h.show_debug("cheat_skill_50");
    h.steps(1);
    let PageView::Character(view) = the_shell(&h).view().page.clone() else {
        panic!("not the character page");
    };
    let CharacterBody::Tree(rows) = &view.body else {
        panic!("{:?}", view.body);
    };
    assert_eq!((rows.len(), view.next.len()), (all, 0));
}

/// "Go to Tools" in the window that picks a tool goes to its row there, also for a
/// hatchet in hand, which is told of on Arms.
#[test]
fn go_to_tools_goes_to_the_tools_page_with_the_hatchet_in_hand() {
    use game::pages::need::Want;
    use rules::gear::GearCmd;
    use shuyi::core::TurnRules;
    let mut h = shell();
    open(&mut h, "tools");
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    let content = sim.content.clone();
    for (id, ql) in [("crude_hatchet", 20), ("hatchet", 40)] {
        let (item, _) = content.items.find(id).unwrap();
        sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
    }
    let held = *sim.world.bank.instances.own().keys().next_back().unwrap();
    sim.apply(&Command::Gear(GearCmd::Wear(held))).unwrap();
    open(&mut h, "woodcutting");
    let need = the_shell(&h).view().header.tool.clone().unwrap().need;
    assert!(matches!(Want::from_hit(need.hit), Some(Want::Pick(..))));
    click(&mut h, widget::NEED, need.hit);
    let buttons = the_shell(&h).view().modal.clone().unwrap().buttons;
    let tools = Text::of(h.ctx()).get("tools.page");
    let at = (0..).zip(&buttons).find(|(_, b)| b.label == tools);
    click(&mut h, widget::MODAL, at.unwrap().0);
    assert!(the_shell(&h).view().modal.is_none());
    let PageView::Kit(view) = the_shell(&h).view().page.clone() else {
        panic!("not the list of tools: {:?}", the_shell(&h).ui().page);
    };
    assert_eq!(view.rows[view.selected].id, "felling");
}

/// The only hatchet, in hand too, is told of on Arms; the head of Woodcutting,
/// where it is the tool, leads to its row on Tools, and its hint says so.
#[test]
fn the_tool_at_the_head_goes_to_the_tools_page_with_the_hatchet_in_hand() {
    use rules::gear::GearCmd;
    use shuyi::core::TurnRules;
    let mut h = shell();
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    let content = sim.content.clone();
    let hatchet = |sim: &rules::Sim| {
        let mut all = sim.world.bank.instances.iter();
        let kind = |item| content.items.get(item).tool.as_ref().map(|t| t.kind);
        let felling = content.tool_kinds.get("felling");
        all.find(|(_, held)| kind(held.item) == felling)
            .map(|(&id, _)| id)
    };
    let held = hatchet(sim).unwrap();
    sim.apply(&Command::Gear(GearCmd::Wear(held))).unwrap();
    open(&mut h, "woodcutting");
    let need = the_shell(&h).view().header.tool.clone().unwrap().need;
    assert!(!need.choice);
    assert_eq!(need.source.map(|to| to.page).as_deref(), Some("tools"));
    let sim = &the_shell(&h).session().sim;
    let text = Text::of(h.ctx());
    let hint = game::pages::need::hint(sim, need.hit, &text).unwrap();
    assert!(hint.contains(&text.get("page.tools")), "{hint}");
    click(&mut h, widget::NEED, need.hit);
    let PageView::Kit(view) = the_shell(&h).view().page.clone() else {
        panic!("not the list of tools: {:?}", the_shell(&h).ui().page);
    };
    assert_eq!(view.rows[view.selected].id, "felling");
}

#[test]
fn a_skill_picked_on_a_sheet_says_where_it_rises_and_goes_there() {
    let mut h = shell();
    open(&mut h, "arms");
    let sheet = |h: &H| match the_shell(h).view().page.clone() {
        PageView::Sheet(view) => view,
        other => panic!("not a sheet: {other:?}"),
    };
    let view = sheet(&h);
    let axes = view.skill_ids().position(|id| id == "axes").expect("axes");
    click(&mut h, widget::RECIPE, u32::try_from(axes).unwrap_or(0));
    let detail = sheet(&h).detail.expect("a skill told of");
    assert_eq!(detail.skill.id, "axes");
    assert_eq!(detail.held.expect("one is held").name, "Iron hatchet");
    let to: Vec<&str> = detail
        .rises
        .iter()
        .map(|(_, _, place)| place.page.as_str())
        .collect();
    assert_eq!(to, ["woodcutting", "combat"]);
    click(&mut h, widget::BUTTON, 0);
    assert_eq!(the_shell(&h).view().header.page, "woodcutting");
}

#[test]
fn export_then_import_restores_the_same_world() {
    let mut h = shell();
    h.steps(30);
    open(&mut h, PageRef::Settings.id());
    let PageView::Settings(view) = the_shell(&h).view().page.clone() else {
        panic!("not the settings page");
    };
    assert_eq!(view.notice, None);
    // The page says so once the file is there.
    click(&mut h, widget::BUTTON, settings::EXPORT);
    let exported = the_shell(&h).session().sim.hash();
    let (_, text) = h
        .offered()
        .iter()
        .find(|(name, _)| name == game::session::saves::EXPORT_NAME)
        .cloned()
        .expect("the save was offered");
    let PageView::Settings(view) = the_shell(&h).view().page.clone() else {
        panic!("not the settings page");
    };
    assert_eq!(view.notice, None);
    h.steps(2);
    let PageView::Settings(view) = the_shell(&h).view().page.clone() else {
        panic!("not the settings page");
    };
    assert!(view.notice.is_some_and(|said| said.contains("save.ron")));
    assert!(view.folder.is_some(), "a way to it");
    // Played for a while since: a game only just begun has nothing to lose.
    crate::played(&mut h);
    h.steps(240);
    assert_ne!(the_shell(&h).session().sim.hash(), exported);
    h.system(SystemEvent::FileChosen(ChosenFile::picked(
        game::session::saves::EXPORT_NAME,
        text,
    )));
    // It asks first. The frame of the answer plays none of the file's world.
    h.steps(1);
    click(&mut h, widget::MODAL, 0);
    assert_eq!(the_shell(&h).session().sim.hash(), exported);
}

#[test]
fn every_settings_control_is_a_hit_that_stays_in_the_shell() {
    let mut h = shell();
    open(&mut h, PageRef::Settings.id());
    let kinds = ToastKind::ALL.len();
    for i in 0..kinds {
        let item = settings::FIRST_TOAST + u32::try_from(i).unwrap_or(0);
        click(&mut h, widget::BUTTON, item);
        assert_eq!(h.screens(), ["title", "shell"]);
    }
    let PageView::Settings(view) = the_shell(&h).view().page.clone() else {
        panic!("not the settings page");
    };
    assert!(view.toasts.iter().all(|t| !t.on), "{:?}", view.toasts);
    // The switches are the shell's own toasts: each kind is off there, and
    // a second click turns it on again.
    let off = &the_shell(&h).ui().toasts.off;
    assert!(ToastKind::ALL.iter().all(|k| off.contains(k)), "{off:?}");
    click(&mut h, widget::BUTTON, settings::FIRST_TOAST);
    let off = &the_shell(&h).ui().toasts.off;
    assert!(!off.contains(&ToastKind::ALL[0]), "{off:?}");
    click(&mut h, widget::BUTTON, settings::EXPORT);
    assert_eq!(h.screens(), ["title", "shell"]);
    // No keys row, no way into the engine's Options or Key bindings.
    let buttons = h
        .game()
        .buffer()
        .hits()
        .iter()
        .filter(|hit| hit.widget == widget::BUTTON)
        .count();
    // A volume's switch, its two buttons and its bar's notches.
    let sound = (3 + usize::from(settings::NOTCHES)) * settings::VOLUMES.len();
    assert_eq!(
        buttons,
        6 + sound + kinds,
        "Export, fullscreen, fill the window, less movement, the guide, the credits, the volumes and the switches, nothing else"
    );
    // Fullscreen and the volumes are the engine's own settings, saved.
    assert!(!h.ctx().settings().fullscreen);
    click(&mut h, widget::BUTTON, settings::FULLSCREEN);
    assert!(h.ctx().settings().fullscreen);
    click(&mut h, widget::BUTTON, settings::FULLSCREEN);
    assert!(!h.ctx().settings().fullscreen);
    let (master, _) = settings::VOLUMES[0];
    let loud = h.ctx().volume(master);
    let less = settings::part_item(0, VolumePart::Less);
    let more = settings::part_item(0, VolumePart::More);
    click(&mut h, widget::BUTTON, less);
    let quieter = h.ctx().volume(master);
    assert!(quieter < loud && quieter.is_multiple_of(10), "{quieter}");
    click(&mut h, widget::BUTTON, more);
    assert_eq!(h.ctx().volume(master), quieter + 10);
}

/// The sheet names the weapon in hand, and offers the better one there is.
#[test]
fn a_weapon_in_hand_is_the_one_used_and_a_better_one_is_offered() {
    let mut h = shell();
    let content = h.ctx().game.own.clone();
    let sim = &mut h.screen_mut::<Shell>().expect("shell").session_mut().sim;
    let (hand, _) = rules::combat::weapon(&content, &sim.world).expect("a sword");
    let sword = sim.world.bank.instances[&hand].item;
    let skill = content.items.get(sword).fights_with().expect("its skill");
    let sheet = |sim: &Sim| {
        let ctx = ctx();
        let text = Text::over(&ctx, &sim.content.text);
        let ui = UiState::on(PageRef::from_id("arms"));
        sheet::picked(sim, &[skill], 0, &ui, &text, &Fmt::of(&ctx)).expect("a sheet")
    };
    assert!(sheet(sim).better.is_none());
    sim.world.equipped.clear();
    sim.apply_to(
        &Command::Gear(rules::gear::GearCmd::Wear(hand)),
        &mut rules::event::VecSink::default(),
    )
    .expect("in hand");
    sim.world.grant(&content, sword, 1, Ql(900_000));
    let detail = sheet(sim);
    let held = detail.held.expect("in hand");
    assert_eq!((held.instance, held.in_hand), (Some(hand), Some(true)));
    let (_, better) = detail.better.expect("the better one");
    assert_eq!(better.in_hand, Some(false));
    // A skill no thing is of says nothing of one.
    let cooking = content.skills.names.get("cooking").expect("cooking");
    let text = ctx();
    let words = Text::over(&text, &sim.content.text);
    let ui = UiState::on(PageRef::from_id("character"));
    let fmt = Fmt::of(&text);
    let detail = sheet::picked(sim, &[cooking], 0, &ui, &words, &fmt).expect("a sheet");
    assert_eq!((detail.held, detail.held_title), (None, None));
}

#[test]
fn less_movement_holds_the_picture_still_and_is_kept() {
    let mut h = shell();
    crate::click_hit(&mut h, widget::CARD, 0);
    let ui = |h: &mut H| h.screen_mut::<Shell>().expect("shell").ui_mut().still;
    assert!(!ui(&mut h));
    let look = |h: &H| game::skin::Look::of(h.ctx());
    assert_eq!(look(&h).at(5).now(), 5);
    assert_eq!(
        look(&h).at(5).still(true).now(),
        look(&h).at(900).still(true).now()
    );
    let rows = &h.screen::<Shell>().expect("shell").view().sidebar.rows;
    let at = (0u32..).zip(rows.iter()).find(|(_, r)| r.id == "settings");
    let at = at.map(|(n, _)| n).expect("a row");
    crate::click_hit(&mut h, widget::SIDEBAR, at);
    crate::click_hit(&mut h, widget::BUTTON, settings::STILL);
    assert!(ui(&mut h));
    let again = game::shell::prefs::Prefs::read(h.ctx());
    assert!(again.still);
}

/// A locked skill's row in the tree is its name and a padlock: the hint of the row says
/// what opens it.
#[test]
fn the_hint_row_says_what_opens_a_locked_skill() {
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_character__tab_1");
    h.steps(3);
    let shell = h.screen::<Shell>().expect("the shell");
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut view = shell.view().clone();
    let PageView::Character(page) = &view.page else {
        panic!("not the character");
    };
    let CharacterBody::Tree(rows) = page.body.clone() else {
        panic!("not the tree");
    };
    let mut locked = 0;
    for (n, row) in (0..).zip(&rows) {
        view.hover = Some(game::view::HoverRef {
            widget: widget::RECIPE.0,
            item: n,
        });
        let hint = game::shell::hint::of(&view, &Text::of(&ctx));
        match &row.opens {
            Some(opens) => {
                assert_eq!(&hint, opens, "{}", row.id);
                locked += 1;
            }
            None => assert!(!hint.is_empty() && !hint.contains("Opens at"), "{hint}"),
        }
    }
    assert!(locked > 5 || !game::has_private_files(), "{locked}");
}
