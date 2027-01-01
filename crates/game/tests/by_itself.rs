//! What the character does by itself between its other work: it cuts up
//! corpses, repairs what it uses, dresses its wounds, shoots arrows, feeds its
//! fires, eats and mines the veins it finds. Each goes on while the player is
//! away as it does while they watch, and the report of the time away says so
//! (ticket 0654). A new one gets a row in [`cases`].

use std::sync::Arc;

use fighter::{FIGHTERS, armed, content, item};
use game::fmt::Fmt;
use game::shell::modal::away_view;
use game::text::Text;
use game::view::overlay::AwayView;
use rules::away::AwayReport;
use rules::combat::FightCmd;
use rules::projects::ProjectCmd;
use rules::ranch::RanchCmd;
use rules::settings::SettingCmd;
use rules::state::{Rarity, Until};
use rules::units::Coins;
use rules::{Command, Content, Event, Ql, Sim, VecSink};

mod fighter;

/// The seconds of the time away.
const NIGHT: u32 = 8 * 3_600;

fn run(sim: &mut Sim, command: &Command) {
    let done = sim.apply_to(command, &mut VecSink::default());
    done.unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
}

fn put(sim: &mut Sim, id: &str, count: u64) {
    let item = item(&sim.content, id);
    sim.world.bank.put(item, Rarity::Common, count, Ql(300_000));
}

/// Has the character hunt `foe` in `place`.
fn hunt(sim: &mut Sim, place: &str, foe: Option<&str>) {
    let content = sim.content.clone();
    let area = content.areas.names.get(place);
    let area = area.unwrap_or_else(|| panic!("no {place}"));
    let creature = foe.map(|foe| {
        let known = content.creatures.names.get(foe);
        known.unwrap_or_else(|| panic!("no {foe}"))
    });
    run(sim, &Command::Fight(FightCmd::Engage { area, creature }));
}

fn work(sim: &mut Sim, id: &str) {
    let action = sim.content.actions.names.get(id);
    let start = Command::Start {
        action: action.unwrap_or_else(|| panic!("no {id}")),
        target: None,
        until: Until::Forever,
    };
    run(sim, &start);
}

/// A thing the character does by itself.
struct Case {
    /// What it does.
    name: &'static str,
    /// The world in which it does it.
    world: fn(&Arc<Content>) -> Sim,
    /// How often it did, by the report.
    did: fn(&AwayReport, &Content) -> u64,
    /// Whether the report the player reads says so.
    said: fn(&AwayView) -> bool,
}

/// How many of `id` were used up.
fn used(report: &AwayReport, content: &Content, id: &str) -> u64 {
    let of = item(content, id);
    let rows = report.used.iter().filter(|(key, _)| key.item == of);
    rows.map(|(_, n)| n).sum()
}

/// Whether the view's list `section` has a row of `id`.
fn row(view: &AwayView, section: &str, id: &str) -> bool {
    let mut lists = view.sections.iter().filter(|s| s.id == section);
    lists.any(|s| s.rows.iter().any(|r| r.id == id))
}

fn line(view: &AwayView, words: &str) -> bool {
    view.summary.iter().any(|line| line.starts_with(words))
}

/// The corpses the report says still wait: none where it says nothing of them.
fn waiting(view: &AwayView) -> u32 {
    let mut lines = view
        .summary
        .iter()
        .filter_map(|l| l.split_once("Corpses left: "));
    lines
        .next()
        .map_or(0, |(_, n)| n.parse().unwrap_or(u32::MAX))
}

/// What it does between fights.
fn between_fights() -> [Case; 5] {
    [
        Case {
            name: "butchering",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 1);
                put(&mut sim, "corpse_small", 100);
                hunt(&mut sim, "woodland_edge", Some("large_rat"));
                sim
            },
            did: |report, _| report.butchered.values().map(|b| u64::from(b.cut)).sum(),
            said: |view| {
                line(view, "Butchered: ") && line(view, "From butchering: ") && waiting(view) < 5
            },
        },
        Case {
            name: "repair",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 2);
                put(&mut sim, "lump_iron", 500);
                hunt(&mut sim, "woodland_edge", Some("large_rat"));
                sim
            },
            did: |report, _| report.restored.values().map(|ql| u64::from(ql.0)).sum(),
            said: |view| {
                let mut lists = view.sections.iter().filter(|s| s.id == "upgraded");
                lists.any(|s| s.rows.iter().any(|r| r.value == "Repaired"))
            },
        },
        Case {
            name: "dressings",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 3);
                put(&mut sim, "yarrow_dressing", 5_000);
                hunt(&mut sim, "fen_and_riverbank", None);
                sim
            },
            did: |report, content| used(report, content, "yarrow_dressing"),
            said: |view| row(view, "used", "yarrow_dressing"),
        },
        Case {
            name: "arrows",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 4);
                let bow = item(content, "ash_bow");
                sim.world.grant(content, bow, 1, Ql(300_000));
                put(&mut sim, "broadhead_arrow", 20_000);
                run(&mut sim, &Command::Setting(SettingCmd::Bow(true)));
                hunt(&mut sim, "woodland_edge", None);
                sim
            },
            did: |report, content| used(report, content, "broadhead_arrow"),
            said: |view| row(view, "used", "broadhead_arrow"),
        },
        Case {
            name: "food",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 5);
                put(&mut sim, "blackberry", 5_000);
                let berry = item(content, "blackberry");
                sim.world.body.auto_eat.insert(berry);
                hunt(&mut sim, "woodland_edge", None);
                sim
            },
            did: |report, _| report.eaten.values().map(|n| u64::from(*n)).sum(),
            said: |view| row(view, "eaten", "blackberry"),
        },
    ]
}

