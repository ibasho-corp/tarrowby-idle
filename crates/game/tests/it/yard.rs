//! The homestead's yard (tickets 0625 and 0626): everything the content lets
//! be built has a picture in it and can be clicked there, what is built stands
//! at once, and a click picks it.

use std::collections::{BTreeMap, BTreeSet};

use game::pages::homestead::HomesteadView;
use game::pages::yard::{BED, Heat, RISES, YardThing};
use game::shell::intent::ModalOpen;
use game::shell::{Shell, cheats};
use game::skin::yard::YardArt;
use game::skin::{self, widget};
use game::view::PageView;
use rules::content::kinds::action::ActionKind;
use rules::home::{CHEST, CHESTS};
use rules::projects::Progress;
use rules::{Content, Pts, Ql, Sim};
use shuyi::assets::format::{AssetPath, DecodeCx, Formats};
use shuyi::assets::image::{Image, Picture};

use crate::{H, click_hit, in_the_world};

/// What can be built or owned at home and has no picture in the yard on
/// purpose, each with why. Empty: all of it has one.
const NOT_THERE: [(&str, &str); 0] = [];

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn shell(h: &H) -> &Shell {
    there(h.screen::<Shell>())
}

fn sim(h: &mut H) -> &mut Sim {
    &mut there(h.screen_mut::<Shell>()).session_mut().sim
}

fn view(h: &H) -> HomesteadView {
    match &shell(h).view().page {
        PageView::Homestead(view) => view.clone(),
        other => panic!("no homestead: {other:?}"),
    }
}

/// The game on the Homestead page after `cheats`.
fn yard(all: &[&str]) -> H {
    let mut h = in_the_world();
    let session = there(h.screen_mut::<Shell>()).session_mut();
    for id in all {
        cheats::run(session, id);
    }
    h.steps(2);
    h.show_debug("click_sidebar_homestead");
    h.steps(2);
    h
}

/// What of `name`'s station or item stands in the yard.
fn thing(h: &H, of: &str) -> Option<YardThing> {
    let all = view(h).yard.things;
    all.into_iter().find(|t| t.of == of)
}

/// The yard's pictures; none without the private files.
fn art(h: &H) -> Option<YardArt> {
    let skin = skin::of(&h.ctx().game);
    skin.art().and_then(|art| art.yard()).cloned()
}

/// Every project of `content` that can stand: given, or some work builds it.
fn projects(content: &Content) -> Vec<String> {
    let built = content.actions.iter().filter_map(|(_, def)| def.project);
    let given = content.tuning.start.stations.iter().copied();
    let all: BTreeSet<_> = built.chain(given).collect();
    let id = |p| content.projects.get(p).id.clone();
    all.into_iter().map(id).collect()
}

