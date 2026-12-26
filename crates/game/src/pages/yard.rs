//! The yard at the head of the Homestead page (tickets 0625 and 0626): every
//! thing that was built stands in it, each grade with its own look, and what is
//! being built as a frame. What is neither has no place there: the list says
//! what can be built. The things that help at home stand in the house and round
//! it, the plots and the pens behind.
//!
//! The view names each thing by its project's or item's id; where it stands is
//! the picture's own ([`crate::skin::yard`]), so a new project or home thing
//! needs a picture there and nothing here. The test
//! `everything_that_can_be_built_stands_in_the_yard` goes over the content.

use std::collections::{BTreeMap, BTreeSet};

use rules::content::Content;
use rules::ids::{ItemId, PetId, ProjectId, SkillId};
use rules::state::Instance;
use rules::{Ql, Sim, farm, fires, home, projects, ranch};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::homestead;
use super::{Place, collection, goods, item_name};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::IconRef;

/// How long a thing just built takes to come to rest, in steps.
pub const RISES: u64 = 48;
/// The most animals of the pens that show, and pets that walk about.
const ANIMALS: usize = 5;
/// The same for the pets.
const PETS: usize = 5;
/// The tag of what one sleeps in: at home without a `home` part.
// check-text: not player text, a tag's id
pub const BED: &str = "bed";

/// What the player saw of the yard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YardUi {
    /// What stood in it when it was last looked at, each thing with the quality
    /// it was built at; none before a world is.
    seen: Option<BTreeMap<String, Ql>>,
    /// When each thing new since then was first seen.
    raised: BTreeMap<String, u64>,
}

/// Whether something burns in a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Heat {
    /// Nothing does.
    #[default]
    Cold,
    /// Its fuel is laid, and lights with the work there.
    Laid,
    /// It burns.
    Lit,
}

/// Where a click on a thing goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    /// Picks the station or project of this id.
    Pick(String),
    /// To a page.
    To(Place),
    /// To a pet.
    Pet(SkillId),
    /// To a pet of a skill that is no more.
    OldPet(PetId),
}

/// A thing in the yard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct YardThing {
    /// Its picture: the id of the grade or item that stands; empty while none
    /// does.
    pub picture: String,
    /// What is being built there: its picture, and how much of it is done.
    pub next: Option<(String, (u32, u32))>,
    /// The station or project it is of, whose scaffold it has.
    pub of: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// One line that is true of it now.
    pub note: String,
    /// Whether something burns in it.
    pub heat: Heat,
    /// Whether something goes on by itself in it.
    pub busy: bool,
    /// Whether something of it waits for the player.
    pub waits: bool,
    /// Whether it is the one picked.
    pub selected: bool,
    /// The steps since it was put up, for a moment after.
    pub age: Option<u32>,
    /// Where a click goes.
    #[serde(skip)]
    pub go: Option<Go>,
}

/// One that walks in the yard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Walker {
    /// Its pictures.
    pub picture: String,
    /// Its name.
    pub name: String,
    /// Where a click goes.
    #[serde(skip)]
    pub go: Option<Go>,
}

/// The yard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct YardView {
    /// The season's id.
    pub season: String,
    /// What stands there.
    pub things: Vec<YardThing>,
    /// The animals of the pens.
    pub herd: Vec<Walker>,
    /// The pets, and the beast that goes along.
    pub walkers: Vec<Walker>,
}

/// The picture of the pens, by how many there are: one more changes it.
// check-text: not player text, a picture's name
fn pens(count: usize) -> String {
    format!("pens.{count}")
}

/// The picture of item `id` as the `n`th of its spot: those after the first
/// have a smaller one of their own, where there is room for them.
// check-text: not player text, a picture's name
fn nth_name(id: &str, n: usize) -> String {
    if n == 0 {
        id.to_owned()
    } else {
        format!("{id}.{n}")
    }
}

/// The best bed held, if any.
fn bed(sim: &Sim) -> Option<ItemId> {
    let content = &sim.content;
    let beds = content.items_with_tag.get(&content.tags.get(BED)?)?;
    let held = |item: &&ItemId| {
        let bank = &sim.world.bank;
        bank.instances.values().any(|i| i.item == **item)
            || bank.stacks.keys().any(|key| key.item == **item)
    };
    beds.iter().find(held).copied()
}

/// What stands at home: each thing that counts, and its place among those of
/// its spot.
fn at_home(sim: &Sim) -> impl Iterator<Item = (usize, &Instance)> {
    let bank = &sim.world.bank;
    let all = home::stand(&sim.content, bank).into_values();
    let all = all.flat_map(|spot| spot.into_iter().enumerate());
    all.filter_map(move |(n, id)| Some((n, bank.instances.get(&id)?)))
}

