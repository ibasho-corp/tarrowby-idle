//! The game's own animals (tickets 0630 to 0632): each coat of each kind has
//! a picture, a name and a price; each kind's set gives something; and no
//! kind is worth buying to sell again, while a perfect ranch of any kind bred
//! only to sell earns about a second job. A build without the private files has no animals.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows what breeding only to sell brings"
)]

use std::sync::Arc;

use rules::mods::Op;
use rules::ranch::{self, Animal, Pen, breed, coats};
use rules::units::{Coins, Mult, Pts};
use rules::{Content, Sim, SpeciesId};

#[allow(dead_code)]
mod earnings;

/// The game's content, the private files' rows included where there are any.
fn content() -> Arc<Content> {
    let built = game::content_files::build(&game::game().bundle());
    Arc::new(built.unwrap_or_else(|errors| panic!("{errors:?}")))
}

/// The kinds that live in pens.
fn penned(content: &Content) -> Vec<SpeciesId> {
    let kinds = content.species.iter().filter(|(_, s)| s.beast.is_none());
    kinds.map(|(id, _)| id).collect()
}

fn animal(species: SpeciesId, female: bool, coat: u8, gene: u8) -> Animal {
    Animal {
        home: 0,
        female,
        coat,
        genes: [gene; 3],
        ..Animal::beast(species, gene)
    }
}

/// A world at this Ranching with every pen it has the level for, all wide.
fn world(content: &Arc<Content>, level: u32) -> Sim {
    let mut sim = Sim::new(Arc::clone(content), 1);
    let t = &content.tuning.ranch;
    sim.world.skills[usize::from(t.skill.0)] = Pts::points(level);
    let open = t.pens.iter().filter(|p| p.level <= Pts::points(level));
    let pen = Pen {
        wide: true,
        ..Pen::default()
    };
    sim.world.ranch.pens = vec![pen; open.count()];
    sim
}

#[test]
fn every_coat_of_every_kind_has_a_picture_a_name_and_a_price() {
    let content = content();
    let game = game::game();
    let ctx = game.ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = game::skin::of(&ctx.game);
    for (_, def) in content.species.iter() {
        let mut names = Vec::new();
        for coat in coats::all() {
            let id = &def.id;
            let name = content.text.get(&format!("species.{id}.coat.{coat}"));
            let name = name.unwrap_or_else(|| panic!("{id}: coat {coat} has no name"));
            assert!(!name.is_empty() && !names.contains(name), "{id}: {name}");
            names.push(name.clone());
            let forms: &[&str] = if def.beast.is_some() {
                &[""]
            } else {
                &["", ".male", ".young"]
            };
            for form in forms {
                let picture = format!("{id}.{coat}{form}");
                let there = skin.art().is_none_or(|art| art.animal(&picture).is_some());
                assert!(there, "{picture} has no picture");
            }
        }
        // A rarer one is never worth less, and the rarest is worth more.
        let price = coats::all().map(|coat| coats::price(&content, coat));
        let price: Vec<Mult> = price.collect();
        assert!(price.is_sorted() && price[0] == Mult::ONE, "{price:?}");
        assert!(price[2] > Mult::ONE && price[3] > price[2], "{price:?}");
        assert!((18_000..=22_000).contains(&price[3].0), "about double");
    }
}

#[test]
fn every_kinds_set_gives_something_the_page_can_say() {
    let content = content();
    let game = game::game();
    let ctx = game.ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let sim = Sim::new(Arc::clone(&content), 1);
    let text = game::text::Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    for (species, def) in content.species.iter() {
        assert!(
            !def.set.is_empty(),
            "{}: owning all coats gives nothing",
            def.id
        );
        for m in &def.set {
            let small = matches!(m.op, Op::Pct(p) if (1..=300).contains(&p.abs()));
            assert!(small, "{}: {m:?}", def.id);
        }
        let said = game::pages::coats::gives(&sim, species, &text, &fmt);
        assert!(said.contains('%'), "{}: {said:?}", def.id);
    }
}