/// Whatever is added to the content, a grade, a boat, a chair, a pen: without a
/// picture in the yard this fails and names it.
#[test]
fn everything_that_can_be_built_stands_in_the_yard() {
    let h = in_the_world();
    let Some(art) = art(&h) else {
        return;
    };
    let content = shell(&h).session().sim.content.clone();
    let mut needs: Vec<String> = projects(&content);
    // Whatever is built has a scaffold.
    for (_, def) in content.actions.iter() {
        let Some(p) = def.project.filter(|_| def.kind == ActionKind::Build) else {
            continue;
        };
        let project = content.projects.get(p);
        let of = project.station.as_ref().map_or(p, |s| s.of);
        needs.push(format!("{}.scaffold", content.projects.get(of).id));
    }
    // What helps at home.
    let bed = content.tags.get(BED);
    let at_home = content
        .items
        .iter()
        .filter(|(_, def)| def.home.is_some() || bed.is_some_and(|bed| def.tags.contains(&bed)));
    needs.extend(at_home.map(|(_, def)| def.id.clone()));
    // The plots and the pens there can be.
    let farm = &content.tuning.farm;
    for (kind, ground) in [("field", &farm.fields), ("bed_plot", &farm.beds)] {
        for n in 0..usize::from(ground.start) + ground.more.len() {
            needs.extend(["bare", "grown", "ripe"].map(|look| format!("{kind}.{n}.{look}")));
        }
    }
    for (_, def) in content.items.iter() {
        // As many as count at once: eight chests.
        if def.home.as_ref().is_some_and(|home| home.spot == CHEST) {
            needs.extend((1..CHESTS).map(|n| format!("{}.{n}", def.id)));
        }
    }
    for size in 1..=content.tuning.ranch.pens.len() {
        needs.push(format!("pens.{size}"));
        needs.push(format!("pens.{size}.front"));
    }
    let named = |id: &str| NOT_THERE.iter().any(|(own, _)| *own == id);
    let missing: Vec<&String> = needs
        .iter()
        .filter(|id| art.thing(id).is_none() && !named(id))
        .collect();
    assert!(missing.is_empty(), "no picture in the yard: {missing:?}");

    // Each grade has a look of its own, wherever it is on the sheet.
    let game = &h.ctx().game;
    let mut looks = BTreeMap::new();
    for id in projects(&content) {
        let picture = there(art.thing(&id)).picture;
        let path = picture.image.path();
        let sheet = there(game.bundle.bytes(path));
        let sheet = Formats::standard().decode(&AssetPath::new(path), &sheet, &DecodeCx::new());
        let sheet = sheet.unwrap_or_else(|e| panic!("{path}: {e:?}"));
        let same = looks.insert(pixels(&sheet, picture), id.clone());
        assert_eq!(same, None, "{id} looks like another");
    }
    // Who walks there: every pet, and every kind and coat of animal.
    for pet in content.pets.values() {
        assert_eq!(art.moves(&format!("pet.{}", pet.id)).len(), 2, "{}", pet.id);
    }
    for (_, kind) in content.species.iter() {
        let own = art.moves(&format!("animal.{}.0", kind.id));
        assert!(!own.is_empty(), "{}", kind.id);
    }
    // What burns has a fire to show, and embers while it waits.
    for (id, def) in content.projects.iter() {
        let hearth = def.station.as_ref().is_some_and(|s| s.heat.0 > 0);
        let burns = art.thing(&def.id).filter(|_| hearth);
        let Some(stand) = burns else { continue };
        let (kind, ..) = there(stand.fire.clone());
        for name in ["fire", "embers"] {
            let of = art.moves(&format!("{name}.{kind}")).len();
            assert!(of > 1, "{} {name} {id:?}", def.id);
        }
    }
}

/// With all of it built at once, each thing still has a place the pointer finds
/// it at: nothing stands wholly behind another.
#[test]
fn everything_in_a_full_yard_can_be_pointed_at() {
    let h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD_ALL]);
    if art(&h).is_none() {
        return;
    }
    let things = view(&h).yard.things;
    let hits = h.game().buffer().hits().to_vec();
    let own = |n: usize| {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let hit = hits
            .iter()
            .find(|h| h.widget == widget::YARD && h.item == n);
        let hit = *hit.unwrap_or_else(|| panic!("{} is not there", things[n as usize].of));
        let r = hit.rect;
        let points = (r.y..r.y + r.h).step_by(2).flat_map(|y| {
            let row = (r.x..r.x + r.w).step_by(2);
            row.map(move |x| (x, y))
        });
        let top = points.filter(|&(x, y)| {
            let on = hits.iter().rev().find(|h| h.rect.contains(x, y));
            on.is_some_and(|h| (h.widget, h.item) == (widget::YARD, n))
        });
        top.count()
    };
    for (n, thing) in things.iter().enumerate() {
        assert!(own(n) >= 12, "{}: {} dots of it show", thing.of, own(n));
    }
}

