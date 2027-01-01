//! The ranch's Pens tab (ticket 0355): what is ready and the two buttons a
//! visit needs, a row for each pen and the den with its animals as pictures,
//! and beside them the sheet of what is picked: an animal, its mate to
//! choose, or a pen and what it can hold. The herd book ([`super::coats`]) takes
//! the place of both.
//!
//! Everything the pointer lands on is one widget ([`widget::RANCH`]) whose
//! item stands for an [`Act`] of the view: a row, an animal and a button
//! alike. The other tabs are cards ([`super::cards`]).

use std::collections::BTreeMap;

use rules::allow::Taker;
use rules::content::kinds::animal::SpeciesDef;
use rules::ranch::breed::{self, NoPair};
use rules::ranch::{
    self, Animal, DEN, RanchCmd, RanchEvent, VIGOR, beside, coats as coat_rules, herd, work,
};
use rules::state::Until;
use rules::units::Chance;
use rules::{ActionId, AnimalId, Command, Event, ItemId, Sim, SpeciesId};
use serde::Serialize;
use shuyi::assets::message::ToArg;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::coats::{self, BookView};
use super::combat::BesideView;
use super::need::{self, NeedView, Want};
use super::{Place, item_name, running};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, Level, StackChip, TabView};

/// The items of the page's hits: the strip's buttons, then the first of the
/// sheet's buttons, of the pens (the den is the last of them), and of the
/// animals, in the order they are shown.
pub mod item {
    /// Does the rounds, or stops them.
    pub const ROUNDS: u32 = 0;
    /// Fills the troughs.
    pub const FILL: u32 = 1;
    /// Shows the herd book.
    pub const BOOK: u32 = 2;
    /// Builds the next pen.
    pub const BUILD: u32 = 3;
    /// The sign of a female.
    pub const FEMALE: u32 = 4;
    /// The sign of a male.
    pub const MALE: u32 = 5;
    /// An animal's numbers.
    pub const GENES: u32 = 6;
    /// The first of the sheet's buttons, or of the herd book's rows.
    pub const SHEET: u32 = 10;
    /// The first of the pens.
    pub const PEN: u32 = 100;
    /// The first of the animals.
    pub const ANIMAL: u32 = 200;
}

/// What the sheet shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The herd book.
    Book,
    /// A pen, or the den.
    Pen(u8),
    /// An animal.
    Animal(AnimalId),
}

/// What the player is about to do with the animal picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Look at it.
    #[default]
    Look,
    /// Choose its mate.
    Pair,
    /// Choose where it goes.
    Move,
    /// Part with it: asked once more.
    Part,
}

/// The page's own state in the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RanchUi {
    /// What is picked.
    pub pick: Option<Pick>,
    /// What is being done with it.
    pub mode: Mode,
}

impl RanchUi {
    /// Animal `id` picked, to look at.
    pub const fn of(id: AnimalId) -> RanchUi {
        RanchUi {
            pick: Some(Pick::Animal(id)),
            mode: Mode::Look,
        }
    }
}

/// What a click does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// A command for the ranch.
    Do(RanchCmd),
    /// The rounds, to begin.
    Rounds(ActionId),
    /// The work, to stop.
    Stop,
    /// Something to look at.
    Pick(Pick),
    /// Something to do with the animal picked.
    Mode(Mode),
    /// The herd book, to close.
    CloseBook,
    /// The herd book, to open at a kind.
    Book(SpeciesId),
    /// Where a kind of the herd book is bought or tamed.
    Go(Place),
    /// An animal to choose a mate for.
    Mate(AnimalId),
}

/// The sex of an animal of the pens, which says what it can be paired with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Sex {
    /// A female.
    Female,
    /// A male.
    Male,
}

impl Sex {
    const fn of(animal: &Animal) -> Sex {
        if animal.female {
            Sex::Female
        } else {
            Sex::Male
        }
    }

    /// The item of its sign's hits.
    pub const fn item(self) -> u32 {
        match self {
            Sex::Female => item::FEMALE,
            Sex::Male => item::MALE,
        }
    }
}

/// An animal in a row of its pen.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a mark on the animal, and all may be on"
)]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AnimalChip {
    /// Its picture's id (`sheep.2.young`).
    pub picture: String,
    /// Its kind's icon, where there is no picture.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// What it is.
    pub what: String,
    /// Its sex; none for a beast, which has no young here.
    pub sex: Option<Sex>,
    /// How full its fullest store is, of a thousand.
    pub full: u32,
    /// Whether it carries young.
    pub carrying: bool,
    /// Whether they hatch from eggs.
    pub hatches: bool,
    /// Whether it isn't grown yet.
    pub young: bool,
    /// Whether it is kept.
    pub kept: bool,
    /// Whether it is in harness, or goes along to fights.
    pub at_work: bool,
    /// Whether it is the one picked.
    pub picked: bool,
}

/// A pen, the den, or the next pen to build.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HomeView {
    /// Its name: its kind's, or that it is empty.
    pub title: String,
    /// How many of how many places (`3 of 4`), or what opens it.
    pub count: String,
    /// Whether it can't be used yet: it has a padlock.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// How full its trough is, of a thousand; none where nothing eats.
    pub trough: Option<u32>,
    /// How long that lasts, in words.
    pub fed: String,
    /// Its places.
    pub places: u8,
    /// Its animals.
    pub animals: Vec<AnimalChip>,
    /// Whether it is picked.
    pub picked: bool,
    /// The next pen: what it takes, and the button that builds it.
    pub build: Option<(Vec<NeedView>, ButtonView)>,
    /// The item of the first of its animals' hits.
    #[serde(skip)]
    pub first: u32,
    /// Its own hit's item.
    #[serde(skip)]
    pub hit: u32,
}

/// One of an animal's numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct GeneView {
    /// What it is.
    pub label: String,
    /// It, 0 to 100.
    pub value: u8,
    /// The highest a newborn can have now, marked on its line (0: none).
    pub limit: u8,
}

/// A trait, with its sentence.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TraitView {
    /// Its name.
    pub name: String,
    /// What it does.
    pub about: String,
    /// Whether it is one to breed out.
    pub fault: bool,
}

/// A line of the sheet's list: a mate, a kind to buy, a pen to move to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RowView {
    /// Its picture's id, and its icon.
    pub picture: String,
    /// Its kind's icon.
    pub icon: IconRef,
    /// What it is.
    pub title: String,
    /// An animal's sex, by its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    /// Quieter lines under it.
    pub notes: Vec<String>,
    /// Its buttons.
    pub buttons: Vec<SheetButton>,
}

/// A button of the sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SheetButton {
    /// Its words and how it stands.
    pub button: ButtonView,
    /// What it costs, in copper, after its words.
    pub price: Option<u64>,
    /// Whether it parts with something.
    pub danger: bool,
    /// What to know before a press, or why it is off, for the pointer over it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hint: String,
    /// Its hit's item.
    #[serde(skip)]
    pub hit: u32,
}

