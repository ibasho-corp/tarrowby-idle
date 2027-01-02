//! What the content's goods are worth against the time they take, made from
//! the ground up by one pair of hands:
//!
//! ```text
//! cargo run -p tarrowby-idle --example worth                every line off the band
//! cargo run -p tarrowby-idle --example worth -- all         every action
//! cargo run -p tarrowby-idle --example worth -- smithing    one page or skill
//! cargo run -p tarrowby-idle --example worth -- spread      what an hour earns at each level
//! cargo run -p tarrowby-idle --example worth -- spread 56   ... at the levels given
//! cargo run -p tarrowby-idle --example worth -- trails      Tracking beside other gathering and the hunt
//! ```
//!
//! `spread` is another measure, by the game's own rules and a player's level: `tests/earnings`.
//!
//! An action's minutes are its own time at a skill that suits it, its misses,
//! and the minutes of everything it uses; its worth is what comes out at quality 50.
//! A bowl, jar, jug or crucible is never used up and costs nothing: a line that is over the
//! band only with one of quality 100 is marked `OFF with a ware`. The **fair** worth of a minute rises with the level
//! (`hours::FAIR`), so that no craft beats its neighbours by far: made goods lie
//! within `MADE` times it, what is taken from the land within `TAKEN`. An
//! estimate, to find a price that is off; the pacing bots have the last word.
//! Every worth is in hundredths of a copper.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use rules::content::kinds::action::{ActionDef, ActionKind};
use rules::state::Rarity;
use rules::work::ware;
use rules::{Content, Ql};

#[allow(dead_code)]
#[path = "../tests/earnings/mod.rs"]
mod earnings;
#[path = "worth/hours.rs"]
mod hours;

use hours::{Hour, MADE};

/// The band of what is taken from the land.
const TAKEN: (f64, f64) = (0.2, 1.2);
/// How many times as much what `def` makes at quality 50 is worth with the best ware.
fn bettered(content: &Content, def: &ActionDef) -> f64 {
    let core = &content.tuning.core;
    let price = |ql: Ql| f64::from(core.price_by_ql.at(ql.0.into()).0);
    let (plain, best) = (Ql(50 * Ql::SCALE), Ql(100 * Ql::SCALE));
    let adds = def.ware.map(|_| ware::adds(content, Rarity::Common, best));
    adds.map_or(1.0, |adds| price(plain.add_capped(adds)) / price(plain))
}

fn main() -> ExitCode {
    let ask = std::env::args().nth(1);
    let whole = game::game();
    let content = match game::content_files::build(&whole.bundle()) {
        Ok(content) => content,
        Err(all) => {
            eprintln!("the content doesn't build: {} problems", all.len());
            for problem in &all {
                eprintln!("{problem}");
            }
            return ExitCode::FAILURE;
        }
    };
    if ask.as_deref() == Some("spread") {
        let levels = std::env::args().skip(2).filter_map(|l| l.parse().ok());
        let text = earnings::report(&Arc::new(content), levels.collect());
        let told = writeln!(std::io::stdout(), "{text}");
        return told.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    if ask.as_deref() == Some("trails") {
        let levels = std::env::args().skip(2).filter_map(|l| l.parse().ok());
        let levels: Vec<u32> = levels.collect();
        let text = earnings::trail::lines(&Arc::new(content), &levels);
        let told = writeln!(std::io::stdout(), "{text}");
        return told.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    let content = &content;
    let of = hours::all_minutes(content);
    let mut rows = Vec::new();
    for (_, def) in content.actions.iter() {
        let skill = content.skills.get(def.skill);
        let page = skill.page.map_or("", |p| content.pages.get(p).id.as_str());
        let Some(Hour { took, worth, share }) = hours::hour(content, def, &of) else {
            continue;
        };
        let band = if def.kind == ActionKind::Gather {
            TAKEN
        } else {
            MADE
        };
        let off = share < band.0 || share > band.1;
        let best = share * bettered(content, def) > band.1;
        let wanted = match ask.as_deref() {
            None => off || best,
            Some("all") => true,
            Some(name) => name == page || name == skill.id,
        };
        if wanted {
            let mark = match (off, best) {
                (true, _) => "OFF",
                (_, true) => "OFF with a ware",
                _ => "",
            };
            rows.push(format!(
                "{:<14} {:>3} {:<32} {:>7.1} min {:>9.0}c {:>6.2}x {mark}",
                skill.id,
                hours::level(def),
                def.id,
                took,
                worth,
                share
            ));
        }
    }
    rows.sort();
    rows.push(format!("{} lines", rows.len()));
    let text = rows.join("\n");
    if writeln!(std::io::stdout(), "{text}").is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