/// All that can stand in the yard, by its place: of each row one stands at a
/// time, the best last.
fn places(content: &Content, art: &YardArt) -> Vec<Vec<String>> {
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in projects(content) {
        let (project, def) = there(content.projects.find(&id));
        let of = def.station.as_ref().map_or(project, |s| s.of);
        let of = content.projects.get(of).id.clone();
        let own = all.entry(of.clone()).or_insert_with(|| {
            let scaffold = format!("{of}.scaffold");
            let there_is = art.thing(&scaffold).is_some();
            there_is.then_some(scaffold).into_iter().collect()
        });
        own.push(id);
    }
    // One made takes the place of the one given: an anvil.
    let bed = content.tags.get(BED);
    let mut goods: Vec<_> = content.items.iter().map(|(_, def)| def).collect();
    goods.sort_by_key(|def| def.value);
    for def in goods {
        let id = def.id.clone();
        match &def.home {
            Some(home) => all.entry(home.spot.clone()).or_default().push(id),
            None if bed.is_some_and(|bed| def.tags.contains(&bed)) => {
                all.entry(BED.to_owned()).or_default().push(id);
            }
            None => {}
        }
    }
    let chests = all.get(CHEST).cloned().unwrap_or_default();
    for n in 1..CHESTS {
        let row = chests.iter().map(|id| format!("{id}.{n}")).collect();
        all.insert(format!("{CHEST}.{n}"), row);
    }
    let farm = &content.tuning.farm;
    for (kind, ground) in [("field", &farm.fields), ("bed_plot", &farm.beds)] {
        for n in 0..usize::from(ground.start) + ground.more.len() {
            all.insert(format!("{kind}.{n}"), vec![format!("{kind}.{n}.ripe")]);
        }
    }
    let pens = content.tuning.ranch.pens.len();
    for part in ["", ".mid", ".front"] {
        let name = format!("pens.{pens}{part}");
        if art.thing(&name).is_some() {
            all.insert(format!("pens{part}"), vec![name]);
        }
    }
    all.into_values().filter(|row| !row.is_empty()).collect()
}

/// With all of it built, at least half of each thing is in sight, of whichever
/// grade it and all the others are, a scaffold among them too: no hearth
/// before the bed. It reads the pictures themselves, so one that is drawn
/// larger or put elsewhere is measured as it is.
#[test]
fn half_of_each_thing_is_in_sight_in_a_full_yard() {
    let mut h = in_the_world();
    let Some(art) = art(&h) else {
        return;
    };
    let content = sim(&mut h).content.clone();
    let places = places(&content, &art);
    let game = &h.ctx().game;
    let mut sheets: BTreeMap<String, Image> = BTreeMap::new();
    // Where each thing is painted, on the land.
    let mut dots: BTreeMap<String, Vec<(i32, i32)>> = BTreeMap::new();
    let front = "house.front".to_owned();
    for name in places.iter().flatten().chain([&front]) {
        let stand = there(art.thing(name));
        let path = stand.picture.image.path();
        let sheet = sheets.entry(path.to_owned()).or_insert_with(|| {
            let bytes = there(game.bundle.bytes(path));
            let read = Formats::standard().decode(&AssetPath::new(path), &bytes, &DecodeCx::new());
            read.unwrap_or_else(|e| panic!("{path}: {e:?}"))
        });
        let r = stand.picture.rect;
        let all = (0..r.h).flat_map(|y| (0..r.w).map(move |x| (x, y)));
        let seen = all.filter(|&(x, y)| {
            let dot = sheet.pixel(r.x + x, r.y + y);
            dot.is_some_and(|[.., a]| a > 127)
        });
        let far = |n: u32| i32::try_from(n).unwrap_or(0);
        let on_land = seen.map(|(x, y)| (stand.to.0 + far(x), stand.to.1 + far(y)));
        dots.insert(name.clone(), on_land.collect());
    }
    // How much of each shows with these built, in hundredths.
    let shown = |mut all: Vec<&String>| -> Vec<(String, usize)> {
        all.sort_by_key(|name| there(art.thing(name)).foot);
        let mut top: BTreeMap<(i32, i32), usize> = BTreeMap::new();
        for (n, name) in all.iter().enumerate() {
            top.extend(dots[*name].iter().map(|&dot| (dot, n)));
        }
        let mut count = vec![0; all.len()];
        for &n in top.values() {
            count[n] += 1;
        }
        let rows = all.iter().zip(count);
        let share = |(name, n): (&&String, usize)| ((*name).clone(), n * 100 / dots[*name].len());
        rows.map(share).collect()
    };
    let mut hidden: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (at, row) in places.iter().enumerate() {
        for one in row {
            let best = places.iter().enumerate().filter(|(n, _)| *n != at);
            let best = best.filter_map(|(_, row)| row.last());
            for (name, share) in shown(best.chain([one, &front]).collect()) {
                if share < 50 && hidden.get(&name).is_none_or(|(least, _)| share < *least) {
                    hidden.insert(name, (share, one.clone()));
                }
            }
        }
    }
    assert!(hidden.is_empty(), "less than half shows, with: {hidden:#?}");
}