impl SheetButton {
    /// It, and while it is off `why`.
    fn or(mut self, why: impl FnOnce() -> String) -> SheetButton {
        if !self.button.enabled {
            self.hint = why();
        }
        self
    }
}

/// What is picked, beside the pens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PenSheet {
    /// Its picture's id; empty for none.
    pub picture: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub title: String,
    /// An animal's sex, by its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    /// What it is, under its name.
    pub sub: String,
    /// An animal's numbers.
    pub genes: Vec<GeneView>,
    /// What it has and gives.
    pub facts: Vec<Fact>,
    /// Its traits.
    pub traits: Vec<TraitView>,
    /// What to know, in sentences.
    pub lines: Vec<String>,
    /// What widening a pen takes, and where each is had.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<NeedView>,
    /// A list to choose from, or to read.
    pub rows: Vec<RowView>,
    /// Its buttons.
    pub buttons: Vec<SheetButton>,
}

/// The Pens tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PensView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// What waits in the stores the character can bring in.
    pub ready: Vec<StackChip>,
    /// The same, counted, in words.
    pub ready_text: String,
    /// Does the rounds, or stops them.
    pub rounds: ButtonView,
    /// What goes on after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// The attempt of the rounds going on: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// Fills the troughs.
    pub fill: ButtonView,
    /// What that takes, and what there is, in words.
    pub fill_text: String,
    /// The hay it takes, where there is any to fill: where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hay: Option<NeedView>,
    /// Opens the herd book, or closes it.
    pub book: ButtonView,
    /// The herd book, while it is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<BookView>,
    /// The pens, the den, and the next pen.
    pub homes: Vec<HomeView>,
    /// What is picked.
    pub sheet: PenSheet,
    /// What each hit does, by its item.
    #[serde(skip)]
    pub acts: BTreeMap<u32, Act>,
}

/// What the view is built from.
struct At<'a> {
    sim: &'a Sim,
    text: &'a Text<'a>,
    fmt: Fmt,
}

impl At<'_> {
    // check-text: not a data name, text keys
    fn say(&self, key: &str, words: &[(&str, &dyn ToArg)]) -> String {
        self.text.ctx().text_with(key, words)
    }

    fn kind(&self, species: SpeciesId) -> &SpeciesDef {
        self.sim.content.species.get(species)
    }

    /// What `animal` is called.
    // check-text: not a data name, text keys
    fn name(&self, animal: &Animal) -> String {
        self.text.get(&format!("animal_name.{}", animal.name))
    }

    /// What `animal` is: a ewe, a lamb, a black wolf.
    // check-text: not a data name, text keys
    fn what(&self, animal: &Animal) -> String {
        let def = self.kind(animal.species);
        if def.beast.is_some() {
            return self.text.get(&format!("species.{}", def.id));
        }
        // check-text: not player text, the ends of text keys
        let form = match (herd::is_grown(&self.sim.world, animal), animal.female) {
            (false, _) => "young",
            (true, true) => "female",
            (true, false) => "male",
        };
        self.text.get(&format!("species.{}.{form}", def.id))
    }

    /// The sex of `animal`, if it is one of the pens.
    fn sex(&self, animal: &Animal) -> Option<Sex> {
        let pens = self.kind(animal.species).beast.is_none();
        pens.then_some(Sex::of(animal))
    }

    /// What a grown female or male of `species` is called.
    // check-text: not a data name, text keys
    fn grown(&self, species: SpeciesId, female: bool) -> String {
        grown_name(self.sim, species, female, self.text)
    }

    /// The kind `species`, several of it.
    // check-text: not a data name, text keys
    fn many(&self, species: SpeciesId) -> String {
        self.text.get(&format!("species.{}", self.kind(species).id))
    }

    // check-text: not a data name, text keys
    fn coat(&self, species: SpeciesId, coat: u8) -> String {
        coats::coat_name(self.sim, species, coat, self.text)
    }

    /// The picture of `animal`.
    fn picture(&self, animal: &Animal) -> String {
        picture(self.sim, animal)
    }

    fn icon(&self, species: SpeciesId) -> IconRef {
        icon(self.kind(species))
    }

    /// The face of `animal`: its kind's, or for a kind that hatches, a
    /// hatchling's own until it is grown (a chick has no comb).
    // check-text: not player text, an icon's id
    fn face(&self, animal: &Animal) -> IconRef {
        let def = self.kind(animal.species);
        if def.hatches && !herd::is_grown(&self.sim.world, animal) {
            return IconRef::new(format!("animal.{}.young", def.id));
        }
        icon(def)
    }

    fn duration(&self, steps: u64) -> String {
        self.fmt.duration_steps(steps)
    }

    fn count(&self, n: u64) -> String {
        self.fmt.count(i64::try_from(n).unwrap_or(i64::MAX))
    }

    fn item(&self, item: ItemId) -> String {
        item_name(&self.sim.content, item, self.text)
    }
}

/// The icon of a kind of animal.
// check-text: not player text, an icon's id
pub fn icon(def: &SpeciesDef) -> IconRef {
    IconRef::new(format!("animal.{}", def.id))
}

/// The buttons of the sheet as they are added, each with what it does.
struct Buttons<'a> {
    acts: &'a mut BTreeMap<u32, Act>,
    next: u32,
}

impl Buttons<'_> {
    fn add(&mut self, label: String, enabled: bool, lit: bool, act: Act) -> SheetButton {
        let hit = self.next;
        self.next += 1;
        if enabled {
            self.acts.insert(hit, act);
        }
        SheetButton {
            button: ButtonView {
                label,
                enabled,
                lit: enabled && lit,
            },
            price: None,
            danger: false,
            hint: String::new(),
            hit,
        }
    }
}

/// The Pens tab of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> PensView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return PensView::default();
    };
    let at = At {
        sim,
        text,
        fmt: Fmt::of(text.ctx()),
    };
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let mut view = PensView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        ..PensView::default()
    };
    let pick = picked(sim, &ui.ranch);
    strip(&at, pick, &mut view);
    if pick != Some(Pick::Book) {
        homes(&at, pick, &mut view);
    }
    let mut buttons = Buttons {
        acts: &mut view.acts,
        next: item::SHEET,
    };
    view.sheet = match pick {
        None => welcome(&at),
        Some(Pick::Book) => {
            let all = coats::kinds(sim).into_iter();
            let acts = (item::SHEET..).zip(all.map(|kind| coats::act(sim, kind)));
            view.acts.extend(acts);
            view.open = Some(coats::build(sim, item::SHEET, text, &at.fmt));
            PenSheet::default()
        }
        Some(Pick::Pen(DEN)) => den(&at),
        Some(Pick::Pen(pen)) => pen_sheet(&at, pen, &mut buttons),
        Some(Pick::Animal(id)) => match ui.ranch.mode {
            Mode::Pair => mates(&at, id, &mut buttons),
            Mode::Move => moves(&at, id, &mut buttons),
            mode => animal_sheet(&at, id, mode == Mode::Part, &mut buttons),
        },
    };
    view
}

