//! The numbers on the Almanac's pages of shops, stations, animals and caskets are
//! those the rules go by, in the player's own world (ticket 0743).

use std::collections::BTreeSet;
use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::almanac::{Almanac, Entry, Index, Page};
use game::text::Text;
use rules::content::kinds::action::Input;
use rules::content::kinds::shop::Give;
use rules::ids::ProjectId;
use rules::projects::ProjectCmd;
use rules::shop::{self, ShopCmd};
use rules::{Coins, Command, Content, Mult, Pts, Ql, Sim, caskets, fires, ranch};
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn game() -> Ctx<Data> {
    done(game::game().ctx())
}

/// A world with every skill at 99, every dish written down and room for all.
fn skilled(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(99));
    let dishes = content.kitchen.hidden.iter().copied();
    sim.world.kitchen.learned.extend(dishes);
    sim.world.bank.slots = 5_000;
    done(sim.apply(&Command::Advance { steps: 0 }));
    sim
}

/// The pages of one world.
struct Book<'c> {
    ctx: &'c Ctx<Data>,
    almanac: Almanac,
}

impl Book<'_> {
    fn of(ctx: &Ctx<Data>) -> Book<'_> {
        let almanac = Almanac::of(&ctx.game.own);
        Book { ctx, almanac }
    }

    fn page(&self, sim: &Sim, entry: Entry) -> Page {
        let (text, fmt) = (Text::over(self.ctx, &sim.content.text), Fmt::of(self.ctx));
        there(self.almanac.page(sim, entry, &text, &fmt))
    }

    /// The text of `key` with `words` in it.
    fn text(&self, key: &str, words: &[(&str, &str)]) -> String {
        let text = Text::over(self.ctx, &self.ctx.game.own.text);
        let words: Vec<_> = words.iter().map(|(of, word)| (*of, word as _)).collect();
        text.ctx().text_with(key, &words)
    }

    /// The fact `label` of `page`: its words, and its money.
    fn fact(page: &Page, label: &str) -> Option<(String, Option<u64>)> {
        let fact = page.facts.iter().find(|fact| fact.label == label)?;
        Some((fact.value.clone(), fact.copper))
    }

    fn name(&self, project: ProjectId) -> String {
        let id = &self.ctx.game.own.projects.get(project).id;
        Text::over(self.ctx, &self.ctx.game.own.text).get(&format!("project.{id}"))
    }
}

/// The work on `page`.
fn work(page: &Page) -> BTreeSet<Entry> {
    let own = page.sections.iter().filter(|s| s.key == "almanac.work");
    own.flat_map(|s| s.rows.iter().map(|row| row.leads))
        .collect()
}

/// What a page asks for bank slots and lessons is what the next purchase takes, and
/// it says that the price grows, until nothing is left.
#[test]
fn a_price_that_grows_is_the_next_purchases() {
    let ctx = game();
    let (content, book) = (&ctx.game.own, Book::of(&ctx));
    let mut grown = 0;
    for (shop, def) in content.shops.iter() {
        for (offer, own) in (0u16..).zip(&def.offers) {
            if own.growth == Mult::ONE {
                continue;
            }
            grown += 1;
            let mut sim = skilled(content);
            sim.world.coins = Coins(u64::MAX / 2);
            let price = |sim: &Sim| {
                let page = book.page(sim, Entry::Shop(shop));
                let growth = Book::fact(&page, &book.text("almanac.growth", &[]));
                let asked = match &own.give {
                    Give::BankSlots(n) => {
                        let label = book.text("shop.bank_slots", &[("count", &n.to_string())]);
                        there(Book::fact(&page, &label)).1
                    }
                    Give::Lesson(skill) => {
                        let rows = page.sections.iter().flat_map(|s| &s.rows);
                        let mut own = rows.filter(|row| row.leads == Entry::Skill(*skill));
                        there(own.next()).pays
                    }
                    other => panic!("no page tells the price of {other:?}"),
                };
                assert!(growth.is_some() || asked.is_none(), "{}", def.id);
                asked
            };
            while shop::left(&sim.world, own, shop::bought(&sim.world, shop, offer, own)) != Some(0)
            {
                let (asked, had) = (there(price(&sim)), sim.world.coins.0);
                let count = 1;
                let buy = ShopCmd::Buy { shop, offer, count };
                done(sim.apply(&Command::Shop(buy)));
                assert_eq!(had - sim.world.coins.0, asked, "{} {offer}", def.id);
            }
            assert_eq!(price(&sim), None, "sold out: {} {offer}", def.id);
        }
    }
    assert!(grown > 1);
}