/// A yard shows what stands and what is begun, and nothing else: whatever could
/// be built next, at any level, its place is plain ground.
#[test]
fn nothing_shows_in_the_yard_before_it_is_begun() {
    for level in [1, 50, 100] {
        let mut h = yard(&[cheats::HOMESTEAD_NEW]);
        for pts in &mut sim(&mut h).world.skills {
            *pts = Pts((level * 1_000_000).max(pts.0));
        }
        h.steps(2);
        let content = shell(&h).session().sim.content.clone();
        let given = content.tuning.start.stations.iter();
        let given: BTreeSet<_> = given.map(|&p| content.projects.get(p).id.clone()).collect();
        let all = view(&h).yard.things;
        let stand: BTreeSet<_> = all.iter().map(|t| t.picture.clone()).collect();
        assert_eq!(stand, given);
        assert!(all.iter().all(|t| t.next.is_none()), "{all:?}");
        assert!(all.iter().all(|t| t.age.is_none()), "all of it was there");
        let hits = h.game().buffer().hits();
        let hits: BTreeSet<_> = hits
            .iter()
            .filter(|h| h.widget == widget::YARD)
            .map(|h| h.item)
            .collect();
        assert_eq!(hits.len(), given.len(), "something else can be clicked");
    }
}

/// Everything the page can build: once it is built its picture is in the yard,
/// new for a moment, and then at rest.
#[test]
fn what_is_built_shows_at_once() {
    let mut h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD_NEW]);
    let content = shell(&h).session().sim.content.clone();
    let mut todo: Vec<_> = content.projects.iter().collect();
    todo.retain(|(_, def)| !def.parts.is_empty());
    todo.sort_by_key(|(id, def)| (def.station.as_ref().map_or(0, |s| s.grade), *id));
    assert_ne!(todo.len(), 0);
    for (id, def) in todo {
        let of = def.station.as_ref().map_or(id, |s| s.of);
        let of = content.projects.get(of).id.clone();
        let half = Progress {
            done: def.pieces() / 2,
            ql_sum: 0,
        };
        sim(&mut h).world.projects.going.insert(id, half);
        h.steps(2);
        let begun = there(thing(&h, &of));
        let next = there(begun.next);
        assert_eq!(next.0, def.id);
        assert_eq!(next.1, (half.done, def.pieces()));
        let nth = view(&h).yard.things.iter().position(|t| t.of == of);
        let nth = nth.and_then(|n| u32::try_from(n).ok());
        let hits = h.game().buffer().hits();
        let own = |h: &&shuyi::ui::frame::Hit| h.widget == widget::YARD && Some(h.item) == nth;
        assert!(
            hits.iter().any(|h| own(&h)),
            "{} can't be pointed at",
            def.id
        );
        let projects = &mut sim(&mut h).world.projects;
        projects.going.remove(&id);
        projects.built.insert(id, Ql(30 * Ql::SCALE));
        h.steps(2);
        let up = there(thing(&h, &of));
        assert_eq!(up.picture, def.id);
        assert!(up.age.is_some(), "{} doesn't come up", def.id);
    }
    h.steps(u32::try_from(RISES).unwrap_or(0) + 10);
    assert!(view(&h).yard.things.iter().all(|t| t.age.is_none()));
}

/// Built while the player looks elsewhere, it comes up when the page is opened.
#[test]
fn what_was_built_out_of_sight_comes_up_when_the_page_is_opened() {
    let mut h = yard(&[cheats::HOMESTEAD_NEW]);
    h.show_debug("click_sidebar_bank");
    h.steps(2);
    let world = sim(&mut h);
    let content = world.content.clone();
    let first = content.projects.iter().find(|(_, d)| !d.parts.is_empty());
    let (id, def) = there(first);
    world.world.projects.built.insert(id, Ql(1));
    h.steps(200);
    h.show_debug("click_sidebar_homestead");
    h.steps(2);
    let all = view(&h).yard.things;
    let up = there(all.iter().find(|t| t.picture == def.id));
    assert!(up.age.is_some_and(|age| age < 10), "{up:?}");
}