/// The chance of each coat of an animal that is bought.
fn odds(content: &Content) -> [f64; 4] {
    let weights = content.tuning.ranch.coats.map(f64::from);
    let whole: f64 = weights.iter().sum();
    weights.map(|w| w / whole)
}

fn copper(coins: Coins) -> f64 {
    f64::from(u32::try_from(coins.0).unwrap_or(u32::MAX))
}

/// The dearest one that can be bought sells for less than the cheapest costs,
/// so neither a lucky coat nor waiting for one gains anything.
#[test]
fn nothing_bought_sells_at_a_gain_with_any_coat() {
    let content = content();
    let odds = odds(&content);
    for species in penned(&content) {
        let def = content.species.get(species);
        if !def.sold {
            continue;
        }
        for female in [true, false] {
            let sim = world(&content, 100);
            let cost = copper(ranch::price(&content, &sim.world, species, female));
            let ((lo, hi), id) = (content.tuning.ranch.genes[0], &def.id);
            let sale = |coat, gene| {
                let one = animal(species, female, coat, gene);
                copper(ranch::sale(&content, &sim.world, &one))
            };
            let mean = u8::midpoint(lo, hi);
            let lucky: f64 = coats::all().zip(odds).map(|(c, p)| p * sale(c, mean)).sum();
            assert!(lucky < cost / 2.0, "{id}: {lucky} of {cost} on average");
            assert!(sale(3, hi) < cost, "{id}: the rarest coat, {}", sale(3, hi));
            // Bought until the rarest comes, the others sold on the way.
            let tries = 1.0 / odds[3];
            let spent = tries * (cost - lucky);
            assert!(spent > 0.0, "{id}");
        }
    }
}

/// What an hour of a job beside other work is worth by its level, in copper
/// (`docs/design/ranch.md` §5): from 60 on, a third of the best craft.
const WORK: [(u32, f64); 9] = [
    (1, 3.0),
    (20, 9.0),
    (35, 23.0),
    (50, 57.0),
    (60, 115.0),
    (70, 215.0),
    (80, 495.0),
    (90, 950.0),
    (100, 1160.0),
];

fn work(level: u32) -> f64 {
    let after = WORK.iter().position(|&(l, _)| level <= l).unwrap_or(0);
    if after == 0 {
        return WORK[0].1;
    }
    let ((l0, w0), (l1, w1)) = (WORK[after - 1], WORK[after]);
    let part = f64::from(level - l0) / f64::from(l1 - l0);
    w0 * (w1 / w0).powf(part)
}

/// Steps as hours.
fn hours(steps: u32) -> f64 {
    f64::from(steps) / 216_000.0
}

/// What breeding only to sell may bring, of what work of the same level sells
/// for in the same time, from two plain parents and from two of the rarest
/// coat: about a second job, and about two.
const BANDS: [(u8, f64, f64); 2] = [(0, 0.8, 1.1), (3, 1.5, 2.1)];

/// The kinds that may bring less than the bands, and how much of their lowest
/// is asked instead: hens, the first kind, cost next to nothing.
const LESS: [(&str, f64); 1] = [("hen", 0.7)];

/// A ranch of one kind that is bred only to sell.
struct Breeding {
    /// What it brings in an hour, in copper.
    brings: f64,
    /// Whether the young are sold as they are born, not once grown.
    born: bool,
    /// How many females there are to one male.
    females: f64,
}