/// A better grade does all the work of the station under it, and one that takes work
/// over from another station has that.
#[test]
fn a_station_lists_the_work_done_there() {
    let ctx = game();
    let (content, book) = (&ctx.game.own, Book::of(&ctx));
    let mut taken_over = 0;
    for (project, def) in content.projects.iter() {
        let Some(station) = &def.station else {
            continue;
        };
        let mut sim = skilled(content);
        let own = work(&book.page(&sim, Entry::Project(project)));
        if project != station.of {
            let under = work(&book.page(&sim, Entry::Project(station.of)));
            assert!(own.is_superset(&under), "{}", def.id);
        }
        // Where the rules do each piece of work once this one stands.
        sim.world.projects.built.insert(project, Ql::MAX);
        for (action, a) in content.actions.iter().filter(|(_, a)| Index::is_work(a)) {
            let here = fires::at(content, &sim.world, a) == Some(station.of);
            taken_over += u32::from(here && a.station != Some(station.of));
            let listed = own.contains(&Entry::Recipe(action));
            assert!(listed || !here, "{} at {}", a.id, def.id);
            assert!(!listed || a.station.is_some(), "{} at {}", a.id, def.id);
        }
    }
    assert!(taken_over > 0 || !game::has_private_files());
    let forge = |id| there(content.projects.find(id)).0;
    let of = |id| work(&book.page(&skilled(content), Entry::Project(forge(id))));
    assert!(!of("forge").is_empty());
    assert_eq!(of("forge"), of("forge_2"));
}

/// How much faster a better forge says it is than the one under it is what its work
/// takes less, with logs and with the hottest fuel; and it says that it needs fuel.
#[test]
fn a_better_forge_says_how_much_faster_it_is() {
    let ctx = game();
    let (content, book) = (&ctx.game.own, Book::of(&ctx));
    let find = |id| there(content.projects.find(id)).0;
    let forge = find("forge");
    let fuels = content.items.names.ids();
    let fuels = fuels.filter_map(|i| Some((fires::fuel(content, i)?.0, i)));
    let hottest = there(fuels.max());
    let log = there(content.items.find("log_birch")).0;
    let logs = (there(fires::fuel(content, log)).0, log);
    let mut sim = skilled(content);
    for (item, _) in content.items.iter().filter(|(_, def)| def.stack) {
        sim.world.grant(content, item, 500, Ql::MAX);
    }
    // The longest work there: its steps are whole.
    let work = content.actions.iter();
    let work = work.filter(|(_, a)| a.station == Some(forge) && fires::asks(content, a));
    let work = work.filter_map(|(id, _)| Some((sim.plan(id, None).ok()?.steps, id)));
    let (steps, job) = there(work.max());
    assert!(steps > 500 || !game::has_private_files(), "{steps}");
    // The steps of a job, and what the fire makes it faster by.
    let rate = |sim: &Sim, (heat, fuel): (Mult, _)| {
        let mut sim = sim.clone();
        let station = forge;
        let fuel = Some(fuel);
        done(sim.apply(&Command::Project(ProjectCmd::Feed { station, fuel })));
        let hearth = there(fires::hearth(content, &sim.world, forge));
        let steps = done(sim.plan(job, None)).steps;
        (f64::from(steps), f64::from(heat.min(hearth).0))
    };
    let mut under = forge;
    for id in ["forge_2", "forge_3", "forge_4", "forge_5"] {
        // Some grades are in the private files.
        if !game::has_private_files() && content.projects.find(id).is_none() {
            break;
        }
        let better = find(id);
        let mut built = sim.clone();
        built
            .world
            .projects
            .built
            .insert(better, Ql(40 * Ql::SCALE));
        let page = book.page(&built, Entry::Project(better));
        let name = book.name(under);
        let labels = [
            book.text("almanac.faster_than", &[("name", &name)]),
            book.text("almanac.hottest", &[]),
        ];
        for (label, fuel) in labels.iter().zip([logs, hottest]) {
            let (told, _) = there(Book::fact(&page, label));
            let ((slow, fire), (quick, _)) = (rate(&sim, fuel), rate(&built, fuel));
            // Shares add up: a job takes 1 / (1 + all of them).
            let own = if under == forge {
                fire
            } else {
                let ql = there(sim.world.projects.built.get(&under));
                let station = there(content.projects.get(under).station.as_ref());
                f64::from(game::pages::homestead::faster_at(station, *ql, fuel.0).0)
            };
            let share = slow / quick * (10_000.0 + own) - 10_000.0 - own;
            let told: f64 = done(told.trim_end_matches('%').parse());
            assert!(
                (share / 100.0 - told).abs() < 0.15,
                "{id} {label}: {share} {told}"
            );
        }
        let fuel = page.left.iter().flat_map(|s| &s.rows);
        let fuel = fuel.filter(|row| matches!(row.leads, Entry::Kind(_)));
        let burnt = book.text("almanac.role.fuel", &[]);
        assert_eq!(fuel.filter(|row| row.note == burnt).count(), 1, "{id}");
        (sim, under) = (built, better);
    }
}