/// What is picked, if it is still there; else the first pen.
fn picked(sim: &Sim, ui: &RanchUi) -> Option<Pick> {
    let ranch = &sim.world.ranch;
    let there = ui.pick.filter(|pick| match pick {
        Pick::Animal(id) => ranch.animals.contains_key(id),
        Pick::Pen(DEN) | Pick::Book => true,
        Pick::Pen(pen) => usize::from(*pen) < ranch.pens.len(),
    });
    there.or_else(|| (!ranch.pens.is_empty()).then_some(Pick::Pen(0)))
}

/// The strip over the pens: what is ready, the rounds, the troughs.
fn strip(at: &At<'_>, pick: Option<Pick>, view: &mut PensView) {
    let (sim, text) = (at.sim, at.text);
    let open = pick == Some(Pick::Book);
    let (label, act) = if open {
        ("ranch.back", Act::CloseBook)
    } else {
        ("ranch.book", Act::Pick(Pick::Book))
    };
    view.book = ButtonView {
        label: text.get(label),
        enabled: true,
        lit: false,
    };
    view.acts.insert(item::BOOK, act);
    if open {
        // The book stands where the rest would.
        return;
    }
    let (content, world) = (&*sim.content, &sim.world);
    let waiting = work::waiting(content, world);
    let units: u64 = waiting.iter().map(|(_, n)| n).sum();
    view.ready = waiting
        .iter()
        .map(|&(item, n)| StackChip {
            icon: IconRef::new(content.items.get(item).icon.clone()),
            name: at.item(item),
            count: at.count(n),
            ql: String::new(),
        })
        .collect();
    view.ready_text = if units == 0 {
        text.get("ranch.none_ready")
    } else {
        at.say("ranch.ready", &[("n", &at.count(units))])
    };
    let rounds = content.tuning.ranch.rounds;
    let going = running(sim).filter(|(a, _)| Some(*a) == rounds);
    view.progress = going.map(|(_, p)| p);
    view.rounds = ButtonView {
        label: text.get(if going.is_some() {
            "ranch.stop_rounds"
        } else {
            "ranch.rounds"
        }),
        enabled: going.is_some() || units > 0,
        lit: going.is_none() && units > 0,
    };
    if view.rounds.enabled
        && let Some(action) = rounds
    {
        let act = if going.is_some() {
            Act::Stop
        } else {
            Act::Rounds(action)
        };
        view.acts.insert(item::ROUNDS, act);
    }
    let (takes, held) = ranch::to_fill(content, world, None);
    let takes: u64 = takes.iter().map(|(_, n)| n).sum();
    let eats = ranch::pens(world).any(|p| herd::pen_eats(content, world, p) > 0);
    view.fill = ButtonView {
        label: text.get("ranch.fill"),
        enabled: takes > 0,
        lit: false,
    };
    if takes > 0 {
        view.acts
            .insert(item::FILL, Act::Do(RanchCmd::Feed { pen: None }));
    }
    view.fill_text = match (eats, takes, held) {
        (false, ..) => String::new(),
        (true, 0, 0) => text.get("ranch.no_hay"),
        (true, 0, _) => text.get("ranch.all_fed"),
        (true, ..) => {
            let short = ranch::feed_short(content, world, None);
            let (all, held) = (at.count(takes + short), at.count(held));
            let key = if short > 0 {
                "ranch.short_hay"
            } else {
                "ranch.takes_hay"
            };
            at.say(key, &[("n", &all), ("held", &held)])
        }
    };
    let feed = content.tuning.ranch.feeds.first().filter(|_| eats);
    // Any of it: by its tag, where it has one.
    let feed = feed.map(|&(item, _)| {
        let tag = rules::allow::hay(content);
        let tag = tag.filter(|tag| content.items.get(item).tags.contains(tag));
        tag.map_or(Want::Item(item), |tag| Want::Tag(tag, Taker::Trough))
    });
    view.hay = feed.map(|want| need::plain(sim, want, held == 0, text));
}

/// The works that win a beast for the den, as what they ask for.
fn taming(sim: &Sim) -> Vec<&[rules::content::kinds::action::Req]> {
    let all = sim.content.actions.iter().map(|(_, a)| a);
    let tames = all.filter(|a| a.herd.as_ref().is_some_and(|h| h.tames.is_some()));
    tames.map(|a| &a.requires[..]).collect()
}

/// The rows: each pen, the den, the next pen.
fn homes(at: &At<'_>, pick: Option<Pick>, view: &mut PensView) {
    let (sim, text) = (at.sim, at.text);
    let (content, world) = (&*sim.content, &sim.world);
    // The den has a padlock until a beast can be won.
    let taming = taming(sim);
    let den = (!taming.is_empty()).then_some(DEN);
    let waits = super::closed::opens_first(sim, taming.into_iter(), text);
    let mut next = item::ANIMAL;
    for (n, home) in (0..).zip(ranch::pens(world).chain(den)) {
        let animals: Vec<(AnimalId, &Animal)> = ranch::of_home(world, home).collect();
        let places = ranch::places(content, world, home);
        let title = match (home, ranch::holds(world, home)) {
            (DEN, _) => text.get("ranch.den"),
            (_, Some(species)) => at.many(species),
            (_, None) => text.get("ranch.empty_pen"),
        };
        let lasts = herd::fed_for(content, world, home).filter(|_| home != DEN);
        let full = u64::from(content.tuning.ranch.trough).max(1);
        let hit = item::PEN + n;
        view.acts.insert(hit, Act::Pick(Pick::Pen(home)));
        let first = next;
        let chips = animals.iter().map(|&(id, a)| {
            view.acts.insert(next, Act::Pick(Pick::Animal(id)));
            next += 1;
            chip(at, id, a, pick == Some(Pick::Animal(id)))
        });
        let chips: Vec<AnimalChip> = chips.collect();
        view.homes.push(HomeView {
            title,
            count: match waits.as_ref().filter(|_| home == DEN) {
                Some(waits) => waits.clone(),
                None => at.say("ranch.of", &[("n", &animals.len()), ("of", &places)]),
            },
            locked: home == DEN && waits.is_some(),
            trough: lasts.map(|steps| {
                let part = steps.min(full) * 1_000 / full;
                u32::try_from(part).unwrap_or(1_000)
            }),
            fed: match lasts {
                None => String::new(),
                Some(0) => text.get("ranch.not_fed"),
                Some(steps) => at.say("ranch.fed", &[("time", &at.duration(steps))]),
            },
            places: u8::try_from(places).unwrap_or(u8::MAX),
            animals: chips,
            picked: pick == Some(Pick::Pen(home)),
            build: None,
            first,
            hit,
        });
    }
    if let Some(cost) = ranch::next_pen(content, world) {
        view.homes.push(next_pen(at, cost, &mut view.acts));
    }
    // What can't be used yet comes after what can.
    view.homes.sort_by_key(|home| home.locked);
}