/// The names of what stands in the yard now, and what quality each was built
/// at: a thing built again is new.
fn standing(sim: &Sim) -> BTreeMap<String, Ql> {
    let (content, world) = (&*sim.content, &sim.world);
    let stations = content.projects.iter().filter_map(|(id, def)| {
        let of = def.station.as_ref().map_or(id, |s| s.of);
        let (top, _) = projects::grade(content, world, of)?;
        let ql = world.projects.built.get(&id).copied();
        (top == id).then(|| (def.id.clone(), ql.unwrap_or(Ql::ZERO)))
    });
    let mut all: BTreeMap<String, Ql> = stations.collect();
    let id = |item| content.items.get(item).id.as_str();
    let mut names: Vec<_> = at_home(sim).map(|(n, i)| nth_name(id(i.item), n)).collect();
    names.extend(bed(sim).map(|item| id(item).to_owned()));
    let of = |garden| world.farm.plots.iter().filter(move |p| p.garden == garden);
    names.extend((0..of(false).count()).map(|n| plot_name(false, n)));
    names.extend((0..of(true).count()).map(|n| plot_name(true, n)));
    if !world.ranch.pens.is_empty() {
        names.push(pens(world.ranch.pens.len()));
    }
    all.extend(names.into_iter().map(|name| (name, Ql::ZERO)));
    all
}

/// The picture of plot `n` of the garden or of the fields, without how its crop
/// stands.
// check-text: not player text, a picture's name
fn plot_name(garden: bool, n: usize) -> String {
    let kind = if garden { "bed_plot" } else { "field" };
    format!("{kind}.{n}")
}

/// Notes what is new in the yard while it is looked at, or, with `shown` false,
/// as the world opens, that all of it is known.
pub fn settle(sim: &Sim, ui: &mut YardUi, shown: bool) {
    let now = sim.world.now.0;
    let all = standing(sim);
    if let Some(seen) = ui.seen.as_ref().filter(|_| shown) {
        let new = |(name, ql): &(&String, &Ql)| seen.get(*name).is_none_or(|was| was < ql);
        let new = all.iter().filter(new);
        ui.raised.extend(new.map(|(name, _)| (name.clone(), now)));
    }
    ui.raised
        .retain(|name, at| now.saturating_sub(*at) < RISES && all.contains_key(name));
    ui.seen = Some(all);
}

/// How long ago `name` was put up, while it still comes to rest.
fn age(sim: &Sim, ui: &UiState, name: &str) -> Option<u32> {
    let at = ui.homestead.yard.raised.get(name)?;
    u32::try_from(sim.world.now.0.saturating_sub(*at)).ok()
}

/// What burns in station `p`.
fn heat(sim: &Sim, p: ProjectId, busy: bool) -> Heat {
    let (content, world) = (&*sim.content, &sim.world);
    let fire = world.projects.fires.get(&p);
    if busy || fires::lit(content, world, p).is_some() {
        Heat::Lit
    } else if fire.is_some_and(|f| f.feed.is_some() && !f.out) {
        Heat::Laid
    } else {
        Heat::Cold
    }
}

/// Whether a load goes on in station `p`.
fn busy(sim: &Sim, p: ProjectId) -> bool {
    let rooms = sim.world.projects.rooms.get(&p);
    rooms.is_some_and(|r| r.loads.iter().flatten().any(|load| !load.done))
}

/// The stations and projects: each tray of the page, then what stands from the
/// start and has none.
// check-text: not a data name, the view's words in the player's language
fn built(sim: &Sim, ui: &UiState, trays: &[homestead::TrayRow], text: &Text<'_>) -> Vec<YardThing> {
    let (content, world) = (&*sim.content, &sim.world);
    let id = |p: ProjectId| content.projects.get(p).id.clone();
    let mut all = Vec::new();
    for tray in trays {
        let Some((p, _)) = content.projects.find(&tray.id) else {
            continue;
        };
        let top = projects::grade(content, world, p).map(|(top, _)| id(top));
        let next = homestead::next_of(sim, p).and_then(|(project, _)| {
            let begun = world.projects.going.get(&project)?;
            let of = content.projects.get(project).pieces();
            Some((id(project), (begun.done, of)))
        });
        if top.is_none() && next.is_none() {
            continue;
        }
        let busy = busy(sim, p);
        let picture = top.unwrap_or_default();
        all.push(YardThing {
            age: age(sim, ui, &picture),
            picture,
            next,
            of: tray.id.clone(),
            icon: tray.icon.clone(),
            name: tray.name.clone(),
            note: tray.note.clone(),
            heat: heat(sim, p, busy),
            busy,
            waits: tray.waits,
            selected: tray.selected,
            go: Some(Go::Pick(tray.id.clone())),
        });
    }
    let taken: BTreeSet<&str> = at_home(sim)
        .filter_map(|(_, i)| content.items.get(i.item).home.as_ref())
        .map(|def| def.spot.as_str())
        .collect();
    let bare = |p: &&ProjectId| {
        let own = &content.projects.get(**p).id;
        // A better one of the same kind takes its place.
        !trays.iter().any(|t| t.id == *own) && !taken.contains(own.as_str())
    };
    let given = content.tuning.start.stations.iter().filter(bare);
    all.extend(given.map(|&p| YardThing {
        picture: id(p),
        of: id(p),
        icon: homestead::icon_of(content, p),
        name: text.get(&format!("project.{}", id(p))),
        ..YardThing::default()
    }));
    all
}