#[test]
fn a_click_in_the_yard_picks_its_tray_and_brings_it_in_sight() {
    let mut h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD]);
    let all = view(&h).yard.things;
    let trays = view(&h).trays;
    for (n, thing) in all.iter().enumerate() {
        let Some(row) = trays.iter().position(|t| t.id == thing.of) else {
            continue;
        };
        click_hit(&mut h, widget::YARD, u32::try_from(n).unwrap_or(0));
        assert!(view(&h).trays[row].selected, "{}", thing.of);
        let seen = shell(&h).view().scroll;
        let (first, shown) = (usize::from(seen.first), usize::from(seen.shown));
        assert!((first..first + shown).contains(&row), "{}", thing.of);
    }
}

#[test]
fn the_pens_and_a_plot_lead_to_their_pages() {
    let h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD_ALL]);
    let all = view(&h).yard.things;
    if !all.iter().any(|t| t.of.starts_with("pens")) {
        return;
    }
    for kind in ["pens", "field"] {
        let mut h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD_ALL]);
        let n = there(all.iter().position(|t| t.of.starts_with(kind)));
        click_hit(&mut h, widget::YARD, u32::try_from(n).unwrap_or(0));
        assert_ne!(shell(&h).view().header.page, "homestead", "{kind}");
    }
}

#[test]
fn a_fire_shows_when_it_is_laid_and_when_it_burns() {
    let mut h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD]);
    let heat = |h: &H, of: &str| there(thing(h, of)).heat;
    assert_eq!(heat(&h, "forge"), Heat::Cold);
    click_hit(&mut h, widget::RECIPE, 1);
    click_hit(
        &mut h,
        widget::HOMESTEAD,
        game::pages::homestead::item::FUEL + 1,
    );
    assert_eq!(heat(&h, "forge"), Heat::Laid);
    cheats::run(
        there(h.screen_mut::<Shell>()).session_mut(),
        cheats::HOMESTEAD_LIT,
    );
    h.steps(2);
    assert_eq!(heat(&h, "forge"), Heat::Lit);
    let yard = there(thing(&h, "charcoal_yard"));
    assert!(yard.busy && yard.heat == Heat::Lit, "{yard:?}");
}

/// The best of each spot stands in the house, the better taking the plainer's
/// place, and what holds things too.
#[test]
fn the_best_thing_of_each_spot_stands_at_home() {
    let mut h = yard(&[cheats::HOMESTEAD_NEW]);
    let world = sim(&mut h);
    let content = world.content.clone();
    let mut spots: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for (id, def) in content.items.iter() {
        if let Some(home) = &def.home {
            spots.entry(home.spot.clone()).or_default().push(id);
        }
    }
    world.world.bank.slots = 500;
    for item in spots.values().flatten() {
        world.world.grant(&content, *item, 1, Ql(50 * Ql::SCALE));
    }
    h.steps(2);
    let all = view(&h).yard.things;
    let shown = |item| all.iter().any(|t| t.of == content.items.get(item).id);
    for (spot, items) in &spots {
        let count = items.iter().filter(|&&item| shown(item)).count();
        // Of chests eight count, of all else the best alone.
        let most = if spot == CHEST { CHESTS } else { 1 };
        assert_eq!(count, items.len().min(most), "{spot}");
    }
}

/// The pixels of `picture`, whatever its place on its sheet.
fn pixels(sheet: &Image, picture: Picture) -> Vec<[u8; 4]> {
    let r = picture.rect;
    let (left, top) = (r.x, r.y);
    let (w, h) = (r.w, r.h);
    let rows = (top..top + h).flat_map(|y| (left..left + w).map(move |x| (x, y)));
    rows.filter_map(|(x, y)| sheet.pixel(x, y)).collect()
}

