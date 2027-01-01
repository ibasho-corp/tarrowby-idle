//! How soon each ore is first found and how much of each an hour brings
//! (`docs/design/progression.md` §8), for a player who mines on at the rock
//! face and for one who prospects for every ore that opens:
//!
//! ```text
//! cargo run --release -p tarrowby-idle --example veins -- <hours> <seeds> [<face>]
//! ```
//!
//! Then how many hours of searching for each metal and mining its veins bring one
//! pure lump, at the level from which pure seams come and at 99.
//!
//! `<face>` tries other chances than the content's, written as there:
//! `chance: "8%", creep: "0.3%", first: "10%", first_creep: "3%"`. The pickaxe is of the character's level, and the bank never fills.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;
use std::sync::Arc;

use rules::content::ContentFile;
use rules::state::Until;
use rules::units::{Pts, Ql};
use rules::veins::{self, VeinEvent};
use rules::{ActionId, Command, Content, Event, Sim, VecSink};

type Failure = Box<dyn std::error::Error>;

/// The hours that end each window the ore is told for.
const WINDOWS: [u32; 4] = [10, 50, 200, u32::MAX];

/// What a world brought.
#[derive(Default)]
struct Run {
    /// The minute each ore was opened by its level.
    opened: BTreeMap<ActionId, u32>,
    /// The minute each ore was first found.
    found: BTreeMap<ActionId, u32>,
    /// The ore mined, by ore and window.
    ore: BTreeMap<(ActionId, usize), u64>,
    /// Mining's level at the end.
    level: u8,
}

fn start(sim: &mut Sim, action: ActionId) -> bool {
    let command = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply_to(&command, &mut VecSink::default()).is_ok()
}

/// Plays `hours` of a world; `seeks` for a player who prospects.
fn play(content: &Arc<Content>, seed: u64, hours: u32, seeks: bool) -> Result<Run, Failure> {
    let mut sim = Sim::new(Arc::clone(content), seed);
    sim.world.bank.slots = 5_000;
    let face = content.actions.names.get("mine_rock").ok_or("no rock")?;
    let (pickaxe, _) = content.items.find("pickaxe").ok_or("no pickaxe")?;
    let mining = content.actions.get(face).skill;
    let ores = veins::ores(content, face);
    let mut run = Run::default();
    let (mut grade, mut sought) = (0, None);
    for minute in 0..hours * 60 {
        let level = u32::from(sim.world.skill(mining).whole());
        if level / 5 + 1 > grade {
            grade = level / 5 + 1;
            let ql = Ql(level.max(10) * Ql::SCALE);
            sim.world.grant(content, pickaxe, 1, ql);
        }
        for &ore in &ores {
            if sim.unlocked(ore) {
                run.opened.entry(ore).or_insert(minute);
            }
        }
        // The first ore that is open, never found, and can be looked for.
        let next = ores.iter().copied().filter(|ore| {
            seeks && run.opened.contains_key(ore) && !sim.world.veins.found.contains_key(ore)
        });
        let mut next = next.filter_map(|ore| veins::search_for(content, ore));
        let next = next.rfind(|&search| sim.unlocked(search));
        if minute == 0 || next != sought {
            sought = next;
            if !start(&mut sim, next.unwrap_or(face)) {
                return Err("work did not start".into());
            }
        }
        let mut sink = VecSink::default();
        sim.apply_to(&Command::Advance { steps: 3_600 }, &mut sink)
            .map_err(|why| format!("{why:?}"))?;
        let window = WINDOWS
            .iter()
            .position(|&end| minute < end.saturating_mul(60));
        for event in sink.events {
            match event {
                Event::Vein(VeinEvent::Found {
                    action,
                    first: true,
                    ..
                }) => {
                    run.found.insert(action, minute);
                }
                Event::Vein(VeinEvent::Taken { action, count }) => {
                    let key = (action, window.unwrap_or(0));
                    *run.ore.entry(key).or_default() += u64::from(count);
                }
                _ => {}
            }
        }
    }
    run.level = sim.world.skill(mining).whole();
    Ok(run)
}

/// The pure lumps that `hours` of searching and mining bring, looking for what
/// `mine` mines at `level` of Mining and Prospecting.
fn seams(content: &Arc<Content>, (mine, level): (ActionId, u32), (seed, hours): (u64, u32)) -> u64 {
    let mut sim = Sim::new(Arc::clone(content), seed);
    sim.world.bank.slots = 5_000;
    let Some(search) = veins::search_for(content, mine) else {
        return 0;
    };
    for action in [search, mine] {
        let skill = content.actions.get(action).skill;
        sim.world.skills[usize::from(skill.0)] = Pts::points(level);
    }
    if let Some((pickaxe, _)) = content.items.find("pickaxe") {
        let ql = Ql(level * Ql::SCALE);
        sim.world.grant(content, pickaxe, 1, ql);
    }
    let skills = sim.world.skills.clone();
    if !start(&mut sim, search) {
        return 0;
    }
    for _ in 0..hours * 6 {
        let pass = Command::Advance { steps: 36_000 };
        if sim.apply_to(&pass, &mut VecSink::default()).is_err() {
            return 0;
        }
        sim.world.skills.clone_from(&skills);
    }
    let lump = content.tuning.seams.item;
    let held = lump.map(|lump| sim.world.bank.stacks_of(lump).map(|(_, s)| s.count).sum());
    held.unwrap_or(0)
}