/// The row of the pen that can be built next.
fn next_pen(at: &At<'_>, cost: ranch::PenCost, acts: &mut BTreeMap<u32, Act>) -> HomeView {
    let (sim, text) = (at.sim, at.text);
    let content = &*sim.content;
    let ranching = content.tuning.ranch.skill;
    let open = sim.world.skill(ranching) >= cost.level;
    let goods = ranch::building(content, &sim.world, cost);
    let able = open && goods.iter().all(|(_, need, held)| held >= need);
    let build = ButtonView {
        label: text.get("ranch.build"),
        enabled: able,
        lit: able,
    };
    if able {
        acts.insert(item::BUILD, Act::Do(RanchCmd::BuildPen));
    }
    HomeView {
        title: text.get("ranch.next_pen"),
        count: if open {
            String::new()
        } else {
            needs_level(at, ranching, cost.level)
        },
        build: Some((built_of(at, &goods), build)),
        hit: item::BUILD,
        ..HomeView::default()
    }
}

/// What a pen is built of, `goods`, each with where it is had.
fn built_of(at: &At<'_>, goods: &[(ItemId, u64, u64); 3]) -> Vec<NeedView> {
    let Some((planks, _, shafts)) = at.sim.content.tuning.ranch.built_of else {
        return Vec::new();
    };
    let wants = [
        Want::Tag(planks, Taker::Pen),
        Want::Item(goods[1].0),
        Want::Tag(shafts, Taker::Pen),
    ];
    let all = wants.into_iter().zip(goods);
    let need = |(want, &(_, n, held)): (Want, &(ItemId, u64, u64))| {
        need::counted(at.sim, want, (held, n), at.text, &at.fmt)
    };
    all.map(need).collect()
}

/// That `skill` must be at `level`.
fn needs_level(at: &At<'_>, skill: rules::SkillId, level: rules::Pts) -> String {
    let req = rules::content::kinds::action::Req::Skill(skill, level);
    super::refusal_text(at.sim, &rules::Refusal::Locked(req), at.text)
}

/// The picture of `animal` wherever it shows: its kind, its coat, and whether it
/// is a male or not grown.
// check-text: not player text, a picture's id
pub fn picture(sim: &Sim, animal: &Animal) -> String {
    let def = sim.content.species.get(animal.species);
    let form = match (herd::is_grown(&sim.world, animal), animal.female) {
        _ if def.beast.is_some() => "",
        (false, _) => ".young",
        (true, false) => ".male",
        (true, true) => "",
    };
    format!("{}.{}{form}", def.id, animal.coat)
}

fn chip(at: &At<'_>, id: AnimalId, a: &Animal, picked: bool) -> AnimalChip {
    let (content, world) = (&*at.sim.content, &at.sim.world);
    let stores = 0..at.kind(a.species).gives.len();
    let full = stores.filter(|&n| herd::ready(content, world, a, n) > 0);
    let full = full.map(|n| herd::full(content, world, a, n)).max();
    let work = [world.ranch.harness, world.ranch.beside];
    AnimalChip {
        picture: at.picture(a),
        icon: at.face(a),
        name: at.name(a),
        what: at.what(a).to_lowercase(),
        sex: at.sex(a),
        full: full.unwrap_or(0),
        carrying: a.carrying.is_some(),
        hatches: at.kind(a.species).hatches,
        young: !herd::is_grown(world, a),
        kept: a.keep,
        at_work: work.contains(&Some(id)),
        picked,
    }
}

/// How to begin.
fn welcome(at: &At<'_>) -> PenSheet {
    let lines = [
        "ranch.welcome.pen",
        "ranch.welcome.buy",
        "ranch.welcome.pair",
        "ranch.welcome.give",
    ];
    PenSheet {
        title: at.text.get("ranch.welcome"),
        lines: lines.iter().map(|key| at.text.get(key)).collect(),
        ..PenSheet::default()
    }
}

/// The button that opens the herd book at the coats of `species`.
fn to_coats(at: &At<'_>, species: SpeciesId, buttons: &mut Buttons<'_>) -> SheetButton {
    let label = at.text.get("ranch.colors");
    let mut button = buttons.add(label, true, false, Act::Book(species));
    button.hint = at.text.get("hint.coats");
    button
}

/// The den: how beasts come to it.
fn den(at: &At<'_>) -> PenSheet {
    let (sim, text) = (at.sim, at.text);
    let t = &sim.content.tuning.ranch;
    let skill = sim.world.skill(t.skill);
    let next = t.den.1.iter().copied().find(|&level| skill < level);
    // check-text: not a data name, text keys
    let taming = text.get(&format!("skill.{}", sim.content.skills.get(t.skill).id));
    let more = next.map(|level| {
        let level = level.whole();
        at.say("ranch.den_more", &[("skill", &taming), ("level", &level)])
    });
    let lines = [text.get("ranch.den_how"), text.get("ranch.den_along")];
    PenSheet {
        title: text.get("ranch.den"),
        lines: lines.into_iter().chain(more).collect(),
        ..PenSheet::default()
    }
}

/// A pen: its feed, how to widen it, and what can be bought into it.
fn pen_sheet(at: &At<'_>, pen: u8, buttons: &mut Buttons<'_>) -> PenSheet {
    let (sim, text) = (at.sim, at.text);
    let (content, world) = (&*sim.content, &sim.world);
    let holds = ranch::holds(world, pen);
    let mut kinds: Vec<(SpeciesId, &SpeciesDef)> = content
        .species
        .iter()
        .filter(|(id, s)| s.sold && holds.is_none_or(|own| own == *id))
        .collect();
    kinds.sort_by_key(|(_, s)| s.sort);
    let ranching = content.tuning.ranch.skill;
    let rows = kinds.into_iter().map(|(species, def)| {
        let open = world.skill(ranching) >= def.level;
        let mut row = RowView {
            icon: at.icon(species).with_book(Some(Entry::Animal(species))),
            title: at.many(species),
            notes: vec![if open {
                gives_text(at, species)
            } else {
                needs_level(at, ranching, def.level)
            }],
            ..RowView::default()
        };
        if open {
            for female in [true, false] {
                let price = ranch::price(content, world, species, female);
                let what = at.grown(species, female);
                let able = price <= world.coins && ranch::fits(content, world, pen, species);
                let buy = RanchCmd::Buy {
                    pen,
                    species,
                    female,
                };
                let mut button = buttons.add(what, able, false, Act::Do(buy));
                button.price = Some(price.0);
                button.hint = gives_of(at, species, female);
                row.buttons.push(button.or(|| {
                    text.get(if ranch::fits(content, world, pen, species) {
                        "refused.coins"
                    } else {
                        ranch::REFUSED_NO_PLACE
                    })
                }));
            }
        }
        row
    });
    let rows = rows.collect();
    let places = ranch::places(content, world, pen);
    let count = ranch::of_home(world, pen).count();
    let mut sheet = PenSheet {
        title: holds.map_or_else(|| text.get("ranch.empty_pen"), |s| at.many(s)),
        sub: if holds.is_none() {
            text.get("ranch.one_kind")
        } else {
            at.say("ranch.places", &[("n", &count), ("of", &places)])
        },
        rows,
        ..PenSheet::default()
    };
    if holds.is_none() && world.ranch.animals.values().any(|a| a.home != DEN) {
        sheet.lines.push(text.get("ranch.move_here"));
    }
    if let Some(species) = holds {
        breeding(at, (pen, species), &mut sheet, buttons);
        if herd::pen_eats(content, world, pen) > 0 {
            sheet.lines.push(text.get("ranch.fed_about"));
        }
        let (takes, held) = ranch::to_fill(content, world, Some(pen));
        let takes: u64 = takes.iter().map(|(_, n)| n).sum();
        if herd::pen_eats(content, world, pen) > 0 {
            let label = text.get("ranch.fill_one");
            let feed = Act::Do(RanchCmd::Feed { pen: Some(pen) });
            let feed = buttons.add(label, takes > 0, false, feed);
            sheet.buttons.push(feed.or(|| {
                text.get(if held == 0 {
                    "ranch.no_hay"
                } else {
                    "ranch.all_fed"
                })
            }));
        }
    }
    widening(at, pen, &mut sheet, buttons);
    sheet
}