/// Every pen that can be laid out and every chest that counts shows as it is
/// built, and not the first of them alone.
#[test]
fn one_more_of_a_kind_changes_the_yard() {
    let mut h = yard(&[cheats::HOMESTEAD_NEW]);
    let Some(art) = art(&h) else {
        return;
    };
    let content = sim(&mut h).content.clone();
    let all = |h: &H| -> Vec<YardThing> { view(h).yard.things };
    let mut looks = BTreeSet::new();
    for n in 1..=content.tuning.ranch.pens.len() {
        sim(&mut h)
            .world
            .ranch
            .pens
            .push(rules::ranch::Pen::default());
        h.steps(2);
        let pens = there(all(&h).into_iter().find(|t| t.of.starts_with("pens")));
        assert!(art.thing(&pens.picture).is_some(), "no picture of {n} pens");
        assert!(pens.age.is_some(), "pen {n} doesn't come up");
        assert!(looks.insert(pens.picture), "pen {n} changes nothing");
    }
    let chest = |def: &rules::content::kinds::item::ItemDef| {
        def.home.as_ref().is_some_and(|home| home.spot == CHEST)
    };
    let (item, _) = there(content.items.iter().find(|(_, def)| chest(def)));
    for n in 1..=CHESTS {
        let world = &mut sim(&mut h).world;
        world.grant(&content, item, 1, Ql(50 * Ql::SCALE));
        h.steps(2);
        let own = content.items.get(item).id.clone();
        let shown = all(&h).into_iter().filter(|t| t.of == own);
        let shown: BTreeSet<_> = shown.map(|t| t.picture).collect();
        assert_eq!(shown.len(), n, "{shown:?}");
        for picture in &shown {
            assert!(art.thing(picture).is_some(), "{picture} has no picture");
        }
    }
}

/// A rooster is no hen and a lamb no ewe: whoever stands in the yard has the
/// picture of its own sex and age, in every coat.
#[test]
fn every_animal_stands_in_the_yard_as_what_it_is() {
    let mut h = yard(&[cheats::SKILL_50, cheats::RANCH_FULL]);
    let all = sim(&mut h).world.ranch.animals.clone();
    let penned = all.values().filter(|a| a.home != rules::ranch::DEN);
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert!(penned.clone().any(|a| !a.female));
    let herd = view(&h).yard.herd;
    assert!(
        herd.iter()
            .any(|a| a.picture.split('.').nth(3) == Some("male")),
        "{herd:?}"
    );
    // Of every pen one before a second of any.
    let kinds: BTreeSet<_> = herd
        .iter()
        .filter_map(|a| a.picture.split('.').nth(1))
        .collect();
    let there_are: BTreeSet<_> = penned.map(|a| a.species).collect();
    assert_eq!(kinds.len(), herd.len().min(there_are.len()), "{herd:?}");
    let Some(art) = art(&h) else {
        return;
    };
    let content = shell(&h).session().sim.content.clone();
    for (_, kind) in content.species.iter() {
        let forms: &[&str] = if kind.beast.is_some() {
            &[""]
        } else {
            &["", ".male", ".young"]
        };
        for coat in 0..content.tuning.ranch.coats.len() {
            for form in forms {
                let name = format!("animal.{}.{coat}{form}", kind.id);
                assert!(!art.moves(&name).is_empty(), "no picture {name}");
            }
        }
    }
}

/// A grade built again, and one built while the player was away with this page
/// open: both come up when they can be seen.
#[test]
fn what_is_built_again_or_away_comes_up_too() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = yard(&[cheats::SKILL_50, cheats::HOMESTEAD_TOP]);
    let content = sim(&mut h).content.clone();
    let (kiln, def) = there(content.projects.find("kiln_4"));
    h.steps(u32::try_from(RISES).unwrap_or(0) + 10);
    let up = |h: &H| there(thing(h, "kiln")).age;
    assert_eq!(up(&h), None);
    let better = |sim: &mut Sim, ql: u32| sim.world.projects.built.insert(kiln, Ql(ql * Ql::SCALE));
    better(sim(&mut h), 80);
    h.steps(2);
    assert!(up(&h).is_some(), "{} built again doesn't come up", def.id);
    // Away: the report lies over the page, and the thing waits for it to go.
    h.steps(u32::try_from(RISES).unwrap_or(0) + 10);
    better(sim(&mut h), 90);
    cheats::run(
        there(h.screen_mut::<Shell>()).session_mut(),
        cheats::AWAY_1H,
    );
    let mut most = 0;
    while !matches!(shell(&h).ui().modal, Some(ModalOpen::Away(_))) {
        h.steps(1);
        most += 1;
        assert!(most < 600, "no report");
    }
    h.steps(u32::try_from(RISES).unwrap_or(0) + 10);
    there(h.screen_mut::<Shell>()).ui_mut().modal = None;
    h.steps(2);
    assert!(up(&h).is_some_and(|age| age < 10), "it came up unseen");
}
