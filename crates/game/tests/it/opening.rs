//! The first ten minutes, played by the guide alone (ticket 0509): a
//! player who clicks the guide's note, then what lights up on the page it
//! opens, gets from a new world to the end of the guide, and something
//! new happens in every minute until it asks for a first upgrade. Every step
//! is a click. Other worlds have other luck with veins: none waits long for that
//! upgrade.

use game::shell::Shell;
use game::shell::guide::{self, item};
use game::shell::layout::Head;
use game::skin::widget;
use game::view::sidebar::RowKind;
use game::view::{PageView, ShellView};
use rules::Sim;
use shuyi::prelude::test::Harness;

use crate::{click_hit, hit_px, in_the_world};

/// The game in the Harness.
type H = Harness<game::Data>;

/// How long the guide's goals take a player who follows them, veins to find
/// among them.
const MINUTES: u32 = 11;
/// Ticks in a second.
const SECOND: u32 = 60;

/// The shell in `h`.
fn shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

/// The view shown in `h`.
fn view(h: &H) -> ShellView {
    shell(h).view().clone()
}

/// The world in `h`.
fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

/// The place of the first of `rows` that `is`, as a hit's item.
fn place<T>(rows: &[T], is: impl Fn(&T) -> bool) -> u32 {
    let at = rows.iter().position(is);
    let at = at.unwrap_or_else(|| panic!("no such row"));
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// Goes where the guide says, and does what lights up there.
fn follow(h: &mut H, goal: &str) {
    click_hit(h, widget::GUIDE, item::GO);
    match goal {
        "sell" => {
            let PageView::Bank(bank) = view(h).page else {
                panic!("not the bank")
            };
            let slot = place(&bank.slots, |s| s.icon.id == "item.small_crate");
            let (x, y) = hit_px(h, widget::SLOT, slot).unwrap_or_else(|| panic!("no slot"));
            h.right_click(x, y);
            // Its Sell all.
            click_hit(h, widget::MODAL, 1);
        }
        "slots" => {
            let PageView::Shop(shop) = view(h).page else {
                panic!("not the shop")
            };
            let offer = place(&shop.offers, |o| o.icon.id == "page.bank");
            click_hit(h, widget::OFFER, offer);
            // The picker's Buy.
            click_hit(h, widget::MODAL, 4);
        }
        "fight" => click_hit(h, widget::CREATURE, game::pages::combat::target(0, 1)),
        _ => match view(h).page {
            PageView::Cards(cards) => {
                let action = match goal {
                    // Ore is found at the rock; a vein is mined by itself.
                    "vein" | "ore" | "again" | "more" | "tin" => {
                        let ore = if goal == "tin" {
                            "mine_tin"
                        } else {
                            "mine_iron"
                        };
                        let mined = cards.cards.iter().any(|c| c.active && c.action == ore);
                        if mined { ore } else { "mine_rock" }
                    }
                    // The wood the first levels opened.
                    "pine" => "fell_pine",
                    _ => "fell_birch",
                };
                let card = place(&cards.cards, |c| c.action == action);
                if !cards.cards[card as usize].active {
                    click_hit(h, widget::CARD, card);
                }
            }
            PageView::Workbench(bench) => {
                let detail = bench.detail.unwrap_or_else(|| panic!("no recipe picked"));
                let wanted = guide::goals().find(|g| g.id == goal).and_then(|g| g.recipe);
                // The goal's own, or what raises its skill until it opens.
                let locked = bench
                    .recipes
                    .iter()
                    .any(|r| Some(r.action.as_str()) == wanted && r.toward.is_some());
                let own = Some(detail.action.as_str()) == wanted;
                assert_ne!(own, locked, "the recipe picked for {goal}");
                // Already at it: its button would stop it.
                if !detail.active {
                    click_hit(h, widget::BUTTON, 0);
                }
            }
            other => panic!("{goal}: {other:?}"),
        },
    }
}

/// A second goes by: all but its last frame played straight into the
/// world and the guide, which is all this test reads of them.
fn pass_a_second(h: &mut H) {
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    let ticks = SECOND - 1;
    shell.session_mut().frame(ticks, None);
    let sim = shell.session().sim.clone();
    shell.ui_mut().guide.tick(&sim, ticks);
    h.steps(1);
}

/// Whether the recipe goal `id` asks for, if any, can be started.
fn open(h: &H, id: &str) -> bool {
    let recipe = guide::goals().find(|g| g.id == id).and_then(|g| g.recipe);
    let sim = sim(h);
    recipe.is_none_or(|recipe| {
        let found = sim.content.actions.find(recipe);
        found.is_some_and(|(action, _)| sim.unlocked(action))
    })
}

/// The whole points of every skill, summed.
fn wholes(sim: &Sim) -> u32 {
    sim.world.skills.iter().map(|p| u32::from(p.whole())).sum()
}

/// What a world played by the guide brought.
struct Played {
    /// The goals said, in order, each once.
    said: Vec<String>,
    /// Everything new, with its second.
    diary: Vec<String>,
    /// How much new each minute brought.
    news: Vec<u32>,
    /// The second it asked for a first upgrade.
    upgrade: Option<u32>,
}

/// Follows the guide in the world of `seed` until it asks for a first upgrade,
/// `minutes` at most.
fn play(seed: u64, minutes: u32) -> Played {
    let mut h = in_the_world();
    if let Some(shell) = h.screen_mut::<Shell>() {
        let sim = &mut shell.session_mut().sim;
        *sim = Sim::new(sim.content.clone(), seed);
    }
    h.steps(1);
    let mut said: Vec<String> = Vec::new();
    let mut diary: Vec<String> = Vec::new();
    let mut news = vec![0_u32; minutes as usize];
    let mut before = (wholes(sim(&h)), sim(&h).world.stats.kills);
    let mut told: Option<(String, u32)> = None;
    let mut was_open = false;
    let mut veins = 0;
    let mut upgrade = None;
    for second in 0..minutes * 60 {
        let minute = second as usize / 60;
        let running = view(&h).header.active.is_some();
        let guide = view(&h).guide.filter(|g| !g.done);
        if guide.as_ref().is_some_and(|g| g.id == "upgrade") {
            upgrade = Some(second);
            break;
        }
        if let Some(goal) = guide {
            let new = told.as_ref().is_none_or(|(id, _)| *id != goal.id);
            if new {
                diary.push(format!("{second}s {}", goal.id));
                news[minute] += 1;
                if !said.contains(&goal.id) {
                    said.push(goal.id.clone());
                }
                told = Some((goal.id.clone(), second));
            }
            // A player reads it for three seconds; starts again what stopped
            // by itself; and does what was asked for once it opens.
            let since = told.as_ref().map_or(0, |(_, at)| second - at);
            let opened = open(&h, &goal.id) && !was_open;
            if since == 3 || (since > 3 && (!running || opened)) {
                follow(&mut h, &goal.id);
            }
            was_open = open(&h, &goal.id);
        }
        pass_a_second(&mut h);
        let found: u32 = sim(&h).world.veins.found.values().sum();
        if found > veins {
            diary.push(format!("{second}s a vein"));
            news[minute] += 1;
            veins = found;
        }
        let now = (wholes(sim(&h)), sim(&h).world.stats.kills);
        if now.0 > before.0 {
            diary.push(format!("{second}s +{} whole", now.0 - before.0));
            news[minute] += now.0 - before.0;
        }
        if now.1 > before.1 {
            diary.push(format!("{second}s a kill"));
            news[minute] += 1;
        }
        before = now;
    }
    Played {
        said,
        diary,
        news,
        upgrade,
    }
}

#[test]
fn the_guides_first_minutes_bring_something_every_minute() {
    let Played {
        said,
        diary,
        news,
        upgrade,
    } = play(1, MINUTES);
    let all: Vec<&str> = guide::goals().map(|g| g.id).collect();
    assert_eq!(all[all.len() - 2..], ["upgrade", "leave"]);
    let blade = all.iter().position(|&id| id == "blade");
    assert!(blade.is_some_and(|at| said.len() > at), "{said:?}");
    // Ore of a vein found by the way may be there before it is asked for.
    let asked = |g: &&str| !["tin", "again"].contains(g) || said.iter().any(|s| s == g);
    let all: Vec<&str> = all.iter().copied().filter(asked).collect();
    assert_eq!(said, all[..said.len()], "in order: {diary:#?}");
    let played = upgrade.map_or(news.len(), |at| at as usize / 60);
    assert!(
        news[..played].iter().all(|&n| n > 0),
        "a minute with nothing: {news:?} {diary:#?}"
    );
}

#[test]
fn no_world_waits_long_for_the_first_upgrade() {
    let mut all: Vec<u32> = Vec::new();
    for seed in 2..14 {
        let Played { diary, upgrade, .. } = play(seed, 20);
        let at = upgrade.unwrap_or_else(|| panic!("seed {seed}: {diary:#?}"));
        all.push(at);
    }
    all.sort_unstable();
    assert!(all[all.len() / 2] <= 15 * 60, "{all:?}");
}

#[test]
fn the_note_goes_where_its_goal_is_done_and_can_be_put_away() {
    let mut h = in_the_world();
    // Nothing is made yet, but for nails: planks come next.
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    let sim = &mut shell.session_mut().sim;
    let content = sim.content.clone();
    let (nails, _) = content.items.find("nails").unwrap();
    let ql = content.tuning.combat.drop_ql;
    sim.world.grant(&content, nails, 8, ql);
    h.steps(guide::DONE_TICKS + 2);
    let note = view(&h).guide.unwrap_or_else(|| panic!("no note"));
    assert_eq!((note.id.as_str(), note.done), ("planks", false));
    click_hit(&mut h, widget::GUIDE, item::GO);
    let shown = view(&h);
    assert_eq!(shown.header.page, "carpentry");
    let PageView::Workbench(bench) = shown.page else {
        panic!("{:?}", shown.page)
    };
    let picked = bench.detail.map(|d| d.action);
    assert_eq!(picked.as_deref(), Some("saw_plank_birch"));
    // Put away, it stays away when the world is opened again.
    click_hit(&mut h, widget::GUIDE, item::CLOSE);
    assert!(view(&h).guide.is_none());
    crate::choose_in_menu(&mut h, game::shell::pause::PauseChoice::Title);
    crate::click_key(&mut h, "title.continue");
    h.steps(2);
    assert!(view(&h).guide.is_none());
    // A new world has its own.
    crate::choose_in_menu(&mut h, game::shell::pause::PauseChoice::Title);
    crate::click_key(&mut h, "title.new_game");
    crate::click_key(&mut h, "title.replace_yes");
    h.steps(2);
    let note = view(&h).guide.unwrap_or_else(|| panic!("no note"));
    assert_eq!(note.id, "lamp");
}

#[test]
fn the_note_is_in_the_sidebar_on_every_page_and_over_none() {
    let mut h = in_the_world();
    let layout = Shell::layout(h.ctx(), Head::Scene);
    for page in ["bank", "character", "log", "smithing"] {
        let rows = view(&h).sidebar.rows;
        click_hit(
            &mut h,
            widget::SIDEBAR,
            place(&rows, |r| r.id == page && r.kind != RowKind::Group),
        );
        assert!(view(&h).guide.is_some(), "{page}");
        let hits = h.game().buffer().hits().iter();
        let notes: Vec<_> = hits.filter(|hit| hit.widget == widget::GUIDE).collect();
        assert_eq!(notes.len(), 2, "{page}: the note and its close mark");
        let edge = layout.sidebar.px().w;
        for note in notes {
            assert!(note.rect.x + note.rect.w <= edge, "{page}");
        }
    }
}