/// What makes pen `pen` wider, on its sheet: what that takes, and the button.
fn widening(at: &At<'_>, pen: u8, sheet: &mut PenSheet, buttons: &mut Buttons<'_>) {
    let (content, world) = (&*at.sim.content, &at.sim.world);
    if world.ranch.pens[usize::from(pen)].wide {
        return;
    }
    let cost = content.tuning.ranch.pens[usize::from(pen)];
    let goods = ranch::building(content, world, cost);
    let able = goods.iter().all(|(_, need, held)| held >= need);
    let to = content.tuning.ranch.places.1;
    sheet
        .lines
        .push(at.say("ranch.widen_about", &[("to", &to)]));
    sheet.needs = built_of(at, &goods);
    let widen = Act::Do(RanchCmd::Widen { pen });
    let widen = buttons.add(at.text.get("ranch.widen"), able, false, widen);
    let lacks = sheet.needs.iter().zip(&goods).filter(|(n, _)| n.short);
    let lacks = lacks.map(|(need, &(_, n, _))| {
        // check-text: not a data name, the view's words in the player's language
        let name = &need.name;
        let n = at.count(n);
        let words = [
            ("name", &name as _),
            ("n", &n as _),
            ("has", &need.has as _),
        ];
        at.say("need.lacks", &words)
    });
    let lacks: Vec<String> = lacks.collect();
    sheet.buttons.push(widen.or(|| lacks.join(" · ")));
}

/// How the kind `species` of pen `pen` breeds, on the pen's sheet: that a pair
/// can be made, with the button for it, or what lacks for one; and the young on
/// their way.
fn breeding(
    at: &At<'_>,
    (pen, species): (u8, SpeciesId),
    sheet: &mut PenSheet,
    buttons: &mut Buttons<'_>,
) {
    let (content, world) = (&*at.sim.content, &at.sim.world);
    let all = |female: bool| {
        let own = world.ranch.animals.iter();
        let own = own.filter(move |(_, a)| a.species == species && a.female == female);
        // Those that can be paired first, of them the pen's own, then the best.
        let mut own: Vec<(AnimalId, &Animal)> = own.map(|(id, a)| (*id, a)).collect();
        own.sort_by_key(|(id, a)| {
            let ready = breed::cant_pair(content, world, a).is_none();
            (!ready, a.home != pen, std::cmp::Reverse(sum(a)), *id)
        });
        own
    };
    let (females, males) = (all(true), all(false));
    let (Some(&(mother, f)), Some((_, m))) = (females.first(), males.first()) else {
        let what = at.grown(species, females.is_empty()).to_lowercase();
        let line = at.say("ranch.needs_mate", &[("what", &what)]);
        sheet.lines.push(line);
        return;
    };
    let why = [f, *m].map(|a| breed::cant_pair(content, world, a));
    let why = why.into_iter().flatten().next();
    if why.is_none() {
        let words = [true, false].map(|female| at.grown(species, female).to_lowercase());
        let (n, born) = young(at, &breed::may(content, world, f, m));
        let words = [
            ("female", &words[0] as _),
            ("male", &words[1] as _),
            ("n", &n as _),
            ("born", &born as _),
        ];
        sheet.lines.push(at.say("ranch.can_pair", &words));
    }
    sheet.lines.extend(room(at, species));
    let label = at.text.get("ranch.pair");
    let pair = buttons.add(label, why.is_none(), true, Act::Mate(mother));
    let pair = pair.or(|| why.map_or_default(|why| at.text.get(no_pair(why))));
    sheet.buttons.push(pair);
}

/// The room there is for more young of `species`, and what makes more of it
/// where there may be too little: said before a pair is made.
fn room(at: &At<'_>, species: SpeciesId) -> Vec<String> {
    let (content, world) = (&*at.sim.content, &at.sim.world);
    let (free, coming) = breed::room(content, world, species);
    let spare = if free == 0 {
        at.text.get("ranch.room_none")
    } else {
        at.say("ranch.room", &[("n", &free)])
    };
    let mut lines = vec![if coming > 0 {
        // check-text: not a data name, the view's words in the player's language
        format!("{} {spare}", at.say("ranch.on_the_way", &[("n", &coming)]))
    } else {
        spare
    }];
    if free < coming + usize::from(at.kind(species).young.1) {
        let own = ranch::pens(world).filter(|&pen| ranch::holds(world, pen) == Some(species));
        let mut own = own.map(|pen| world.ranch.pens[usize::from(pen)].wide);
        lines.push(at.text.get(if own.all(|wide| wide) {
            "ranch.room_sell"
        } else {
            "ranch.room_widen"
        }));
    }
    lines
}

/// The young of a pair, in words: how many, and in what time.
fn young(at: &At<'_>, may: &breed::May) -> (String, String) {
    let (lo, hi) = may.young;
    let n = if lo == hi {
        lo.to_string()
    } else {
        format!("{lo}-{hi}")
    };
    (n, at.duration(may.times.0.into()))
}

/// What a grown female or male of `species` is called.
// check-text: not a data name, text keys
pub fn grown_name(sim: &Sim, species: SpeciesId, female: bool, text: &Text<'_>) -> String {
    // check-text: not player text, the ends of text keys
    let form = if female { "female" } else { "male" };
    let id = &sim.content.species.get(species).id;
    text.get(&format!("species.{id}.{form}"))
}

/// The numbers of `a`, summed: the best first in a list.
fn sum(a: &Animal) -> u32 {
    a.genes.iter().map(|&g| u32::from(g)).sum()
}

/// What a female or a male of a kind gives: a rooster lays nothing.
fn gives_of(at: &At<'_>, species: SpeciesId, female: bool) -> String {
    let all = &at.kind(species).gives;
    if all.is_empty() || all.iter().any(|g| female || !g.female) {
        return gives_text(at, species);
    }
    at.text.get("ranch.only_breeds")
}

/// What a kind of animal gives, in a line.
fn gives_text(at: &At<'_>, species: SpeciesId) -> String {
    // check-text: not a data name, text keys
    let key = format!("species.{}.gives", at.kind(species).id);
    at.text.get(&key)
}