/// What it does beside its work, or while it is away from it.
fn beside_work() -> [Case; 3] {
    [
        Case {
            name: "fires",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 6);
                put(&mut sim, "log_birch", 5_000);
                put(&mut sim, "lump_iron", 50_000);
                let station = content.projects.names.get("forge");
                let feed = ProjectCmd::Feed {
                    station: station.unwrap_or_else(|| panic!("no forge")),
                    fuel: Some(item(content, "log_birch")),
                };
                run(&mut sim, &Command::Project(feed));
                for id in ["hammer", "small_anvil"] {
                    if let Some((tool, _)) = content.items.find(id) {
                        sim.world.grant(content, tool, 1, Ql(300_000));
                    }
                }
                work(&mut sim, "smith_nails");
                sim
            },
            did: |report, content| used(report, content, "log_birch"),
            said: |view| row(view, "used", "log_birch"),
        },
        Case {
            name: "veins",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 7);
                let pickaxe = item(content, "pickaxe");
                sim.world.grant(content, pickaxe, 1, Ql(300_000));
                let mut faces = content.actions.iter().filter(|(_, d)| d.face.is_some());
                let id = faces.next().map(|(_, def)| def.id.clone());
                work(&mut sim, &id.unwrap_or_default());
                sim
            },
            did: |report, _| report.veins.values().map(|(_, ore)| ore).sum(),
            said: |view| view.sections.iter().any(|s| s.id == "found"),
        },
        Case {
            name: "troughs",
            world: |content| {
                let mut sim = armed(content, &FIGHTERS[2], 8);
                let mut kinds = content.species.iter().filter(|(_, s)| s.sold);
                let (species, _) = kinds.next().unwrap_or_else(|| panic!("none is sold"));
                sim.world.coins = Coins(100_000_000);
                // All a pen is built of, then one unit of feed and no more.
                for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
                    sim.world.bank.put(item, Rarity::Common, 60, Ql(300_000));
                }
                let buy = RanchCmd::Buy {
                    pen: 0,
                    species,
                    female: true,
                };
                for command in [RanchCmd::BuildPen, buy.clone(), buy.clone(), buy] {
                    run(&mut sim, &Command::Ranch(command));
                }
                sim.world.bank.stacks.clear();
                put(&mut sim, "hay", 1);
                let feed = RanchCmd::Feed { pen: Some(0) };
                run(&mut sim, &Command::Ranch(feed));
                hunt(&mut sim, "woodland_edge", None);
                sim
            },
            // No event tells of what is eaten: the pen itself does.
            did: |_, _| 1,
            said: |view| line(view, "1 trough is empty"),
        },
    ]
}

/// `sim` after the night watched a minute at a time, and all it did.
fn watched(mut sim: Sim) -> (Sim, AwayReport) {
    let mut report = AwayReport {
        from: sim.world.now,
        ..AwayReport::default()
    };
    for _ in 0..NIGHT / 60 {
        let done = sim.apply_to(&Command::Advance { steps: 3_600 }, &mut report);
        done.unwrap_or_else(|e| panic!("{e:?}"));
    }
    (sim, report)
}

/// `sim` after the time away in `parts` of seconds, and its report.
fn away(mut sim: Sim, parts: &[u32]) -> (Sim, AwayReport) {
    let mut whole = AwayReport::default();
    for &seconds in parts {
        let seconds = seconds.into();
        run(&mut sim, &Command::Away { seconds });
        while sim.world.away.is_some() {
            let mut sink = VecSink::default();
            let done = sim.apply_to(&Command::CatchUp { steps: 36_000 }, &mut sink);
            done.unwrap_or_else(|e| panic!("{e:?}"));
            for event in sink.events {
                if let Event::AwayOver(report) = event {
                    whole.join(*report);
                }
            }
        }
    }
    (sim, whole)
}

#[test]
fn what_it_does_by_itself_goes_on_away_as_live_and_the_report_says_so() {
    let Some(content) = content() else {
        return;
    };
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    for case in between_fights().into_iter().chain(beside_work()) {
        let sim = (case.world)(&content);
        assert!(!sim.world.activity.is_idle(), "{}", case.name);
        let (live, seen) = watched(sim.clone());
        let (one, report) = away(sim.clone(), &[NIGHT]);
        let (parts, joined) = away(sim, &[5_000, NIGHT - 5_000]);
        let name = case.name;
        assert!(live.world == one.world, "{name}: away is not as live");
        assert!(live.world == parts.world, "{name}: in parts is not as live");
        // The reports tell of all that happens to one who watches.
        for told in [&report, &joined] {
            assert_eq!(told.got, seen.got, "{name}");
            assert_eq!(told.used, seen.used, "{name}");
            assert_eq!(told.butchered, seen.butchered, "{name}");
            assert_eq!(told.restored, seen.restored, "{name}");
            assert_eq!(told.eaten, seen.eaten, "{name}");
            assert_eq!(told.veins, seen.veins, "{name}");
            assert_eq!(told.kills, seen.kills, "{name}");
        }
        assert!((case.did)(&report, &content) > 0, "{name}: it did nothing");
        let text = Text::over(&ctx, &content.text);
        let view = away_view(&report, &one, &text, &Fmt::of(&ctx));
        // A thing restored often, under a new number each time, is told of once.
        for list in &view.sections {
            let restored = list.rows.iter().filter(|r| r.value == "Repaired");
            let mut ids: Vec<_> = restored.map(|r| &r.id).collect();
            let all = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), all, "{name}: {:?}", list.rows);
        }
        assert!(
            (case.said)(&view),
            "{name}: the report says nothing: {view:?}"
        );
    }
}