/// An animal's price is what the ranch asks now, dearer for each bought before.
#[test]
fn an_animals_price_is_the_next_ones() {
    let ctx = game();
    let (content, book) = (&ctx.game.own, Book::of(&ctx));
    for (species, def) in content.species.iter().filter(|(_, def)| def.sold) {
        for before in [0, 1, 7, 100] {
            let mut sim = skilled(content);
            sim.world.ranch.bought.insert(species, before);
            let page = book.page(&sim, Entry::Animal(species));
            let told: Vec<u64> = page.facts.iter().filter_map(|f| f.copper).collect();
            let now = [true, false].map(|f| ranch::price(content, &sim.world, species, f).0);
            assert_eq!(told, now, "{} after {before}", def.id);
        }
    }
}

/// The least and the most money a casket's page tells are those of many opened.
#[test]
fn a_caskets_money_is_what_the_rules_pay() {
    let ctx = game();
    let (content, book) = (&ctx.game.own, Book::of(&ctx));
    let sim = skilled(content);
    for (casket, def) in content.caskets.iter() {
        let page = book.page(&sim, Entry::Casket(casket));
        let told = ["almanac.least_money", "almanac.most_money"];
        let told = told.map(|key| Book::fact(&page, &book.text(key, &[])).and_then(|f| f.1));
        let paid = (0..=u32::MAX).step_by(50_021);
        let paid = paid.map(|x| caskets::money(x, def.coins).0);
        let (least, most) = paid.fold((u64::MAX, 0), |(l, m), n| (l.min(n), m.max(n)));
        let paid = if most == 0 {
            [None; 2]
        } else {
            [Some(least), Some(most)]
        };
        assert_eq!(told, paid, "{}", def.id);
    }
}

/// The page of gathering that bait speeds up tells how long it takes with some and
/// without, the same whether the player has any, and as long as a start takes.
#[test]
fn a_water_that_takes_bait_tells_both_its_times() {
    let ctx = game();
    let (content, book) = (&ctx.game.own, Book::of(&ctx));
    let fmt = Fmt::of(&ctx);
    let bait = |input: &Input| {
        let Input::Tag { tag, .. } = input else {
            return None;
        };
        let mut items = content.items.iter();
        items.find(|(_, def)| def.tags.contains(tag)).map(|i| i.0)
    };
    let mut waters = 0;
    for (action, def) in content.actions.iter().filter(|(_, d)| d.without.is_some()) {
        waters += 1;
        let without = skilled(content);
        let mut with = without.clone();
        let item = there(def.inputs.first().and_then(bait));
        with.world.grant(content, item, 50, Ql(20 * Ql::SCALE));
        let mut long = Vec::new();
        for (key, sim) in [
            ("almanac.time_with", &with),
            ("almanac.time_without", &without),
        ] {
            let plan = done(sim.plan(action, None));
            assert_eq!(plan.without, key == "almanac.time_without", "{}", def.id);
            let label = book.text(key, &[("what", "bait")]);
            for shown in [&with, &without] {
                let page = book.page(shown, Entry::Recipe(action));
                let told = there(Book::fact(&page, &label)).0;
                assert_eq!(told, fmt.brief_steps(plan.steps.into()), "{}", def.id);
                let one = book.text("almanac.time", &[]);
                assert_eq!(Book::fact(&page, &one), None, "{}", def.id);
            }
            long.push(plan.steps);
        }
        assert!(long[0] < long[1], "{}: {long:?}", def.id);
    }
    assert!(waters == 5 || !game::has_private_files(), "{waters}");
}