/// The sheet of animal `id`: what it is, has and gives, and what can be done.
fn animal_sheet(at: &At<'_>, id: AnimalId, parting: bool, buttons: &mut Buttons<'_>) -> PenSheet {
    let (sim, text) = (at.sim, at.text);
    let (content, world) = (&*sim.content, &sim.world);
    let a = &world.ranch.animals[&id];
    let def = at.kind(a.species);
    let coat = at.coat(a.species, a.coat).to_lowercase();
    let words = [("what", &at.what(a) as _), ("coat", &coat as _)];
    let mut sheet = PenSheet {
        picture: at.picture(a),
        icon: at.face(a).with_book(Some(Entry::Animal(a.species))),
        title: at.name(a),
        sex: at.sex(a),
        sub: at.say("ranch.what", &words),
        genes: genes(at, a),
        facts: facts(at, id, a),
        traits: a
            .traits
            .iter()
            .map(|&t| {
                let def = content.traits.get(t);
                TraitView {
                    // check-text: not a data name, text keys
                    name: text.get(&format!("trait.{}", def.id)),
                    about: text.get(&format!("trait.{}.about", def.id)),
                    fault: def.fault,
                }
            })
            .collect(),
        ..PenSheet::default()
    };
    let beast = def.beast.is_some();
    if parting {
        let price = Fmt::purse(ranch::sale(content, world, a).0);
        let name = at.name(a);
        let (ask, label) = if beast {
            ("ranch.free_ask", text.get("ranch.free_sure"))
        } else {
            ("ranch.sell_ask", text.get("ranch.sell"))
        };
        let words = [("name", &name as _), ("price", &price as _)];
        sheet.lines.push(at.say(ask, &words));
        sheet.lines.extend(price_lines(at, a, &coat));
        let sell = Act::Do(RanchCmd::Sell { animal: id });
        let mut part = buttons.add(label, ranch::can_go(world, id), false, sell);
        part.danger = true;
        let back = buttons.add(text.get("ranch.back"), true, false, Act::Mode(Mode::Look));
        sheet.buttons = vec![part, back];
        return sheet;
    }
    // Off for the reason `why`, if there is one.
    let mut add = |label: &str, why: Option<&str>, lit: bool, act: Act| {
        let button = buttons.add(text.get(label), why.is_none(), lit, act);
        sheet
            .buttons
            .push(button.or(|| why.map_or_default(|why| text.get(why))));
    };
    if beast {
        let along = world.ranch.beside == Some(id);
        let animal = (!along).then_some(id);
        let label = if along { "ranch.leave" } else { "ranch.along" };
        add(label, None, !along, Act::Do(RanchCmd::Beside { animal }));
    } else {
        let why = breed::cant_pair(content, world, a).map(no_pair);
        add("ranch.pair", why, true, Act::Mode(Mode::Pair));
        if def.pulls {
            let pulls = world.ranch.harness == Some(id);
            let animal = (!pulls).then_some(id);
            let label = if pulls {
                "ranch.unharness"
            } else {
                "ranch.harness"
            };
            let why = (!pulls && !herd::is_grown(world, a)).then_some("ranch.too_young");
            add(label, why, false, Act::Do(RanchCmd::Harness { animal }));
        }
        let mut others = ranch::pens(world).filter(|&p| p != a.home);
        let room = others.any(|p| ranch::fits(content, world, p, a.species));
        let why = (!room).then_some("ranch.no_other_pen");
        add("ranch.move", why, false, Act::Mode(Mode::Move));
    }
    let keep = RanchCmd::Keep {
        animal: id,
        on: !a.keep,
    };
    let label = if a.keep { "ranch.unlock" } else { "ranch.lock" };
    add(label, None, false, Act::Do(keep));
    let label = text.get(if beast { "ranch.free" } else { "ranch.sell" });
    let part = Act::Mode(Mode::Part);
    let part = buttons.add(label, ranch::can_go(world, id), false, part);
    let part = part.or(|| text.get(ranch::REFUSED_STAYS));
    sheet.buttons.push(part);
    sheet
}

/// Why `a`, of the coat named `coat`, sells for more than another.
fn price_lines(at: &At<'_>, a: &Animal, coat: &str) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(more) = coats::dearer(at.sim, a.species, a.coat, &at.fmt) {
        let words = [("coat", &coat as _), ("more", &more as _)];
        lines.push(at.say("ranch.coat_price", &words));
    }
    if let Some(more) = coats::bred(at.sim, a, &at.fmt) {
        lines.push(at.say("ranch.bred_price", &[("more", &more as _)]));
    }
    lines
}

/// The numbers of `a`: a beast has its vigor alone.
fn genes(at: &At<'_>, a: &Animal) -> Vec<GeneView> {
    // check-text: not player text, text keys
    let labels = ["ranch.yield", "ranch.fineness", "ranch.vigor"];
    let beast = at.kind(a.species).beast.is_some();
    let limit = if beast {
        0
    } else {
        breed::line_limit(&at.sim.content, &at.sim.world)
    };
    let all = labels.iter().zip(a.genes).enumerate();
    all.filter(|(n, _)| !beast || *n == VIGOR)
        .map(|(_, (label, value))| GeneView {
            // A tamed creature's last number is how hard it strikes.
            label: at.text.get(if beast { "ranch.vigor_beast" } else { label }),
            value,
            limit,
        })
        .collect()
}

/// What `a` has, gives and does, in facts.
fn facts(at: &At<'_>, id: AnimalId, a: &Animal) -> Vec<Fact> {
    let (content, world) = (&*at.sim.content, &at.sim.world);
    let text = at.text;
    let def = at.kind(a.species);
    let fact = |key: &str, value: String| Fact::new(text.get(key), value);
    let mut all = Vec::new();
    if let Some(beast) = &def.beast {
        let bond = Level::of(beside::bond(content, a)).two_decimals(at.fmt.decimal());
        all.push(fact("ranch.bond", bond));
        let strike = beside::strike_of(content, world, (a, beast), beside::NO_GUARD);
        let (lo, hi) = strike.damage;
        let damage = super::combat::range((lo.0.into(), hi.0.into()), text, &at.fmt);
        all.push(fact("ranch.strikes", damage));
        let every = at.duration(strike.every.into());
        all.push(fact("ranch.every", every));
        return all;
    }
    let left = |until: u64| at.duration(until.saturating_sub(world.now.0));
    if !herd::is_grown(world, a) {
        all.push(fact("ranch.grown_in", left(a.grown)));
    }
    if let Some(litter) = &a.carrying {
        let waits = litter.due <= world.now.0;
        all.push(match (waits, def.hatches) {
            (false, false) => fact("ranch.due_in", left(litter.due)),
            (false, true) => fact("ranch.hatches_in", left(litter.due)),
            (true, false) => fact("ranch.birth", text.get("ranch.no_room")),
            (true, true) => fact("ranch.hatching", text.get("ranch.no_room")),
        });
    }
    let condition = herd::condition(content, world, a);
    all.push(fact("ranch.condition", condition.to_string()));
    for (n, product) in def.gives.iter().enumerate() {
        if !herd::gives(content, a, n) {
            continue;
        }
        let ready = at.count(herd::ready(content, world, a, n));
        let day = 12 * 3_600 * rules::Steps::PER_SECOND;
        let night = at.count(herd::in_steps(content, world, a, n, day));
        let words = [("n", &ready as _), ("night", &night as _)];
        all.push(Fact::new(
            at.item(product.item),
            at.say("ranch.store", &words),
        ));
    }
    let gives = |n| herd::gives(content, a, n);
    if (0..def.gives.len()).any(gives) {
        let limit = at.fmt.ql(herd::limit(content, world, a).0);
        all.push(fact("ranch.limit", limit));
    }
    if def.pulls {
        let pulls = beside::pulls(content, a);
        let share = format!("{}{}{}", pulls / 100, at.fmt.decimal(), pulls / 10 % 10);
        let key = if world.ranch.harness == Some(id) {
            "ranch.in_harness"
        } else {
            "ranch.would_pull"
        };
        let value = at.say("ranch.faster", &[("share", &share)]);
        all.push(fact(key, value));
    }
    all
}

