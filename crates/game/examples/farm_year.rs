//! A year on the farm, by farmers who only differ in what they plan
//! (ticket 0352):
//!
//! ```text
//! cargo run --release -p tarrowby-idle --example farm_year [-- <folder> [level]]
//! ```
//!
//! - **one crop** sows the crop worth most to it when it opens, in every field,
//!   and never looks at the year or the soil;
//! - **left alone** keeps the plan a new field comes with and buys its first seed,
//!   then never buys any again;
//! - **planned** keeps that plan and buys the seed the page says it lacks.
//!
//! Each looks in twice a day for a round, or eight times, two hours apart, or
//! keeps at the fields day and night.
//! What the fields give is priced as it comes in. With a `<folder>` its
//! `content/crops.ron`, say, takes the place of the game's: another year to
//! compare with. The numbers are an average of three seeds.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use rules::bank_cmd::sale_value;
use rules::content::ContentFile;
use rules::content::kinds::shop::Give;
use rules::farm::{self, FarmCmd, FarmEvent, rotation};
use rules::state::Until;
use rules::units::{Coins, Ql};
use rules::{Command, Content, CropId, Event, Pts, Sim, VecSink};

/// An hour, in steps.
const HOUR: u32 = 3_600 * 60;
/// Days in a year.
const YEAR: usize = 28;
/// How the farmers look in: its name, and the hours after each look of a day;
/// day and night at the fields they only plan twice a day.
const LOOKS: [(&str, bool, &[u32]); 3] = [
    ("twice a day", false, &[12, 12]),
    ("eight times", false, &[2, 2, 2, 2, 2, 2, 2, 10]),
    ("all day", true, &[12, 12]),
];

/// What a farmer plans.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Plans {
    One,
    Alone,
    Planned,
}

/// What a year came to.
#[derive(Default)]
struct Year {
    crops: u64,
    coins: u64,
    seed: u64,
    soil: u64,
    skill: u64,
}

fn run(sim: &mut Sim, command: &Command, year: &mut Year) {
    let mut sink = VecSink::new(0);
    if sim.apply_to(command, &mut sink).is_err() {
        return;
    }
    for event in sink.events {
        if let Event::Farm(FarmEvent::Harvest {
            plot,
            crop,
            count,
            ql,
        }) = event
            && !sim.world.farm.plots[usize::from(plot)].garden
        {
            let item = sim.content.crops.get(crop).item;
            year.crops += count;
            year.coins += sale_value(&sim.content, item, ql, count).0;
        }
    }
}

/// Buys one sowing of `crop` for a field, if none is held.
fn buy(sim: &mut Sim, crop: CropId, fields: u32, year: &mut Year) {
    let content = Arc::clone(&sim.content);
    let def = content.crops.get(crop);
    let item = def.plant;
    let held: u64 = sim.world.bank.stacks_of(item).map(|(_, s)| s.count).sum();
    let count = def.seed * fields;
    if held >= count.into() {
        return;
    }
    sim.world.grant(&content, item, count, Ql(20 * Ql::SCALE));
    let mut offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
    let sells = |give: &Give| matches!(give, Give::Item { item: i, .. } if *i == item);
    let price = offers.find(|o| sells(&o.give)).map_or(0, |o| o.price.0);
    year.seed += price * u64::from(count);
}

/// What `crop` is worth to someone who looks in twice a day, or by the hour.
fn worth(content: &Content, crop: CropId, always: bool) -> u64 {
    if !always {
        return rotation::worth(content, crop);
    }
    let def = content.crops.get(crop);
    let gives = u64::from(def.gives.0 + def.gives.1);
    gives * content.items.get(def.item).value.0 * 1_000 / u64::from(def.grow / 3_600)
}

fn plan(sim: &mut Sim, (plans, always): (Plans, bool), year: &mut Year) {
    let content = Arc::clone(&sim.content);
    let plots = farm::plots(&content, &sim.world).into_owned();
    let fields = || (0u8..).zip(&plots).filter(|(_, p)| !p.garden);
    let count = u32::try_from(fields().count()).unwrap_or(0);
    for (plot, field) in fields() {
        match plans {
            Plans::One => {
                let open = content
                    .crops
                    .iter()
                    .filter(|&(id, c)| !c.garden && farm::grown(&content, &sim.world, id).is_ok());
                let best = open.map(|(id, _)| id);
                let best = best.max_by_key(|&id| worth(&content, id, always));
                if best != field.plan {
                    let to = Command::Farm(FarmCmd::Plan { plot, crop: best });
                    run(sim, &to, year);
                    if let Some(crop) = best {
                        buy(sim, crop, count, year);
                    }
                }
            }
            Plans::Planned | Plans::Alone => {}
        }
    }
    for plot in farm::plots(&content, &sim.world).into_owned() {
        for crop in plot.steps().into_iter().filter(|_| plot.rotates()) {
            let crop = rotation::stands_for(&content, &sim.world, &plot, crop);
            if plot.kept(crop).is_none() && plot.grows.is_none_or(|g| g.crop != crop) {
                buy(sim, crop, 1, year);
            }
        }
    }
}