/// The numbers of a perfect ranch of `species`: parents of coat `coat`, every
/// pen wide and full of it, each number the highest a newborn has, every
/// female paired again at once, each young one sold born or grown, whichever
/// pays more, and with the traits that bring more young and grow them sooner.
/// A price never falls, so a day, a week and a year bring as much an hour, and
/// no mix of kinds brings more than the best of them alone. It takes no hay:
/// feed gives more of what an animal gives, and nothing to its young. What the
/// animals give comes on top.
fn breeding(sim: &Sim, species: SpeciesId, coat: u8) -> Breeding {
    let (content, world) = (&*sim.content, &sim.world);
    let best = breed::line_limit(content, world);
    let (mother, father) = (
        animal(species, true, coat, best),
        animal(species, false, coat, best),
    );
    let may = breed::may(content, world, &mother, &father);
    let traits = || content.traits.iter().map(|(_, t)| t);
    let twins = traits().map(|t| t.twins).max().unwrap_or(0);
    let sooner = traits().map(|t| t.grows).min().unwrap_or(0);
    let carries = hours(may.times.0);
    let grows = hours(may.times.1) * f64::from(100 + sooner) / 100.0;
    let young = f64::from(may.young.0 + may.young.1) / 2.0 + f64::from(twins) / 100.0;
    // A grown one, half of them females, its coat as the pair passes it on.
    let sells = coats::all().zip(may.coats).map(|(c, odds)| {
        let of = |female| {
            let one = animal(species, female, c, best);
            copper(ranch::sale(content, world, &one))
        };
        f64::from(odds.0) / 1e9 * f64::midpoint(of(true), of(false))
    });
    let sells: f64 = sells.sum();
    let places = ranch::places(content, world, 0) * world.ranch.pens.len();
    let places = f64::from(u32::try_from(places).unwrap_or(0));
    // One male does for all; sold as born, one place is kept free.
    let raising = (places - 1.0) / (1.0 + young * grows / carries);
    let born = (places - 2.0) * young / carries * sells / 2.0;
    let raised = raising * young / carries * sells;
    Breeding {
        brings: born.max(raised),
        born: born > raised,
        females: if born > raised { places - 2.0 } else { raising },
    }
}

/// The level at which a perfect ranch of `species` brings the most of what
/// work of the same level does, and how much of it.
fn best_level(content: &Arc<Content>, species: SpeciesId, coat: u8) -> (u32, f64) {
    let from = u32::from(content.species.get(species).level.whole()).max(1);
    let shares = (from..=100).map(|level| {
        let sim = world(content, level);
        (level, breeding(&sim, species, coat).brings / work(level))
    });
    shares.fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
}

/// What the perfect ranch of the best kind for `level` brings, of plain coats.
fn best_ranch(content: &Arc<Content>, level: u32) -> f64 {
    let sim = world(content, level);
    let open = penned(content).into_iter();
    let open = open.filter(|&s| content.species.get(s).level <= Pts::points(level));
    open.map(|s| breeding(&sim, s, 0).brings)
        .fold(0.0, f64::max)
}

/// Beside other work, the best ranch adds about a third of what the best craft
/// of its level earns, and never less at a higher level (ticket 0780).
#[test]
fn a_perfect_ranch_adds_a_third_of_the_best_craft() {
    // The public files alone have neither animals nor enough crafts.
    if !game::has_private_files() {
        return;
    }
    let content = content();
    for level in [50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100] {
        let craft = earnings::measure(&content, level).best[0].copper;
        let ranch = best_ranch(&content, level);
        let share = ranch / craft;
        println!("{level}: {ranch:.0} of {craft:.0}, {share:.2}");
        assert!((0.3..=0.37).contains(&share), "level {level}: {share:.2}");
    }
    let all: Vec<f64> = (1..=100).map(|l| best_ranch(&content, l)).collect();
    assert!(all.is_sorted(), "{all:.0?}");
}

