//! What the Almanac says of Rare things (ticket 0786): the materials that make one for
//! certain, the trails, and the page of all the ways. On the public files there are none.

use game::Data;
use game::fmt::Fmt;
use game::pages::almanac::{Almanac, Entry, Page, Row, Section};
use game::text::Text;
use rules::content::kinds::action::ActionDef;
use rules::rarity::sure;
use rules::{ActionId, Content, ItemId, Pts, Sim, veins};
use shuyi::prelude::Ctx;

#[path = "almanac/worlds.rs"]
mod worlds;

use worlds::{fresh, game, learned};

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn page(ctx: &Ctx<Data>, sim: &Sim, entry: Entry) -> Page {
    let (text, fmt) = (Text::over(ctx, &sim.content.text), Fmt::of(ctx));
    there(Almanac::of(&sim.content).page(sim, entry, &text, &fmt))
}

fn list<'p>(page: &'p Page, key: &str) -> &'p Section {
    let mut all = page.left.iter().chain(&page.sections);
    there(all.find(|section| section.key == key))
}

/// What `section` says of `entry`.
fn row(section: &Section, entry: Entry) -> &Row {
    there(section.rows.iter().find(|row| row.leads == entry))
}

/// The facts of `page`: each label and what it says.
fn facts(page: &Page) -> Vec<(&str, &str)> {
    let all = page.facts.iter();
    all.map(|fact| (&*fact.label, &*fact.value)).collect()
}

/// The materials that make a Rare thing for certain.
fn sures(content: &Content) -> Vec<ItemId> {
    let all = content.items.names.ids();
    all.filter(|item| sure::is_sure(content, *item)).collect()
}

fn work(content: &Content, of: impl Fn(&ActionDef) -> bool) -> Vec<ActionId> {
    let all = content.actions.iter().filter(|(_, def)| of(def));
    all.map(|(id, _)| id).collect()
}

#[test]
fn a_sure_material_tells_its_odds_what_it_replaces_and_its_recipes() {
    let ctx = game();
    let content = &ctx.game.own;
    let sim = learned(content);
    for item in sures(content) {
        let own = page(&ctx, &sim, Entry::Item(item));
        let odds = "Rare 96.6%, Masterwork 3.1%, Fabled 0.3%";
        assert_eq!(facts(&own), [("Odds", odds)]);
        for replaced in &list(&own, "almanac.replaces").rows {
            assert_eq!(replaced.amount, "1 ×", "{}", own.name);
        }
        // Each thing a recipe makes of it, and nothing else.
        let takes = work(content, |def| {
            let mut inputs = def.inputs.iter();
            inputs.any(|i| sure::stands_for(content, item, i)) && sure::makes_one(content, def)
        });
        let made = takes
            .iter()
            .map(|a| content.actions.get(*a).outputs[0].item);
        let mut made: Vec<Entry> = made.map(Entry::Item).collect();
        made.sort_unstable();
        made.dedup();
        let into = list(&own, "almanac.sure_into").rows.iter();
        let mut into: Vec<Entry> = into.map(|row| row.leads).collect();
        into.sort_unstable();
        assert_ne!(made, []);
        assert_eq!(into, made, "{}", own.name);
        assert_ne!(list(&own, "almanac.sources").rows.len(), 0);
    }
}

#[test]
fn a_pure_lump_has_the_chance_at_the_players_own_level() {
    let ctx = game();
    let content = &ctx.game.own;
    let Some(lump) = content.tuning.seams.item else {
        return;
    };
    let mut sim = fresh(content);
    let fmt = Fmt::of(&ctx);
    let searches = work(content, |def| {
        def.seeks
            .is_some_and(|mine| veins::has_seams(content, mine))
    });
    assert_ne!(searches, []);
    let look = |sim: &Sim| {
        let own = page(&ctx, sim, Entry::Item(lump));
        let sources = list(&own, "almanac.sources");
        assert_eq!(sources.rows.len(), searches.len());
        let of = searches.iter().map(|&search| {
            let from = row(sources, Entry::Recipe(search));
            // The page of the search says the same.
            let other = page(&ctx, sim, Entry::Recipe(search));
            let there = row(list(&other, "almanac.gives"), Entry::Item(lump));
            assert_eq!((&there.amount, &there.locked), (&from.amount, &from.locked));
            (from.amount.clone(), from.locked.clone())
        });
        of.collect::<Vec<_>>()
    };
    let chances = |of: &dyn Fn(ActionId) -> rules::units::Chance, locked: &str| {
        let all = searches.iter().map(|&search| {
            let mine = there(content.actions.get(search).seeks);
            (fmt.chance(of(mine).0), locked.to_owned())
        });
        all.collect::<Vec<_>>()
    };
    // Below the level it is the chance at the level, with a padlock.
    let first = |mine| veins::first_seam(content, mine);
    let needs = format!("Needs Prospecting {}", content.tuning.seams.from);
    let below = look(&sim);
    assert_eq!(below, chances(&first, &needs));
    sim.world.skills.fill(Pts::points(99));
    let now = look(&sim);
    let own = |mine| there(veins::seam_odds(content, &sim.world, mine));
    assert_eq!(now, chances(&own, ""));
    let same = now.iter().zip(&below).all(|(now, below)| now.0 == below.0);
    assert!(!same, "{now:?}");
}