/// Why an animal can't be one of a pair now, as a text key.
// check-text: not player text, text keys
const fn no_pair(why: NoPair) -> &'static str {
    match why {
        NoPair::Young => "ranch.too_young",
        NoPair::Carrying => "ranch.carrying",
        NoPair::Condition => "ranch.worn_out",
    }
}

/// The animals `id` can be paired with, of the other sex, the best first, and
/// what each brings.
fn mates(at: &At<'_>, id: AnimalId, buttons: &mut Buttons<'_>) -> PenSheet {
    let (sim, text) = (at.sim, at.text);
    let (content, world) = (&*sim.content, &sim.world);
    let own = &world.ranch.animals[&id];
    let all = world.ranch.animals.iter();
    let mut others: Vec<(&AnimalId, &Animal)> = all
        .filter(|(_, a)| a.species == own.species && a.female != own.female)
        .collect();
    others.sort_by_key(|(id, a)| {
        let ready = breed::cant_pair(content, world, a).is_none();
        (!ready, std::cmp::Reverse(sum(a)), **id)
    });
    let count = others.len();
    let rows = others.into_iter().map(|(&other, a)| {
        let cant = breed::cant_pair(content, world, a);
        let ((mother, m), (father, f)) = if own.female {
            ((id, own), (other, a))
        } else {
            ((other, a), (id, own))
        };
        let may = breed::may(content, world, m, f);
        let notes = match cant {
            Some(why) => vec![text.get(no_pair(why))],
            None => may_notes(at, &may, own.species),
        };
        let pair = RanchCmd::Pair { mother, father };
        let label = text.get("ranch.pair");
        RowView {
            picture: at.picture(a),
            icon: at.face(a),
            title: at.name(a),
            sex: at.sex(a),
            notes,
            buttons: vec![
                buttons
                    .add(label, cant.is_none(), true, Act::Do(pair))
                    .or(|| cant.map_or_default(|why| text.get(no_pair(why)))),
            ],
        }
    });
    let rows = rows.collect();
    let back = buttons.add(text.get("ranch.back"), true, false, Act::Mode(Mode::Look));
    let coats = to_coats(at, own.species, buttons);
    let name = at.name(own);
    PenSheet {
        title: at.say("ranch.pair_with", &[("name", &name)]),
        sub: if count == 0 {
            let what = at.grown(own.species, !own.female).to_lowercase();
            at.say("ranch.needs_mate", &[("what", &what)])
        } else {
            text.get("ranch.pair_about")
        },
        lines: if count == 0 {
            Vec::new()
        } else {
            room(at, own.species)
        },
        rows,
        buttons: vec![back, coats],
        ..PenSheet::default()
    }
}

/// What a pair may bring, in lines.
fn may_notes(at: &At<'_>, may: &breed::May, species: SpeciesId) -> Vec<String> {
    let spans = may.genes.map(|(lo, hi)| format!("{lo}-{hi}"));
    let [a, b, c] = &spans;
    let mut notes = vec![
        at.say("ranch.may_be", &[("a", &a), ("c", &c)]),
        at.say("ranch.may_quality", &[("b", &b)]),
    ];
    let grown = at.duration(may.times.1.into());
    let (n, born) = young(at, may);
    let words = [("n", &n as _), ("born", &born as _)];
    notes.push(at.say("ranch.may_come", &words));
    notes.push(at.say("ranch.may_grow", &[("grown", &grown)]));
    let mut coats: Vec<(u32, u8)> = (0u8..).zip(may.coats).map(|(n, c)| (c.0, n)).collect();
    coats.sort_unstable_by_key(|&(c, n)| (std::cmp::Reverse(c), n));
    let share = |c: u32| at.fmt.chance(c);
    let of = |(c, n): &(u32, u8)| {
        let coat = at.coat(species, *n).to_lowercase();
        format!("{} {coat}", share(*c))
    };
    // Every coat it may have, two in a line; one never owned has its own.
    let coats: Vec<(u32, u8)> = coats.into_iter().filter(|c| c.0 > 0).collect();
    let owned = |&&(_, n): &&(u32, u8)| coat_rules::owned(&at.sim.world, species, n);
    let known: Vec<String> = coats.iter().filter(owned).map(of).collect();
    let new: Vec<String> = coats.iter().filter(|c| !owned(c)).map(of).collect();
    notes.extend(known.chunks(2).map(|two| two.join(", ")));
    // check-text: not player text, the names of the text's parts
    let line = |coat: &String| at.say("ranch.may_new", &[("coat", coat)]);
    notes.extend(new.iter().map(line));
    let traits: Vec<String> = may
        .traits
        .iter()
        .map(|&(t, Chance(c))| {
            let id = &at.sim.content.traits.get(t).id;
            // check-text: not a data name, text keys
            let name = at.text.get(&format!("trait.{id}")).to_lowercase();
            format!("{} {name}", share(c))
        })
        .collect();
    if !traits.is_empty() {
        notes.push(traits.join(", "));
    }
    notes
}

/// The pens `id` can go to.
fn moves(at: &At<'_>, id: AnimalId, buttons: &mut Buttons<'_>) -> PenSheet {
    let (sim, text) = (at.sim, at.text);
    let (content, world) = (&*sim.content, &sim.world);
    let a = &world.ranch.animals[&id];
    let fits = |&pen: &u8| pen != a.home && ranch::fits(content, world, pen, a.species);
    let rows = ranch::pens(world).filter(fits).map(|pen| {
        let holds = ranch::holds(world, pen);
        let (n, of) = (
            ranch::of_home(world, pen).count(),
            ranch::places(content, world, pen),
        );
        let go = Act::Do(RanchCmd::Move { animal: id, pen });
        let number = u16::from(pen) + 1;
        RowView {
            icon: at.face(a),
            title: at.say("ranch.pen_number", &[("n", &number)]),
            notes: vec![if holds.is_some() {
                at.say("ranch.places", &[("n", &n), ("of", &of)])
            } else {
                text.get("ranch.empty_pen")
            }],
            buttons: vec![buttons.add(text.get("ranch.move"), true, true, go)],
            ..RowView::default()
        }
    });
    let rows = rows.collect();
    let back = buttons.add(text.get("ranch.back"), true, false, Act::Mode(Mode::Look));
    PenSheet {
        title: at.say("ranch.move_where", &[("name", &at.name(a))]),
        rows,
        buttons: vec![back],
        ..PenSheet::default()
    }
}