/// A ranch of animals with lesser numbers keeps its share of a perfect one,
/// whatever Ranching adds, as long as they are well bred.
#[test]
fn ranching_adds_as_much_to_every_well_bred_animal() {
    let content = content();
    for species in penned(&content) {
        for level in [50, 70, 90] {
            let sim = world(&content, level);
            let most = content
                .tuning
                .ranch
                .bred
                .at(i64::from(Pts::points(level).0));
            let of = |gene| {
                let one = animal(species, true, 0, gene);
                ranch::bred_price(&content, &sim.world, &one)
            };
            assert_eq!([50, 75, 100].map(of), [most; 3], "at {level}");
            assert_eq!(of(content.tuning.ranch.genes[0].1), Mult::ONE);
            assert!((1..=100).map(of).is_sorted());
        }
    }
}

/// What is wrong with a ranch of `id` that brings `share` of what work does.
fn off(id: &str, share: f64, (coat, least, most): (u8, f64, f64)) -> Option<String> {
    let less = LESS.iter().find(|(kind, _)| *kind == id);
    let least = least * less.map_or(1.0, |(_, less)| *less);
    let wrong = !(least..=most).contains(&share);
    wrong.then(|| format!("{id}, coat {coat}: {share:.2}, not {least:.2} to {most:.2}"))
}

/// Breeding is good money on top of other work, and never runs away: every
/// kind in its band, from below as well as from above.
#[test]
fn a_perfect_ranch_of_any_kind_earns_about_a_second_job() {
    let content = content();
    let mut wrong = Vec::new();
    for species in penned(&content) {
        let def = content.species.get(species);
        for band in BANDS {
            let (level, share) = best_level(&content, species, band.0);
            println!("{}, coat {}: {share:.2} at {level}", def.id, band.0);
            wrong.extend(off(&def.id, share, band));
        }
        // What one sells for: an average one as bought, one of the best
        // numbers of Ranching 80, and such a one of the rarest coat.
        let sim = world(&content, 80);
        let sale = |coat, gene| {
            copper(ranch::sale(
                &content,
                &sim.world,
                &animal(species, true, coat, gene),
            ))
        };
        let (lo, hi) = content.tuning.ranch.genes[0];
        let bought = coats::all().zip(odds(&content));
        let bought: f64 = bought.map(|(c, p)| p * sale(c, u8::midpoint(lo, hi))).sum();
        let bred = breed::line_limit(&content, &sim.world);
        let (cost, plain, rarest) = (def.price.0.0, sale(0, bred), sale(3, bred));
        println!(
            "  a female costs {cost}, sells for {bought:.0}, well bred {plain}, rarest {rarest}"
        );
    }
    assert!(wrong.is_empty(), "set their `sale`: {wrong:#?}");
}