#[test]
fn a_clear_heartwood_says_how_its_tree_is_tended_and_waits_for_92() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut sim = fresh(content);
    let fmt = Fmt::of(&ctx);
    for (id, def) in content.actions.iter() {
        let Some((item, chance)) = rules::grove::clear_odds(content, id) else {
            continue;
        };
        let own = page(&ctx, &sim, Entry::Item(item));
        let from = row(list(&own, "almanac.sources"), Entry::Recipe(id));
        assert_eq!(from.amount, fmt.chance(chance.0));
        assert_eq!(from.note, "ancient tree tended 4 times");
        // A padlock below the level, on its page, its tree's and that of the ways.
        for (level, locked) in [(91, "Needs Forestry 92"), (92, "")] {
            sim.world.skills[usize::from(def.skill.0)] = Pts::points(level);
            let own = page(&ctx, &sim, Entry::Item(item));
            let from = row(list(&own, "almanac.sources"), Entry::Recipe(id));
            let tree = page(&ctx, &sim, Entry::Recipe(id));
            let gives = row(list(&tree, "almanac.gives"), Entry::Item(item));
            let ways = page(&ctx, &sim, Entry::Rare);
            let way = row(list(&ways, "almanac.sources"), Entry::Item(item));
            let all = [&from.locked, &gives.locked, &way.locked];
            assert_eq!(all, [locked; 3], "at {level}");
        }
    }
}

#[test]
fn a_trail_tells_its_level_its_signs_its_hide_and_its_finds() {
    let ctx = game();
    let content = &ctx.game.own;
    let sim = fresh(content);
    for trail in work(content, |def| def.trail.is_some()) {
        let def = content.actions.get(trail);
        let (signs, hide, count) = there(def.trail);
        let own = page(&ctx, &sim, Entry::Recipe(trail));
        let gives = list(&own, "almanac.gives");
        let end = &gives.rows[0];
        assert_eq!(end.leads, Entry::Item(hide));
        let amount = match count {
            1 => format!("{signs} signs"),
            n => format!("{n} per {signs} signs"),
        };
        assert_eq!(end.amount, amount);
        let best = there(def.source_cap).0 / rules::Ql::SCALE;
        assert_eq!(end.note, format!("quality up to {best}"));
        assert!(gives.rows.len() > 1);
        assert!(gives.rows[1..].iter().all(|find| find.amount.contains('%')));
        let skill = row(list(&own, "almanac.requirements"), Entry::Skill(def.skill));
        let asked = def.requires.iter().find_map(|req| match req {
            rules::content::kinds::action::Req::Skill(_, level) => Some(level.whole()),
            _ => None,
        });
        assert_eq!(skill.amount, asked.map_or_default(|n| format!("Level {n}")));
        let there = page(&ctx, &sim, Entry::Item(hide));
        let from = row(list(&there, "almanac.sources"), Entry::Recipe(trail));
        assert_eq!((&from.amount, &from.note), (&end.amount, &end.note));
    }
}

#[test]
fn a_prime_hide_has_a_padlock_until_its_trail_opens() {
    let ctx = game();
    let content = &ctx.game.own;
    let mut sim = fresh(content);
    let Some((hide, _)) = content.items.find("prime_hide") else {
        return;
    };
    let ends = |def: &ActionDef| def.trail.is_some_and(|(_, item, _)| item == hide);
    let trails = work(content, ends);
    assert_eq!(trails.len(), 1, "one trail ends in it");
    let look = |sim: &Sim| {
        let way = page(&ctx, sim, Entry::Rare);
        let way = row(list(&way, "almanac.sources"), Entry::Item(hide));
        let own = page(&ctx, sim, Entry::Item(hide));
        let own = row(list(&own, "almanac.sources"), Entry::Recipe(trails[0]));
        [way.locked.clone(), own.locked.clone()]
    };
    assert_eq!(look(&sim), ["Needs Tracking 92"; 2]);
    sim.world.skills.fill(Pts::points(92));
    assert_eq!(look(&sim), [""; 2]);
}

#[test]
fn one_page_has_every_way_to_a_rare_thing() {
    let ctx = game();
    let content = &ctx.game.own;
    let sim = fresh(content);
    let own = page(&ctx, &sim, Entry::Rare);
    assert_eq!(
        facts(&own),
        [
            ("Chance With Rare Material", "Up to 20%"),
            ("Chance With Rare Part", "Up to 80%"),
            ("Chance With Rare Tool Head", "100%")
        ]
    );
    let ways = &list(&own, "almanac.sources").rows;
    assert_eq!(ways[0].name, "Lucky moment");
    assert!(ways[0].note.starts_with("About every "), "{}", ways[0].note);
    let sure = sures(content);
    for item in &sure {
        let way = row(list(&own, "almanac.sources"), Entry::Item(*item));
        assert_eq!(way.note, "Always Rare or better");
    }
    let wishbone = content.items.find("wishbone").map(|(id, _)| id);
    if let Some(bone) = wishbone {
        let way = row(list(&own, "almanac.sources"), Entry::Item(bone));
        assert_eq!(way.note, "One rarity higher, up to Masterwork");
    }
    let bones = usize::from(wishbone.is_some());
    assert_eq!(ways.len(), 1 + sure.len() + bones);
    // Each leads somewhere, and from there back.
    for way in ways {
        let there = page(&ctx, &sim, way.leads);
        row(list(&there, "almanac.systems"), Entry::Rare);
    }
    // A search finds it, and a click on it opens it.
    let text = Text::over(&ctx, &content.text);
    let found = Almanac::of(content).search(&sim, "rare items", 5, &text);
    assert!(found.iter().any(|row| row.leads == Entry::Rare));
    assert_eq!(Entry::from_hit(Entry::Rare.hit(2)), Some(Entry::Rare));
}
