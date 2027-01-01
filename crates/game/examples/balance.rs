//! The pacing bots (`docs/architecture.md` §14): plays each persona of
//! `rules::bots` over many seeds and prints when things happen (p10, p50,
//! p90), what the time goes to, the longest stretches with nothing new,
//! and how that compares with `balance/targets.ron`:
//!
//! ```text
//! cargo run --release -p tarrowby-idle --example balance -- --tries 20 --days 7
//! ```
//!
//! `--over <folder>` lays a folder of files over the game's first, to try a
//! number without changing it (`<folder>/content/shops.ron`);
//! `--persona <name>` plays one, `--threads <n>` sets the threads (6). The
//! numbers never depend on the threads. A missed target fails nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use rules::bots::{self, Persona, Report, Shares, quantile};
use rules::content::kinds::action::ActionKind;
use rules::units::Dec;
use rules::{Content, Pts, SkillId, Steps};
use serde::Deserialize;
use shuyi::prelude::Layer;

type Failure = Box<dyn std::error::Error>;

/// The windows' ends, and what they are called.
const WINDOWS: [(&str, u64); 4] = [("10m", 600), ("1h", 3_600), ("1d", 86_400), ("7d", 604_800)];

/// `balance/targets.ron`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Targets {
    marks: Vec<MarkTarget>,
    dull: Vec<DullTarget>,
    /// What an hour may earn: `tests/earnings`' part.
    #[serde(rename = "spread")]
    _spread: serde::de::IgnoredAny,
}

/// The p50 time of a persona's mark: on the wall, or `played`, at the screen.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkTarget {
    persona: String,
    mark: String,
    #[serde(default)]
    from: Option<Dec<Steps>>,
    to: Dec<Steps>,
    #[serde(default)]
    played: bool,
}

/// The p50 longest dull stretch of a window.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DullTarget {
    window: String,
    most: Dec<Steps>,
}

struct Options {
    tries: u64,
    days: u64,
    threads: usize,
    persona: Option<String>,
    over: Option<PathBuf>,
}