/// Whether `item`, one of the page's buttons, is off.
pub fn off(view: &PensView, item: u32) -> bool {
    let sheet = &view.sheet;
    let rows = sheet.rows.iter().flat_map(|r| &r.buttons);
    let mut sheets = rows.chain(&sheet.buttons);
    let mut builds = view.homes.iter().filter_map(|h| h.build.as_ref());
    match item {
        item::ROUNDS => !view.rounds.enabled,
        item::FILL => !view.fill.enabled,
        item::BUILD => builds.any(|(_, b)| !b.enabled),
        _ => sheets.any(|b| b.hit == item && !b.button.enabled),
    }
}

/// What the pointer asks of the Pens tab this frame.
pub fn input(view: &PensView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    if hit.widget == widget::TAB {
        return vec![Intent::Tab(u8::try_from(hit.item).unwrap_or(u8::MAX))];
    }
    let act = (hit.widget == widget::RANCH).then(|| view.acts.get(&hit.item));
    let Some(act) = act.flatten() else {
        return Vec::new();
    };
    if !matches!(act, Act::Rounds(_) | Act::Stop) {
        // Another list, from its top.
        ui.side_scroll = 0;
    }
    if view.open.is_some() || matches!(act, Act::Pick(Pick::Book)) {
        // The book has its own list in the pens' place.
        ui.scrolls.remove(&ui.page);
    }
    let ranch = &mut ui.ranch;
    match act {
        Act::Pick(pick) => {
            *ranch = RanchUi {
                pick: Some(*pick),
                mode: Mode::Look,
            };
            Vec::new()
        }
        Act::Mode(mode) => {
            ranch.mode = *mode;
            Vec::new()
        }
        Act::Mate(id) => {
            *ranch = RanchUi {
                mode: Mode::Pair,
                ..RanchUi::of(*id)
            };
            Vec::new()
        }
        Act::Do(command) => {
            // What was asked is done: back to the animal, or to its pen.
            if let RanchCmd::Sell { .. } = command {
                ranch.pick = None;
            }
            ranch.mode = Mode::Look;
            vec![Intent::Run(Command::Ranch(command.clone()))]
        }
        Act::Rounds(action) => vec![Intent::Run(Command::Start {
            action: *action,
            target: None,
            until: Until::Due,
        })],
        Act::Stop => vec![Intent::Run(Command::Stop)],
        Act::Book(species) => vec![Intent::Coats(*species)],
        Act::CloseBook => {
            *ranch = RanchUi::default();
            Vec::new()
        }
        Act::Go(place) => {
            *ranch = RanchUi::default();
            // Its tab too, whatever the page was left on.
            vec![Intent::Go(place.clone()), Intent::Tab(place.tab)]
        }
    }
}

/// Whether so much waits that it is worth a look: a store half full, or a
/// birth or a tamed animal with no room.
pub fn waits(sim: &Sim) -> bool {
    let (content, world) = (&*sim.content, &sim.world);
    let open = work::waiting(content, world);
    let mut stores = herd::waiting(content, world);
    let half =
        stores.any(|(_, _, item, _, full)| full >= 500 && open.iter().any(|(own, _)| *own == item));
    let now = world.now.0;
    let mut young = world.ranch.animals.values();
    let mut won = world.ranch.trust.iter();
    half || young.any(|a| a.carrying.as_ref().is_some_and(|l| l.due <= now))
        || won.any(|(s, n)| *n >= content.species.get(*s).trust)
}

/// The news of an animal that was paired, born or came home: its words and its
/// icon.
/// None for any other event, and for one that is gone already.
pub fn news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<(String, String)> {
    let hatches = |id: &AnimalId| {
        let animal = sim.world.ranch.animals.get(id);
        animal.is_some_and(|a| sim.content.species.get(a.species).hatches)
    };
    let (id, key) = match event {
        // check-text: not player text, text keys
        Event::Ranch(RanchEvent::Born { animal }) if hatches(animal) => (*animal, "ranch.hatched"),
        Event::Ranch(RanchEvent::Born { animal }) => (*animal, "ranch.born"),
        Event::Ranch(RanchEvent::Joined { animal }) => (*animal, "ranch.joined"),
        Event::Ranch(RanchEvent::Paired { mother }) if hatches(mother) => {
            (*mother, "ranch.brooding")
        }
        Event::Ranch(RanchEvent::Paired { mother }) => (*mother, "ranch.paired"),
        _ => return None,
    };
    let (name, what, icon) = called(sim, id, text)?;
    let words = [("name", &name as _), ("what", &what.to_lowercase() as _)];
    Some((text.ctx().text_with(key, &words), icon))
}

/// The beast that goes along to fights, for the page of the fight.
pub fn beside(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<BesideView> {
    let (content, world) = (&*sim.content, &sim.world);
    let (id, animal, def) = beside::beast(content, world)?;
    let (name, what, icon) = called(sim, id, text)?;
    let strike = beside::strike_of(content, world, (animal, def), beside::NO_GUARD);
    let (lo, hi) = strike.damage;
    let damage = super::combat::range((lo.0.into(), hi.0.into()), text, fmt);
    let every = fmt.duration_steps(strike.every.into());
    let words = [
        ("name", &name as _),
        ("what", &what.to_lowercase() as _),
        ("damage", &damage as _),
        ("every", &every as _),
    ];
    let words = text.ctx().text_with("ranch.beside", &words);
    Some(BesideView {
        name,
        icon: IconRef::new(icon),
        words,
        id,
    })
}

/// The name of animal `id`, what it is, and its icon.
pub fn called(sim: &Sim, id: AnimalId, text: &Text<'_>) -> Option<(String, String, String)> {
    let animal = sim.world.ranch.animals.get(&id)?;
    let at = At {
        sim,
        text,
        fmt: Fmt::of(text.ctx()),
    };
    Some((at.name(animal), at.what(animal), at.face(animal).id))
}

/// How far the taming `def` has come, in words; none for other work.
pub fn trust(
    sim: &Sim,
    def: &rules::content::kinds::action::ActionDef,
    text: &Text<'_>,
) -> Option<String> {
    let species = def.herd.as_ref()?.tames?;
    let (won, need) = breed::trust(&sim.content, &sim.world, species);
    if won < need {
        let words = [("n", &won as _), ("of", &need as _)];
        return Some(text.ctx().text_with("ranch.trust", &words));
    }
    let beast = sim.content.species.get(species).beast.is_some();
    Some(text.get(if beast {
        "ranch.waits_den"
    } else {
        "ranch.waits_pen"
    }))
}