fn play(
    content: &Arc<Content>,
    (seed, level): (u64, u32),
    plans: Plans,
    (always, hours): (bool, &[u32]),
) -> Year {
    let mut sim = Sim::new(Arc::clone(content), seed);
    let farming = farm::skill_of(content, false).unwrap_or_default();
    for (skill, to) in [("foraging", 6), ("blacksmithing", 1)] {
        if let Some((skill, _)) = content.skills.find(skill) {
            sim.world.skills[usize::from(skill.0)] = Pts::points(to);
        }
    }
    sim.world.skills[usize::from(farming.0)] = Pts::points(level);
    for tool in ["rake", "scythe", "sickle", "shovel"] {
        if let Some((item, _)) = content.items.find(tool) {
            sim.world.grant(content, item, 1, Ql(40 * Ql::SCALE));
        }
    }
    let mut year = Year::default();
    let action = farm::work_of(content, false).unwrap_or_default();
    let mut crops = 0;
    for hours in std::iter::repeat_n(hours, YEAR).flatten() {
        // Fields as the skill allows, whatever they cost.
        while let (_, Some(more)) = farm::more(content, &sim.world, false)
            && sim.world.skill(farming) >= more.level
        {
            for input in more.inputs.clone() {
                let (item, count) = match input {
                    rules::content::kinds::action::Input::Item { item, count, .. } => (item, count),
                    rules::content::kinds::action::Input::Tag { tag, count, .. } => {
                        (content.items_with_tag[&tag][0], count)
                    }
                };
                sim.world.grant(content, item, count, Ql(20 * Ql::SCALE));
            }
            sim.world.coins = Coins(sim.world.coins.0 + more.coins.0);
            run(
                &mut sim,
                &Command::Farm(FarmCmd::Clear { garden: false }),
                &mut year,
            );
        }
        let open = content.crops.iter();
        let open = open.filter(|&(id, _)| farm::grown(content, &sim.world, id).is_ok());
        let open = open.count() + 1_000 * usize::from(farm::season(content, &sim.world) as u8);
        if plans != Plans::Alone || crops == 0 {
            plan(&mut sim, (plans, always), &mut year);
        }
        crops = open;
        let until = if always { Until::Forever } else { Until::Due };
        let start = Command::Start {
            action,
            target: None,
            until,
        };
        run(&mut sim, &start, &mut year);
        run(
            &mut sim,
            &Command::Advance {
                steps: hours * HOUR,
            },
            &mut year,
        );
    }
    let fields = sim.world.farm.plots.iter().filter(|p| !p.garden);
    let soils: Vec<u64> = fields.map(|p| p.soil.0.into()).collect();
    year.soil = soils.iter().sum::<u64>() / soils.len() as u64;
    year.skill = sim.world.skill(farming).0.into();
    year
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let folder = args.next().filter(|f| f != "-");
    let bundle = game::game().bundle();
    let paths = bundle.files_under("content");
    let texts: Vec<(String, String)> = paths
        .into_iter()
        .filter_map(|path| {
            let own = folder.as_ref();
            let own = own.and_then(|f| std::fs::read_to_string(format!("{f}/{path}")).ok());
            let text = own.or_else(|| bundle.file(path).map(Into::into))?;
            Some((path.to_owned(), text))
        })
        .collect();
    let files: Vec<ContentFile<'_>> = texts
        .iter()
        .map(|(path, text)| ContentFile { path, text })
        .collect();
    let content = match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(errors) => {
            let _ = writeln!(std::io::stderr(), "{errors:#?}");
            return ExitCode::FAILURE;
        }
    };
    let only: Option<u32> = args.next().and_then(|l| l.parse().ok());
    let mut out = std::io::stdout();
    for level in [1, 10, 25, 45, 65, 85] {
        if only.is_some_and(|only| only != level) {
            continue;
        }
        for (visits, always, hours) in LOOKS {
            for (plans, name) in [
                (Plans::One, "one crop"),
                (Plans::Alone, "left alone"),
                (Plans::Planned, "planned"),
            ] {
                let years =
                    [1, 2, 3].map(|seed| play(&content, (seed, level), plans, (always, hours)));
                let mean = |f: fn(&Year) -> u64| years.iter().map(f).sum::<u64>() / 3;
                let _ = writeln!(
                    out,
                    "from {level:2}, {visits:11}, {name:10}: {:7} crops, {:8} c less {:5} c of seed, soil {:3}, skill {:3}.{:02}",
                    mean(|y| y.crops),
                    mean(|y| y.coins),
                    mean(|y| y.seed),
                    mean(|y| y.soil) / u64::from(Ql::SCALE),
                    mean(|y| y.skill) / u64::from(Pts::SCALE),
                    mean(|y| y.skill) % u64::from(Pts::SCALE) * 100 / u64::from(Pts::SCALE),
                );
            }
        }
    }
    ExitCode::SUCCESS
}