/// The things that help at home, and the bed.
fn furniture(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> Vec<YardThing> {
    let content = &*sim.content;
    let thing = |item: ItemId, n: usize, note: String| {
        let id = content.items.get(item).id.clone();
        let picture = nth_name(&id, n);
        let place = super::source(sim, &[item]);
        YardThing {
            age: age(sim, ui, &picture),
            picture,
            of: id,
            icon: IconRef::new(content.items.get(item).icon.clone()),
            // A lamp and a torch are always lit.
            heat: Heat::Lit,
            name: item_name(content, item, text),
            note,
            go: place.map(Go::To),
            ..YardThing::default()
        }
    };
    let owned = at_home(sim).map(|(n, i)| {
        let def = content.items.get(i.item);
        let gives = goods::at_home(content, def, i.ql, text, fmt);
        thing(i.item, n, gives.unwrap_or_default())
    });
    let bed = bed(sim).map(|item| thing(item, 0, String::new()));
    owned.chain(bed).collect()
}

/// The page whose work is `action`, if it has one.
fn work_page(content: &Content, action: Option<rules::ActionId>) -> Option<Go> {
    let skill = content.actions.get(action?).skill;
    let page = content.skills.get(skill).page?;
    Some(Go::To(Place {
        page: content.pages.get(page).id.clone(),
        ..Place::default()
    }))
}

/// The icon of the page `go` leads to.
// check-text: not player text, an icon's id
fn page_icon(go: Option<&Go>) -> IconRef {
    match go {
        Some(Go::To(place)) => IconRef::new(format!("page.{}", place.page)),
        _ => IconRef::default(),
    }
}

/// The plots that were laid out and the pens.
fn land(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> Vec<YardThing> {
    let (content, world) = (&*sim.content, &sim.world);
    let mut all = Vec::new();
    for garden in [false, true] {
        let go = work_page(content, farm::work_of(content, garden));
        let plots = world.farm.plots.iter().filter(|p| p.garden == garden);
        for (n, plot) in plots.enumerate() {
            let own = plot_name(garden, n);
            let ripe = |g: &farm::Growing| g.ripe <= world.now;
            // check-text: not player text, a picture's name
            let look = match &plot.grows {
                None => "bare",
                Some(g) if ripe(g) => "ripe",
                Some(_) => "grown",
            };
            let note = plot.grows.as_ref().map_or_else(
                || text.get("yard.bare"),
                |g| {
                    let crop = item_name(content, content.crops.get(g.crop).item, text);
                    let left = g.ripe.0.saturating_sub(world.now.0);
                    let when = if ripe(g) {
                        text.get("farm.ripe")
                    } else {
                        let time = fmt.duration_steps(left);
                        text.ctx().text_with("farm.ripe_in", &[("time", &time)])
                    };
                    format!("{crop} · {when}")
                },
            );
            all.push(YardThing {
                age: age(sim, ui, &own),
                picture: format!("{own}.{look}"),
                of: own,
                icon: page_icon(go.as_ref()),
                name: text.get(if garden { "yard.garden" } else { "yard.field" }),
                note,
                go: go.clone(),
                ..YardThing::default()
            });
        }
    }
    let count = world.ranch.pens.len();
    if count > 0 {
        let own = pens(count);
        let go = work_page(content, content.tuning.ranch.rounds);
        let animals = world.ranch.animals.values();
        let animals = animals.filter(|a| a.home != ranch::DEN).count();
        all.push(YardThing {
            age: age(sim, ui, &own),
            picture: own.clone(),
            of: own,
            icon: page_icon(go.as_ref()),
            name: text.get("yard.pens"),
            note: {
                let words = [("pens", &count as _), ("n", &animals as _)];
                text.ctx().text_with("yard.animals", &words)
            },
            go,
            ..YardThing::default()
        });
    }
    all
}

/// The picture of `animal`: of its own sex and age ([`super::ranch::picture`]).
// check-text: not player text, a picture's name
fn animal(sim: &Sim, animal: &ranch::Animal) -> String {
    format!("animal.{}", super::ranch::picture(sim, animal))
}

/// The animals in the pens, a few of them: one of each pen before a second of
/// any, and of a pen its male among the first two.
// check-text: not player text, pictures' names
fn herd(sim: &Sim) -> Vec<Walker> {
    let animals = &sim.world.ranch.animals;
    let mut pens: BTreeMap<u8, Vec<&ranch::Animal>> = BTreeMap::new();
    for a in animals.values().filter(|a| a.home != ranch::DEN) {
        pens.entry(a.home).or_default().push(a);
    }
    let mut rows: Vec<_> = Vec::new();
    for (nth, all) in pens.values_mut().enumerate() {
        // Every other pen shows its male first.
        all.sort_by_key(|a| a.female == (nth % 2 == 1));
        rows.extend(all.iter().enumerate().map(|(n, a)| (n, nth, *a)));
    }
    rows.sort_by_key(|&(n, nth, _)| (n, nth));
    let one = |(.., a): (usize, usize, &ranch::Animal)| Walker {
        picture: animal(sim, a),
        ..Walker::default()
    };
    // cut: a few to look at; the tag of the pens says how many there are.
    rows.into_iter().take(ANIMALS).map(one).collect()
}

/// The pets that came, the one shown first, and the beast that goes along.
// check-text: not player text, pictures' names
fn walkers(sim: &Sim, text: &Text<'_>) -> Vec<Walker> {
    let (content, world) = (&*sim.content, &sim.world);
    let shown = world.pets.shown;
    let others = world.pets.found.keys().copied();
    let others = others.filter(|&s| Some(s) != shown);
    let found = shown.into_iter().chain(others).filter_map(|skill| {
        let def = content.pets.get(&skill)?;
        let [name, ..] = collection::words(sim, skill, text);
        Some(Walker {
            picture: format!("pet.{}", def.id),
            name,
            go: Some(Go::Pet(skill)),
        })
    });
    let shown_old = world.pets.shown_old;
    let old = |id| {
        let ([name, ..], _) = collection::old_words(sim, id, text)?;
        Some(Walker {
            picture: format!("pet.{}", rules::pets::old(content, id)?.def.id),
            name,
            go: Some(Go::OldPet(id)),
        })
    };
    let others = collection::stayed(sim).into_iter();
    let others = others.filter(|&id| Some(id) != shown_old).filter_map(old);
    let found = shown_old
        .and_then(old)
        .into_iter()
        .chain(found)
        .chain(others);
    let beast = ranch::beside::beast(content, world).and_then(|(id, own, _)| {
        let (name, ..) = super::ranch::called(sim, id, text)?;
        Some(Walker {
            picture: animal(sim, own),
            name,
            go: work_page(content, content.tuning.ranch.rounds),
        })
    });
    // cut: a few to look at; the Collection has them all.
    beast.into_iter().chain(found.take(PETS)).collect()
}

/// The yard, whose stations are the page's `trays`.
pub fn build(
    sim: &Sim,
    ui: &UiState,
    trays: &[homestead::TrayRow],
    text: &Text<'_>,
    fmt: &Fmt,
) -> YardView {
    let mut things = built(sim, ui, trays, text);
    things.extend(furniture(sim, ui, text, fmt));
    things.extend(land(sim, ui, text, fmt));
    YardView {
        season: farm::season(&sim.content, &sim.world).id().to_owned(),
        things,
        herd: herd(sim),
        walkers: walkers(sim, text),
    }
}

/// The `YARD` hit of the first of [`YardView::walkers`]; before it the things.
pub const WALKER: u32 = 1_000;

impl YardView {
    /// What the `YARD` hit `item` is: its name, its line and where it goes.
    // check-text: not a data name, the view's words in the player's language
    pub fn at(&self, item: u32) -> Option<(&str, &str, Option<&Go>)> {
        let nth = |from: u32| usize::try_from(item.checked_sub(from)?).ok();
        if let Some(n) = nth(WALKER) {
            let one = self.walkers.get(n)?;
            return Some((&one.name, "", one.go.as_ref()));
        }
        let one = self.things.get(nth(0)?)?;
        Some((&one.name, &one.note, one.go.as_ref()))
    }
}

/// What a click in the yard asks for.
pub fn input(view: &YardView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let hit = pointer.clicked.filter(|h| h.widget == widget::YARD);
    let go = hit.and_then(|hit| view.at(hit.item)?.2.cloned());
    match go {
        Some(Go::Pick(id)) => {
            ui.homestead.pick(&id);
            ui.homestead.reveal = true;
            Vec::new()
        }
        Some(Go::To(place)) => vec![super::workbench::visit(&place)],
        Some(Go::Pet(skill)) => vec![Intent::Pet(skill)],
        Some(Go::OldPet(id)) => vec![Intent::OldPet(id)],
        None => Vec::new(),
    }
}