/// One persona and its report from each seed.
struct Played {
    persona: Persona,
    reports: Vec<Report>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Nothing is left to do if stderr is closed.
            let _ = writeln!(std::io::stderr(), "balance: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), Failure> {
    let options = options(std::env::args().skip(1))?;
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../balance/targets.ron");
    let targets: Targets = ron::from_str(&std::fs::read_to_string(path)?)?;
    let mut game = game::game();
    if let Some(folder) = &options.over {
        let mut files = BTreeMap::new();
        read_files(folder, "", &mut files)?;
        let layer = Layer::owned("over".to_owned(), files).map_err(|e| e.to_string())?;
        game = game.over(layer);
    }
    let content = game::content_files::build(&game.bundle()).map_err(|all| {
        all.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let content = Arc::new(content);

    let mut personas = personas(&content);
    if let Some(only) = &options.persona {
        personas.retain(|p| p.name == *only);
        if personas.is_empty() {
            return Err(format!("no persona is called {only}").into());
        }
    }
    let end = options.days * 86_400;
    let windows: Vec<(&str, Steps)> = WINDOWS
        .iter()
        .filter(|(_, secs)| *secs <= end)
        .map(|&(name, secs)| (name, Steps::secs(secs)))
        .collect();
    let ends: Vec<Steps> = windows.iter().map(|w| w.1).collect();
    let played: Vec<Played> = personas
        .into_iter()
        .map(|persona| Played {
            reports: play_all(&content, &persona, &options, &ends),
            persona,
        })
        .collect();

    let mut out = std::io::stdout().lock();
    writeln!(out, "{} seeds each, {} days", options.tries, options.days)?;
    marks(&mut out, &played)?;
    levels(&mut out, &content, &played, &windows)?;
    time(&mut out, &played)?;
    dull(&mut out, &played, &windows, &targets)?;
    judge(&mut out, &played, &targets)
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, Failure> {
    let mut o = Options {
        tries: 20,
        days: 7,
        threads: 6,
        persona: None,
        over: None,
    };
    while let Some(arg) = args.next() {
        let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--tries" => o.tries = value.parse::<u64>()?.max(1),
            "--days" => o.days = value.parse::<u64>()?.clamp(1, 7),
            "--threads" => o.threads = value.parse::<usize>()?.max(1),
            "--over" => o.over = Some(value.into()),
            "--persona" => o.persona = Some(value),
            _ => return Err(format!("no option {arg}").into()),
        }
    }
    Ok(o)
}

/// Every file under `folder`, by its path from the first one.
fn read_files(
    folder: &Path,
    at: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), Failure> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let path = format!("{at}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            read_files(&entry.path(), &format!("{path}/"), files)?;
        } else {
            files.insert(path, std::fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// A focused player of each skill something trains, named after it, then
/// the chain player, the casual one and the fighter.
fn personas(content: &Content) -> Vec<Persona> {
    let trained = |actions: &Vec<rules::ActionId>| {
        actions.iter().any(|&a| {
            let kind = content.actions.get(a).kind;
            matches!(
                kind,
                ActionKind::Gather | ActionKind::Make | ActionKind::Tend
            )
        })
    };
    // The one who plays as a new player does, by the guide.
    let newcomer = Persona {
        guide: game::shell::guide::lessons(content),
        ..Persona::casual()
    };
    let skills = content.actions_of_skill.iter().filter(|(_, a)| trained(a));
    skills
        .map(|(&s, _)| Persona::focused(content.skills.names.name(s).to_owned(), s))
        .chain([Persona::chain(), newcomer, Persona::fighter()])
        .collect()
}

/// `persona`'s report from each seed, in seed order.
fn play_all(content: &Arc<Content>, persona: &Persona, o: &Options, ends: &[Steps]) -> Vec<Report> {
    let seeds: Vec<u64> = (0..o.tries).collect();
    let share = seeds.len().div_ceil(o.threads);
    std::thread::scope(|scope| {
        let workers: Vec<_> = seeds
            .chunks(share)
            .map(|seeds| {
                let play = move |&seed: &u64| bots::play(content, persona, seed, ends);
                scope.spawn(move || seeds.iter().map(play).collect::<Vec<Report>>())
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    })
}

/// p10, p50 and p90 of `values`, each shown by `show`; a try without the
/// value sorts last and shows as never.
fn spread<T: Copy + Ord>(values: Vec<Option<T>>, show: impl Fn(T) -> String) -> String {
    let mut sorted = values;
    sorted.sort_unstable_by_key(|v| (v.is_none(), *v));
    [10, 50, 90]
        .map(|q| {
            quantile(&sorted, q)
                .flatten()
                .map_or("never".to_owned(), &show)
        })
        .join(" / ")
}

/// A mark's wall time in each report.
fn walls(reports: &[Report], mark: &str) -> Vec<Option<Steps>> {
    let at = |r: &Report| r.firsts.get(mark).map(|b| b.wall);
    reports.iter().map(at).collect()
}

/// A time, to three figures or so: `45s`, `7m05s`, `3h20m`, `2d04h`.
fn clock(t: Steps) -> String {
    let s = t.0 / Steps::PER_SECOND;
    match s {
        0..60 => format!("{s}s"),
        60..3_600 => format!("{}m{:02}s", s / 60, s % 60),
        3_600..86_400 => format!("{}h{:02}m", s / 3_600, s / 60 % 60),
        _ => format!("{}d{:02}h", s / 86_400, s / 3_600 % 24),
    }
}

/// When each mark comes, by the median; marks half the tries never reach
/// are left out, and so are whole points between the tens.
fn marks(out: &mut impl Write, played: &[Played]) -> Result<(), Failure> {
    for p in played {
        writeln!(
            out,
            "\n## {}: first times (p10 / p50 / p90)\n",
            p.persona.name
        )?;
        let keys: BTreeSet<&String> = p.reports.iter().flat_map(|r| r.firsts.keys()).collect();
        let mut rows: Vec<(Steps, &str, String)> = Vec::new();
        for key in keys {
            let tens = !key.starts_with("skill.") || key.ends_with('0');
            let mut at = walls(&p.reports, key);
            at.sort_unstable_by_key(|v| (v.is_none(), *v));
            if let Some(Some(mid)) = quantile(&at, 50)
                && tens
                && mid.0 > 0
            {
                rows.push((mid, key, spread(at, clock)));
            }
        }
        rows.sort_unstable();
        for (_, key, at) in rows {
            writeln!(out, "- {key}: {at}")?;
        }
    }
    Ok(())
}

/// The skills that moved, and the money, as each window ends.
fn levels(
    out: &mut impl Write,
    content: &Content,
    played: &[Played],
    windows: &[(&str, Steps)],
) -> Result<(), Failure> {
    writeln!(
        out,
        "\n## Skills and coins as each window ends (p10 / p50 / p90)"
    )?;
    let points = |p: Pts| {
        format!(
            "{}.{}",
            p.0 / Pts::SCALE,
            p.0 % Pts::SCALE * 10 / Pts::SCALE
        )
    };
    for p in played {
        for (i, (window, _)) in windows.iter().enumerate() {
            write!(out, "\n- {} {window}:", p.persona.name)?;
            for &skill in content.actions_of_skill.keys() {
                let at = |r: &Report| skill_at(r, i, skill);
                let all: Vec<Option<Pts>> = p.reports.iter().map(at).collect();
                write!(
                    out,
                    " {} {};",
                    content.skills.names.name(skill),
                    spread(all, points)
                )?;
            }
            let coins = |r: &Report| r.checkpoints.get(i).map(|c| c.coins.0);
            let all = p.reports.iter().map(coins).collect();
            write!(out, " coins {}", spread(all, |c| c.to_string()))?;
        }
    }
    writeln!(out)?;
    Ok(())
}

fn skill_at(report: &Report, window: usize, skill: SkillId) -> Option<Pts> {
    let skills = &report.checkpoints.get(window)?.skills;
    skills.get(usize::from(skill.0)).copied()
}

/// What the time went to, and why work stopped by itself.
fn time(out: &mut impl Write, played: &[Played]) -> Result<(), Failure> {
    writeln!(out, "\n## Time: busy / idle, and stops a day (mean)\n")?;
    for p in played {
        let sum = |of: fn(&Report) -> Shares| {
            let all = p.reports.iter().map(of);
            let s = all.fold([0u64; 2], |a, s| [a[0] + s.busy, a[1] + s.idle]);
            let whole = s.iter().sum::<u64>().max(1);
            s.map(|part| format!("{}%", part * 100 / whole)).join(" / ")
        };
        let mut stops: BTreeMap<&str, u64> = BTreeMap::new();
        let mut days = 0;
        for r in &p.reports {
            days += r.checkpoints.last().map_or(0, |c| c.at.wall.0) / Steps::secs(86_400).0;
            for (why, n) in &r.stops {
                *stops.entry(why).or_insert(0) += u64::from(*n);
            }
        }
        let each = |(why, n): (&&str, &u64)| {
            let tenths = n * 10 / days.max(1);
            format!("{why} {}.{}", tenths / 10, tenths % 10)
        };
        let stops: Vec<String> = stops.iter().map(each).collect();
        writeln!(
            out,
            "- {}: at the screen {}; away {}; stops: {}",
            p.persona.name,
            sum(|r| r.live),
            sum(|r| r.away),
            if stops.is_empty() {
                "none".to_owned()
            } else {
                stops.join(", ")
            }
        )?;
        let luck =
            |of: fn(&bots::Luck) -> u32| -> u32 { p.reports.iter().map(|r| of(&r.luck)).sum() };
        writeln!(
            out,
            "  lucky moments in all runs: {} Rare, {} Masterwork, {} Fabled, {} lost",
            luck(|l| l.found[0]),
            luck(|l| l.found[1]),
            luck(|l| l.found[2]),
            luck(|l| l.lost)
        )?;
    }
    Ok(())
}

/// The longest stretch at the screen with nothing new, by window, with
/// what most often bounds it; and the new things of the window.
fn dull(
    out: &mut impl Write,
    played: &[Played],
    windows: &[(&str, Steps)],
    targets: &Targets,
) -> Result<(), Failure> {
    writeln!(
        out,
        "\n## Longest stretch at the screen with nothing new (p10 / p50 / p90)\n"
    )?;
    for p in played {
        let mut from = Steps::default();
        for (i, &(window, to)) in windows.iter().enumerate() {
            let all: Vec<bots::Dull> = p.reports.iter().filter_map(|r| r.dullest(i)).collect();
            let news = |r: &Report| {
                let new = r.news.iter().filter(|(b, _)| b.wall > from && b.wall <= to);
                Some(new.count())
            };
            let news = spread(p.reports.iter().map(news).collect(), |n| n.to_string());
            let mut bounds: BTreeMap<(&str, &str), usize> = BTreeMap::new();
            for d in &all {
                *bounds.entry((&d.after, &d.until)).or_insert(0) += 1;
            }
            let most = bounds.into_iter().max_by_key(|&(_, n)| n);
            let ((after, until), n) = most.unwrap_or_default();
            let mut spans: Vec<Steps> = all.iter().map(|d| d.played).collect();
            spans.sort_unstable();
            let target = targets.dull.iter().find(|t| t.window == window);
            let over = match (target, quantile(&spans, 50)) {
                (Some(t), Some(mid)) if mid > t.most.0 => "LONG",
                _ => "ok",
            };
            let shown = spread(spans.into_iter().map(Some).collect(), clock);
            writeln!(
                out,
                "- {} {window}: {shown} [{over}]; most often {after} to {until} ({n}/{}); new things {news}",
                p.persona.name,
                all.len()
            )?;
            from = to;
        }
    }
    Ok(())
}

/// Each mark against its target.
fn judge(out: &mut impl Write, played: &[Played], targets: &Targets) -> Result<(), Failure> {
    writeln!(out, "\n## Targets (balance/targets.ron), by the p50\n")?;
    for t in &targets.marks {
        let Some(p) = played.iter().find(|p| p.persona.name == t.persona) else {
            continue;
        };
        let at = |r: &Report| {
            let beat = r.firsts.get(&t.mark)?;
            Some(if t.played { beat.played } else { beat.wall })
        };
        let mut at: Vec<Option<Steps>> = p.reports.iter().map(at).collect();
        at.sort_unstable_by_key(|v| (v.is_none(), *v));
        let from = t.from.as_ref().map_or(Steps::default(), |d| d.0);
        let verdict = match quantile(&at, 50).flatten() {
            Some(mid) if mid < from => "FAST",
            Some(mid) if mid <= t.to.0 => "ok",
            _ => "SLOW",
        };
        writeln!(
            out,
            "- [{verdict}] {} {}: {} (want {} to {}{})",
            t.persona,
            t.mark,
            spread(at, clock),
            clock(from),
            clock(t.to.0),
            if t.played { " at the screen" } else { "" }
        )?;
    }
    Ok(())
}