/// Writes [`seams`] of each metal over `seeds` worlds.
fn pure(
    content: &Arc<Content>,
    face: ActionId,
    (hours, seeds): (u32, u32),
    out: &mut impl Write,
) -> Result<(), Failure> {
    let ores = veins::ores(content, face);
    for level in [content.tuning.seams.from, 99] {
        writeln!(out, "\nhours for a pure lump at {level}")?;
        for &mine in ores.iter().filter(|&&ore| veins::has_seams(content, ore)) {
            let lumps: u64 = std::thread::scope(|s| {
                let all: Vec<_> = (0..seeds)
                    .map(|seed| {
                        s.spawn(move || seams(content, (mine, level), (seed.into(), hours)))
                    })
                    .collect();
                all.into_iter().filter_map(|run| run.join().ok()).sum()
            });
            let each = f64::from(hours * seeds) / f64::from(u32::try_from(lumps)?);
            let name = content.actions.names.name(mine);
            writeln!(out, "{name:<20} {each:>6.1} h  ({lumps} lumps)")?;
        }
    }
    Ok(())
}

/// The game's content, with the rock's chances `face` if there are any.
fn content(face: Option<&str>) -> Result<Arc<Content>, Failure> {
    const FROM: &str = "face: (";
    let bundle = game::game().bundle();
    let mut texts: Vec<(&str, String)> = Vec::new();
    for path in bundle.files_under("content") {
        let mut text = bundle.file(path).ok_or("not text")?.to_string();
        if let Some((before, after)) = text.split_once(FROM)
            && let (Some(face), Some((_, after))) = (face, after.split_once(')'))
        {
            text = format!("{before}{FROM}{face}){after}");
        }
        texts.push((path, text));
    }
    let files = texts.iter().map(|(path, text)| ContentFile { path, text });
    let files: Vec<ContentFile<'_>> = files.collect();
    let content = Content::build(&files).map_err(|e| format!("{e:#?}"))?;
    Ok(Arc::new(content))
}

/// The middle of `all` minutes and its nine tenths, `unit` minutes to one.
fn middle(mut all: Vec<u32>, of: usize, unit: f64) -> String {
    if all.is_empty() || all.len() * 10 < of * 9 {
        return format!("{}/{of}", all.len());
    }
    all.sort_unstable();
    let at = |tenths: usize| f64::from(all[(all.len() - 1) * tenths / 10]) / unit;
    format!("{:.1} ({:.1})", at(5), at(9))
}

fn main() -> Result<(), Failure> {
    let mut args = std::env::args().skip(1);
    let mut number = |or: u32| args.next().map_or(Ok(or), |a| a.parse());
    let (hours, seeds) = (number(300)?, number(8)?);
    let content = content(args.next().as_deref())?;
    let face = content.actions.names.get("mine_rock").ok_or("no rock")?;
    let mut out = std::io::stdout().lock();
    pure(&content, face, (hours, seeds), &mut out)?;
    for seeks in [false, true] {
        let runs = std::thread::scope(|s| {
            let all: Vec<_> = (0..seeds)
                .map(|seed| {
                    let content = &content;
                    s.spawn(move || {
                        play(content, seed.into(), hours, seeks).map_err(|e| e.to_string())
                    })
                })
                .collect();
            let done = all.into_iter().map(std::thread::ScopedJoinHandle::join);
            done.map(|run| run.unwrap_or_else(|_| Err("a world broke".to_owned())))
                .collect::<Result<Vec<Run>, String>>()
        })?;
        let who = if seeks { "prospects" } else { "mines on" };
        let levels: Vec<u8> = runs.iter().map(|r| r.level).collect();
        writeln!(out, "\n{who}, {hours} h, {seeds} worlds, Mining {levels:?}")?;
        writeln!(
            out,
            "{:<20} {:>16} {:>16}   ore an hour to 10 h, 50 h, 200 h, the end",
            "median (p90)", "found, hours", "waited, minutes"
        )?;
        let mut sums = [0.0; WINDOWS.len()];
        for ore in veins::ores(&content, face) {
            let found = runs.iter().filter_map(|r| r.found.get(&ore).copied());
            let waits = runs
                .iter()
                .filter_map(|r| Some(r.found.get(&ore)?.saturating_sub(*r.opened.get(&ore)?)));
            let opened = runs.iter().filter(|r| r.opened.contains_key(&ore)).count();
            let mut line = format!(
                "{:<20} {:>16} {:>16}  ",
                content.actions.names.name(ore),
                middle(found.collect(), runs.len(), 60.0),
                middle(waits.collect(), opened, 1.0)
            );
            let mut from = 0;
            for (n, &end) in WINDOWS.iter().enumerate() {
                let end = end.min(hours);
                if end > from {
                    let all: u64 = runs.iter().filter_map(|r| r.ore.get(&(ore, n))).sum();
                    let time = f64::from(end - from) * f64::from(seeds);
                    let rate = f64::from(u32::try_from(all)?) / time;
                    sums[n] += rate;
                    let _ = write!(line, " {rate:>7.1}");
                }
                from = from.max(end);
            }
            writeln!(out, "{line}")?;
        }
        writeln!(out, "{:<56} {sums:.1?}", "all ore")?;
    }
    Ok(())
}