/// What `days` of a perfect ranch of `species` bring, a day each, played by
/// the rules themselves: the births spread over the time a female carries, and
/// three days gone by before the first counts.
fn played(
    content: &Arc<Content>,
    level: u32,
    species: SpeciesId,
    coat: u8,
    days: usize,
) -> Vec<f64> {
    let mut sim = world(content, level);
    let plan = breeding(&sim, species, coat);
    let best = breed::line_limit(content, &sim.world);
    let places = ranch::places(content, &sim.world, 0) * sim.world.ranch.pens.len();
    let places = 1..=u32::try_from(places).unwrap_or(0);
    let females = places
        .filter(|&n| f64::from(n) <= plan.females + 0.5)
        .count();
    let traits = ["fruitful", "early"].map(|t| content.traits.names.get(t));
    let traits: Vec<_> = traits.into_iter().flatten().collect();
    let pens = sim.world.ranch.pens.len();
    for n in 0..=females {
        let mut one = animal(species, n > 0, coat, best);
        one.home = u8::try_from(n % pens).unwrap_or(0);
        one.traits.clone_from(&traits);
        let id = rules::AnimalId(u32::try_from(n).unwrap_or(0));
        sim.world.ranch.animals.insert(id, one);
    }
    let parents = u32::try_from(females).unwrap_or(0) + 1;
    sim.world.ranch.next = parents;
    let father = rules::AnimalId(0);
    let mut brings = vec![0.0; days];
    let (day, first) = (24 * 216_000, 3 * 24 * 216_000);
    let end = first + day * u64::try_from(days).unwrap_or(0);
    let mut fresh = true;
    while sim.world.now.0 < end {
        let now = sim.world.now.0;
        let before = sim.world.coins.0;
        // A sale makes room for the next birth, which is sold as well.
        let spare = |sim: &Sim| {
            let mut young = sim.world.ranch.animals.range(rules::AnimalId(parents)..);
            let sold = young.find(|(_, a)| plan.born || a.grown <= now);
            sold.map(|(id, _)| *id)
        };
        while let Some(animal) = spare(&sim) {
            apply(&mut sim, ranch::RanchCmd::Sell { animal });
        }
        if let Some(today) = now.checked_sub(first) {
            let today = usize::try_from(today / day).unwrap_or(0);
            brings[today] += copper(Coins(sim.world.coins.0 - before));
        }
        // Their care is the player's; here they always have it.
        for one in sim.world.ranch.animals.values_mut() {
            one.condition = (100 * ranch::herd::POINT, now);
        }
        for mother in (1..parents).map(rules::AnimalId) {
            if sim.world.ranch.animals[&mother].carrying.is_none() {
                apply(&mut sim, ranch::RanchCmd::Pair { mother, father });
            }
        }
        if fresh {
            for (id, one) in &mut sim.world.ranch.animals {
                if let Some(litter) = &mut one.carrying {
                    litter.due = litter.due * u64::from(id.0) / u64::from(parents);
                }
            }
            fresh = false;
        }
        // To the next birth, or the next one grown.
        let animals = || sim.world.ranch.animals.iter();
        let due = animals().filter_map(|(_, a)| Some(a.carrying.as_ref()?.due));
        let grown = animals()
            .filter(|(id, _)| id.0 >= parents)
            .map(|(_, a)| a.grown);
        let full = animals().count() >= pens * ranch::places(content, &sim.world, 0);
        let next = if full {
            grown.min()
        } else {
            due.chain(grown).min()
        };
        let steps = next.unwrap_or(end).clamp(now + 1, end) - now;
        let steps = u32::try_from(steps).unwrap_or(1);
        let done = shuyi::core::TurnRules::apply(&mut sim, &rules::Command::Advance { steps });
        assert!(done.is_ok(), "{done:?}");
    }
    brings
}

fn apply(sim: &mut Sim, command: ranch::RanchCmd) {
    let done = shuyi::core::TurnRules::apply(sim, &rules::Command::Ranch(command));
    assert!(done.is_ok(), "{done:?}");
}

/// The rules bring what the numbers say: each week is in its kind's band, and
/// each day within a tenth of it.
#[test]
fn a_played_ranch_earns_what_its_numbers_say() {
    let content = content();
    let mut wrong = Vec::new();
    for species in penned(&content) {
        let id = &content.species.get(species).id;
        for (coat, least, most) in BANDS {
            let (level, share) = best_level(&content, species, coat);
            let days = played(&content, level, species, coat, 14);
            let job = work(level) * 24.0;
            let weeks = days.chunks(7).map(|w| w.iter().sum::<f64>() / job / 7.0);
            let weeks: Vec<f64> = weeks.collect();
            let days: Vec<f64> = days.iter().map(|day| day / job).collect();
            println!(
                "{id}, coat {coat}: {share:.2} by its numbers, weeks {weeks:.2?}, days {days:.2?}"
            );
            wrong.extend(
                weeks
                    .iter()
                    .filter_map(|&w| off(id, w, (coat, least, most))),
            );
            // A day has more births or fewer.
            let wide = (coat, least * 0.9, most * 1.1);
            wrong.extend(days.iter().filter_map(|&d| off(id, d, wide)));
        }
    }
    assert!(wrong.is_empty(), "set their `sale`: {wrong:#?}");
}
