//! The Discover tab (ticket 0413, `docs/design/food-and-cooking.md` §5): the
//! last tab of a page with recipes to find. On the left what the player holds
//! that goes in some dish not found yet; on the right what to cook in, six
//! slots, and at once, for nothing, what the ingredients in them come to. The
//! next empty slot shows what the hint asks for, and a click there puts it in.
//! The rules work it out (`rules::kitchen::taste`); this says it in words.
//!
//! The page's other tabs are the workbench's ([`super::workbench`]).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use rules::content::kinds::action::{ActionKind, Input};
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::ids::SkillId;
use rules::kitchen::{self, Hint, KitchenCmd, Larder, SLOTS, Tasted, Vessel};
use rules::{ActionId, Command, ItemId, Refusal, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::need::{self, NeedView, Want};
use super::search::SearchBox;
use super::standing::Kept;
use super::{
    Place, action_icon, action_name, any_of, item_in_line, item_name, locked_away, refusal_text,
    running, source, workbench,
};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, PageView, TabView};

/// The trays in a row of what the player holds.
pub const COLS: usize = 5;

/// What the player put together, kept until they change it (not saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KitchenUi {
    /// What the player picked to cook in: its place in the content's
    /// `Book::vessels`. Until they pick one, the best for what is in the
    /// slots lights by itself.
    pub vessel: Option<usize>,
    /// What the last dish was cooked in, while its ingredients stay.
    pub stays: Option<usize>,
    /// The ingredients, in the order they went in.
    pub slots: Vec<ItemId>,
    /// The recipe just learned, by its action's id.
    pub last: Option<String>,
    /// Whether the slots or the vessel changed since the last Cook: what it
    /// made isn't of these ingredients.
    pub moved: bool,
    /// What the slots come to, kept while nothing it rests on changes.
    looked: Kept<Asked, Looked>,
}

/// What the player asks the slots: the vessel picked, the one the last dish
/// stays in, and what is in them.
type Asked = (Option<usize>, Option<usize>, Vec<ItemId>);

/// What the slots come to ([`chosen`]), and every item that goes in a dish
/// to find.
#[derive(Clone, Debug)]
struct Looked {
    at: usize,
    vessel: Vessel,
    tasted: Tasted,
    wanted: BTreeSet<ItemId>,
}

impl Looked {
    /// What `ui` asks comes to in `sim`'s world.
    fn at(sim: &Sim, ui: &KitchenUi) -> Looked {
        let (at, vessel, tasted) = chosen(sim, ui);
        Looked {
            at,
            vessel,
            tasted,
            wanted: kitchen::wanted_items(sim),
        }
    }
}

impl KitchenUi {
    /// What it asks.
    fn asked(&self) -> Asked {
        (self.vessel, self.stays, self.slots.clone())
    }

    /// The slots or the vessel change: what was cooked is of other
    /// ingredients.
    fn change(&mut self) {
        self.last = None;
        self.stays = None;
        self.moved = true;
    }
}

/// An ingredient the player holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct IngredientView {
    /// Its item, for its click (not shown).
    #[serde(skip)]
    pub item: u16,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many there are, short.
    pub count: String,
    /// Whether it is in a slot.
    pub used: bool,
    /// Whether it is what the hint asks for.
    pub hinted: bool,
    /// Whether adding it leads to no new dish.
    pub dead: bool,
}

/// Something to cook in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct VesselView {
    /// Its words, lit when it is the one picked, off without its tool.
    pub button: ButtonView,
    /// How many new dishes there are in it for what is in the slots, or the
    /// tool it needs.
    pub note: String,
    /// Whether there are any.
    pub any: bool,
    /// Why it is off, in full.
    pub why: Option<String>,
    /// What that is for want of, and where it is had: a click goes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
}

/// What the hint asks for, shown in the next empty slot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct GhostView {
    /// Its icon, or that of a thing of its kind.
    pub icon: IconRef,
    /// What a click puts in: the most there is of (none while there are
    /// none).
    #[serde(skip)]
    pub item: Option<u16>,
}

/// How what the ingredients come to is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Outcome {
    /// Nothing in, or nothing that leads anywhere.
    #[default]
    Nothing,
    /// Part of a new dish.
    Part,
    /// A new dish.
    New,
    /// One the player knows.
    Known,
    /// One is cooking.
    Cooking,
    /// One was just learned.
    Learned,
}

/// The Discover tab's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KitchenView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The search box's words: the search, or its hint.
    pub search: String,
    /// Whether the search box takes typing.
    pub searching: bool,
    /// The mark that clears the search, while there is one.
    pub search_clear: Option<String>,
    /// What the ingredients are, as a heading.
    pub have: String,
    /// The ingredients held, those in the slots and what goes with
    /// them first.
    pub trays: Vec<IngredientView>,
    /// What is said in their place when there are none.
    pub empty: Option<String>,
    /// The sheet's name.
    pub title: String,
    /// How many recipes are found of how many.
    pub found: String,
    /// What to cook in.
    pub vessels: Vec<VesselView>,
    /// What is in the slots, in order.
    pub slots: Vec<IngredientView>,
    /// What the next one could hold.
    pub ghost: Option<GhostView>,
    /// How what they come to is told.
    pub outcome: Outcome,
    /// The dish they come to, when the player may see it.
    pub dish: Option<IconRef>,
    /// What they come to, in words.
    pub says: String,
    /// More on it.
    pub more: String,
    /// Where a click on `more` goes.
    pub go: Option<Place>,
    /// What one uses up and how likely it works, or why it can't be cooked.
    pub cost: String,
    /// Whether `cost` says why not.
    pub lacking: bool,
    /// What that is for want of, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// The button that does it.
    pub main: ButtonView,
    /// What it asks for.
    #[serde(skip)]
    pub does: Option<Intent>,
    /// The other button, if there is one.
    pub other: Option<ButtonView>,
    /// What that one asks for: none empties the slots.
    #[serde(skip)]
    pub other_does: Option<Intent>,
    /// The attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
}

impl KitchenView {
    /// How many rows the trays take.
    pub fn rows(&self) -> usize {
        self.trays.len().div_ceil(COLS)
    }
}

/// The `BUTTON` items of the tab.
pub mod item {
    /// Cook, save, show or stop.
    pub const MAIN: u32 = 0;
    /// The button beside it.
    pub const OTHER: u32 = 1;
    /// Where to get what the hint asks for.
    pub const GO: u32 = 2;
    /// The first slot.
    pub const SLOT: u32 = 10;
    /// The first thing to cook in.
    pub const VESSEL: u32 = 20;
    /// The search box.
    pub const SEARCH: u32 = crate::pages::workbench::item::SEARCH;
}

/// Whether `page` lists recipes as a workbench does.
pub fn lists_recipes(page: &PageDef) -> bool {
    matches!(page.layout, PageLayout::Workbench | PageLayout::Kitchen)
}

/// Whether the tab `ui` shows does.
pub fn shows_recipes(sim: &Sim, ui: &UiState) -> bool {
    let layout = super::layout(sim, ui);
    matches!(layout, Some(PageLayout::Workbench | PageLayout::Kitchen))
}

/// The place of `page`'s Discover tab, after its tabs with recipes; none
/// for a page with nothing hidden.
pub fn tab(sim: &Sim, page: &PageDef) -> Option<u8> {
    let content = &sim.content;
    let mut hidden = content.kitchen.hidden.iter();
    let own = hidden.any(|&id| page.hosts.contains(&content.actions.get(id).skill));
    let place = || u8::try_from(super::tabs(sim, page).len()).ok();
    (page.layout == PageLayout::Kitchen && own)
        .then(place)
        .flatten()
}

/// Whether `ui` shows a Discover tab.
pub fn shown(sim: &Sim, ui: &UiState) -> bool {
    let page = super::page_of(sim, ui);
    page.is_some_and(|(_, page)| tab(sim, page).is_some_and(|tab| ui.tab() >= tab))
}

/// The Discover tab's own row of the page's tabs.
fn tab_view(text: &Text<'_>, current: bool) -> TabView {
    TabView {
        // check-text: not player text, the tab's id
        id: "discover".to_owned(),
        label: text.get("kitchen.tab"),
        current,
        closed: None,
        mark: String::new(),
    }
}

/// The body of the kitchen page `ui` shows: its recipes as a workbench, or
/// Discover.
pub fn page(sim: &Sim, ui: &UiState, text: &Text<'_>) -> PageView {
    if shown(sim, ui) {
        return PageView::Kitchen(Box::new(build(sim, ui, text)));
    }
    let mut bench = workbench::build(sim, ui, text);
    if let Some((_, page)) = super::page_of(sim, ui)
        && tab(sim, page).is_some()
    {
        let hidden = sim.content.kitchen.hidden.iter().copied();
        // One skill's dishes lie on several tabs: each counts its own.
        let mut tabs = page.tabs.iter();
        let shown = tabs.position(|t| bench.tabs.iter().any(|b| b.current && b.id == t.id));
        let left = hidden.filter(|&id| {
            let def = sim.content.actions.get(id);
            let own = page.hosts.contains(&def.skill) && super::tab_of(page, def) == shown;
            own && !kitchen::knows(&sim.content, &sim.world, id)
        });
        let left = left.count();
        let words = || text.ctx().text_with("bench.to_find", &[("n", &left)]);
        bench.to_find = (left > 0).then(words);
        bench.tabs.push(tab_view(text, false));
    }
    PageView::Workbench(bench)
}

/// What `ui` cooks in, and what the slots come to there: the vessel picked,
/// else, with something in, the usable one nearest a new dish, else the first
/// usable one. Until one is picked, what leads somewhere in any of them does.
fn chosen(sim: &Sim, ui: &KitchenUi) -> (usize, Vessel, Tasted) {
    let larder = Larder::of(sim);
    let all = sim.content.kitchen.vessels.iter().copied().enumerate();
    let usable = all.filter(|(_, v)| lacks(sim, *v).is_none());
    let taste = |vessel| kitchen::taste(sim, &larder, vessel, &ui.slots);
    let picked = usable
        .clone()
        .find(|(at, _)| ui.vessel.or(ui.stays) == Some(*at));
    if let Some((at, vessel)) = picked {
        return (at, vessel, taste(vessel));
    }
    let tasted: Vec<_> = usable.map(|(at, v)| (at, v, taste(v))).collect();
    let leads: BTreeSet<ItemId> = tasted.iter().flat_map(|t| &t.2.leads).copied().collect();
    let far = |tasted: &Tasted| match (tasted.new, &tasted.hint) {
        (Some(new), _) if sim.unlocked(new) => (0, None),
        (_, Some(hint)) => (1, Some(hint.far)),
        (Some(_), None) => (2, None),
        (None, None) => (3, None),
    };
    // The first of those as near, which with nothing in is the first.
    let best = tasted.into_iter().min_by_key(|(_, _, t)| far(t));
    let (at, vessel, mut tasted) = best.unwrap_or_else(|| (0, Vessel::NONE, taste(Vessel::NONE)));
    tasted.leads = leads;
    (at, vessel, tasted)
}

/// The skill whose work cooking in `vessel` is: that of the dish the slots of `ui`
/// come to there, else that of most dishes to find there. Its tool may be another
/// than a baker's or an alchemist's, who use a pan and a pot too.
pub fn skill(sim: &Sim, ui: &KitchenUi, vessel: Vessel) -> Option<SkillId> {
    let content = &sim.content;
    let of = |dish: ActionId| content.actions.get(dish).skill;
    if !ui.slots.is_empty() {
        let kept = ui.looked.get(&ui.asked(), sim);
        let (new, known) = kept.map_or_else(
            || {
                let (.., tasted) = chosen(sim, ui);
                (tasted.new, tasted.known)
            },
            |looked| (looked.tasted.new, looked.tasted.known),
        );
        if let Some(dish) = new.or(known) {
            return Some(of(dish));
        }
    }
    let mut dishes: BTreeMap<SkillId, usize> = BTreeMap::new();
    for &dish in &content.kitchen.hidden {
        if Vessel::of(content.actions.get(dish)) == vessel {
            *dishes.entry(of(dish)).or_default() += 1;
        }
    }
    let most = dishes
        .into_iter()
        .max_by_key(|&(skill, n)| (n, Reverse(skill)));
    most.map(|(skill, _)| skill)
}

/// Why nothing can be cooked in `vessel`, if so: its tool, or its fire.
fn lacks(sim: &Sim, vessel: Vessel) -> Option<Refusal> {
    let world = &sim.world;
    let tool = vessel.tool.filter(|&kind| {
        let best = rules::gear::best_tool(&sim.content, world, &world.bank, (kind, None));
        best.is_none()
    });
    let fire = vessel.station.filter(|&p| !sim.has_station(p));
    tool.map(Refusal::NoTool)
        .or_else(|| fire.map(Refusal::NoStation))
}

/// The words of `vessel`: its tool, else its fire.
// check-text: not a data name, text keys
fn vessel_name(sim: &Sim, vessel: Vessel, text: &Text<'_>) -> String {
    let content = &sim.content;
    match (vessel.tool, vessel.station) {
        (Some(kind), _) => {
            // The plain one's name, not the crude one's.
            let items = content.items.iter();
            let own = items.filter(|(_, d)| d.tool.as_ref().is_some_and(|t| t.kind == kind));
            let names = own.map(|(item, _)| item_name(content, item, text));
            names.min_by_key(String::len).unwrap_or_default()
        }
        (None, Some(p)) => text.get(&format!("project.{}", content.projects.get(p).id)),
        (None, None) => text.get("kitchen.no_fire"),
    }
}

/// Before the page is built: what has run out leaves its slot, and what the
/// rest come to is worked out if anything it rests on changed.
pub fn settle(sim: &Sim, ui: &mut KitchenUi) {
    ui.slots.retain(|&item| sim.world.bank.plain(item) > 0);
    let mut looked = std::mem::take(&mut ui.looked);
    looked.keep(ui.asked(), sim, || Looked::at(sim, ui));
    ui.looked = looked;
}

/// How many plain ones of `item` the player holds: no dish takes a rare one by
/// itself.
fn count(sim: &Sim, item: ItemId) -> u64 {
    sim.world.bank.plain(item)
}

/// The tray of `item`.
fn tray(sim: &Sim, item: ItemId, text: &Text<'_>, fmt: &Fmt) -> IngredientView {
    let held = i64::try_from(count(sim, item)).unwrap_or(i64::MAX);
    IngredientView {
        item: item.0,
        icon: IconRef::new(sim.content.items.get(item).icon.clone()),
        name: item_name(&sim.content, item, text),
        count: fmt.count(held),
        ..IngredientView::default()
    }
}

/// Whether `input` takes `item`.
fn takes(sim: &Sim, input: &Input, item: ItemId) -> bool {
    match input {
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => sim.content.items.get(item).tags.contains(tag),
    }
}

/// What `input` asks for, in words within a line (`any herb`, `sage`).
fn asked(sim: &Sim, input: &Input, text: &Text<'_>) -> String {
    match input {
        Input::Item { item, .. } => item_name(&sim.content, *item, text).to_lowercase(),
        Input::Tag { tag, .. } => any_of(&sim.content, *tag, text),
    }
}

/// What the player holds that goes in a dish to find and that `search` finds:
/// what is in the slots, what goes with it, then the rest, by kind and name.
// check-text: not a data name, the view's words in the player's language
fn trays(
    sim: &Sim,
    search: &SearchBox,
    (tasted, wanted): (&Tasted, &BTreeSet<ItemId>),
    slots: &[ItemId],
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<IngredientView> {
    let content = &sim.content;
    let kind = |item: ItemId| {
        let tags = content.items.get(item).tags.iter();
        let mut words = tags.filter_map(|t| {
            let key = format!("tag.{}", content.tags.name(*t));
            content.text.contains_key(&key).then(|| text.get(&key))
        });
        words.next()
    };
    let query = search.query.to_lowercase();
    let finds = |tray: &IngredientView| {
        let kind = kind(ItemId(tray.item)).unwrap_or_default();
        let line = format!("{}\n{kind}", tray.name).to_lowercase();
        query.split_whitespace().all(|word| line.contains(word))
    };
    // What is in a slot stays, though it goes in nothing else.
    let extra = slots.iter().filter(|item| !wanted.contains(item));
    let items = wanted.iter().chain(extra).copied();
    let held = items.filter(|&i| sim.world.bank.plain(i) > 0);
    let trays = held.map(|item| {
        let mut tray = tray(sim, item, text, fmt);
        tray.used = slots.contains(&item);
        // A new dish is told of first, and its hint isn't.
        let told = !tray.used && tasted.new.is_none();
        let hint = tasted.hint.as_ref().filter(|_| told);
        tray.hinted = hint.is_some_and(|h| takes(sim, &h.input, item));
        tray.dead = !tray.used && !tasted.leads.contains(&item);
        tray
    });
    let mut trays: Vec<IngredientView> = trays.filter(finds).collect();
    // With something in the slots, what goes with it comes first.
    trays.sort_by_cached_key(|tray| {
        let kind = kind(ItemId(tray.item));
        let goes = (!tray.used, !tray.hinted, tray.dead);
        (goes, kind.is_none(), kind, tray.name.clone())
    });
    trays
}

/// The hint's thing in the next empty slot.
fn ghost(sim: &Sim, hint: &Hint, tasted: &Tasted) -> GhostView {
    let fits = tasted.leads.iter().copied();
    let fits = fits.filter(|&i| takes(sim, &hint.input, i));
    let most = fits.max_by_key(|&i| (count(sim, i), std::cmp::Reverse(i)));
    let icon = most.map(|i| IconRef::new(sim.content.items.get(i).icon.clone()));
    let held = most.filter(|&i| count(sim, i) > 0);
    GhostView {
        icon: icon.unwrap_or_default(),
        item: held.map(|i| i.0),
    }
}

/// The page whose open work gathers the most kinds of what goes in a dish to
/// find.
fn gathered(sim: &Sim) -> Option<Place> {
    let content = &sim.content;
    let wanted = kitchen::wanted_items(sim);
    let gives = |page: &PageDef| {
        let actions = content.actions.iter();
        let own = actions.filter(|&(id, def)| {
            def.kind == ActionKind::Gather && page.hosts.contains(&def.skill) && sim.unlocked(id)
        });
        let gives = own.flat_map(|(_, def)| def.gives(content));
        let gives: BTreeSet<ItemId> = gives.filter(|i| wanted.contains(i)).collect();
        gives.len()
    };
    let pages = content.pages.iter().map(|(_, page)| (gives(page), page));
    let (most, page) = pages.max_by_key(|(n, _)| *n)?;
    (most > 0).then(|| Place {
        page: page.id.clone(),
        ..Place::default()
    })
}

/// Where the recipe of `action`, which is known, is listed.
fn listed(sim: &Sim, page: &PageDef, action: ActionId) -> Option<Intent> {
    let tabs = super::tabs(sim, page);
    let mut tabs = (0u8..).zip(&tabs);
    let (tab, _) = tabs.find(|(_, (_, actions))| actions.contains(&action))?;
    Some(Intent::Go(Place {
        page: page.id.clone(),
        tab,
        action: sim.content.actions.get(action).id.clone(),
    }))
}

/// The Discover tab of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> KitchenView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return KitchenView::default();
    };
    let (ctx, fmt) = (text.ctx(), Fmt::of(text.ctx()));
    let content = &sim.content;
    let slots = &ui.kitchen.slots;
    let kept = ui.kitchen.looked.get(&ui.kitchen.asked(), sim);
    let live;
    let looked = if let Some(looked) = kept {
        looked
    } else {
        live = Looked::at(sim, &ui.kitchen);
        &live
    };
    let (at, vessel, tasted) = (looked.at, looked.vessel, &looked.tasted);
    let known = (tasted, &looked.wanted);
    let trays = trays(sim, &ui.bench.search, known, slots, text, &fmt);
    let (known, all) = kitchen::found(content, &sim.world, page);
    let mut tabs = super::tab_views(sim, page, &super::tabs(sim, page), usize::MAX, text);
    tabs.push(tab_view(text, true));
    let off = |words: String| ButtonView {
        label: words,
        ..ButtonView::default()
    };
    let vessels = content.kitchen.vessels.iter().zip(&tasted.fits);
    let vessels = vessels.enumerate().map(|(n, (&vessel, &fits))| {
        let lacks = lacks(sim, vessel);
        let note = match (&lacks, fits) {
            // Its name says which.
            (Some(Refusal::NoTool(_)), _) => text.get("kitchen.no_vessel"),
            (Some(why), _) => refusal_text(sim, why, text),
            (None, 0) => text.get("kitchen.none"),
            (None, n) if slots.is_empty() => ctx.text_with("bench.to_find", &[("n", &n)]),
            (None, n) => ctx.text_with("kitchen.possible", &[("n", &n)]),
        };
        VesselView {
            button: ButtonView {
                label: vessel_name(sim, vessel, text),
                enabled: lacks.is_none(),
                lit: n == at,
            },
            note,
            any: fits > 0 && lacks.is_none(),
            lack: lacks.as_ref().and_then(|why| need::lack(sim, why, text)),
            why: lacks.map(|why| refusal_text(sim, &why, text)),
        }
    });
    let mut view = KitchenView {
        tabs,
        search: ui.bench.search.words(|| text.get("kitchen.search_hint")),
        searching: ui.bench.search.typing.is_some(),
        search_clear: ui.bench.search.mark(|| text.get("modal.close")),
        have: text.get("kitchen.have"),
        empty: (trays.is_empty() && known < all).then(|| {
            text.get(if ui.bench.search.query.is_empty() {
                "kitchen.no_food"
            } else {
                "kitchen.no_match"
            })
        }),
        title: text.get("kitchen.title"),
        found: ctx.text_with("kitchen.found", &[("known", &known), ("all", &all)]),
        vessels: vessels.collect(),
        slots: slots
            .iter()
            .map(|&item| tray(sim, item, text, &fmt))
            .collect(),
        trays,
        main: off(text.get("kitchen.cook")),
        other: (!slots.is_empty()).then(|| ButtonView {
            enabled: true,
            ..off(text.get("kitchen.clear"))
        }),
        ..KitchenView::default()
    };
    tell(&mut view, sim, page, &ui.kitchen, tasted, vessel, text);
    if known == all && view.outcome == Outcome::Nothing {
        view.says = text.get("kitchen.all");
        view.more = String::new();
    }
    view
}

/// Says in `view` what the slots of `ui` come to in `vessel`, which `tasted`
/// says, and what its buttons do.
fn tell(
    view: &mut KitchenView,
    sim: &Sim,
    page: &PageDef,
    ui: &KitchenUi,
    tasted: &Tasted,
    vessel: Vessel,
    text: &Text<'_>,
) {
    let (ctx, content) = (text.ctx(), &sim.content);
    let button = |key: &str| ButtonView {
        label: text.get(key),
        enabled: true,
        lit: true,
    };
    let cooking = running(sim).filter(|(a, _)| !kitchen::knows(content, &sim.world, *a));
    if let Some((_, progress)) = cooking {
        view.outcome = Outcome::Cooking;
        view.says = text.get("kitchen.cooking");
        view.more = text.get(if sim.world.back.is_idle() {
            "kitchen.cooking_more"
        } else {
            "kitchen.cooking_back"
        });
        view.progress = Some(progress);
        view.main = ButtonView {
            lit: false,
            ..button("pages.stop")
        };
        view.does = Some(Intent::Run(Command::Stop));
        view.other = None;
        return;
    }
    let last = ui.last.as_ref().and_then(|id| content.actions.find(id));
    if let Some(new) = tasted.new {
        new_dish(view, sim, page, new, (vessel, &ui.slots), text);
    } else if let Some(known) = tasted.known.filter(|_| last.is_none()) {
        let def = content.actions.get(known);
        view.outcome = Outcome::Known;
        view.dish = Some(action_icon(content, def));
        view.says = ctx.text_with("kitchen.known", &[("dish", &action_name(def, text))]);
        view.main = button("kitchen.show");
        view.does = listed(sim, page, known);
    } else if tasted.hint.is_some() {
        view.outcome = Outcome::Part;
    } else if ui.slots.is_empty() {
        view.says = text.get("kitchen.start");
        view.more = text.get("kitchen.start_more");
        if view.trays.is_empty() && view.search_clear.is_none() {
            view.go = gathered(sim);
            let from = view.go.as_ref().map(|place| {
                let page = text.get(&format!("page.{}", place.page));
                ctx.text_with("kitchen.get_some", &[("page", &page)])
            });
            view.more = from.unwrap_or_default();
        }
    } else if tasted.fits.iter().any(|n| *n > 0) {
        view.says = text.get("kitchen.elsewhere");
        view.more = text.get("kitchen.elsewhere_more");
    } else {
        view.says = text.get("kitchen.nothing");
    }
    if let Some(hint) = tasted.hint.as_ref().filter(|_| tasted.new.is_none()) {
        tell_hint(view, sim, page, hint, tasted, text);
    }
    if let Some((id, def)) = last {
        view.outcome = Outcome::Learned;
        view.dish = Some(action_icon(content, def));
        view.says = ctx.text_with("kitchen.learned", &[("dish", &action_name(def, text))]);
        let show = button("kitchen.show");
        view.go = None;
        if tasted.new.is_some() {
            view.more = text.get("kitchen.another");
            view.other = Some(ButtonView { lit: false, ..show });
            view.other_does = listed(sim, page, id);
        } else {
            let food = def.outputs.first();
            let food = food.and_then(|o| content.items.get(o.item).food.as_ref());
            view.more =
                food.map_or_default(|f| super::food::short(&sim.content, f, text, &Fmt::of(ctx)));
            view.main = show;
            view.does = listed(sim, page, id);
        }
    }
}

/// The name of `place` on `page`'s sheet: one of its own tabs by its name;
/// with the level its work needs, while the player hasn't it.
fn place_name(
    view: &KitchenView,
    sim: &Sim,
    page: &PageDef,
    place: &Place,
    text: &Text<'_>,
) -> String {
    let name = match view.tabs.get(usize::from(place.tab)) {
        Some(tab) if place.page == page.id => tab.label.clone(),
        _ => text.get(&format!("page.{}", place.page)),
    };
    let work = sim.content.actions.find(&place.action);
    match work.filter(|(id, _)| !sim.unlocked(*id)) {
        Some((_, def)) => {
            let level = super::needs_level(def).whole();
            text.ctx()
                .text_with("kitchen.from_level", &[("page", &name), ("level", &level)])
        }
        None => name,
    }
}

/// Says in `view` what `hint` asks for, shows it in the next slot, and says
/// where to get it when there is none.
fn tell_hint(
    view: &mut KitchenView,
    sim: &Sim,
    page: &PageDef,
    hint: &Hint,
    tasted: &Tasted,
    text: &Text<'_>,
) {
    let (ctx, content) = (text.ctx(), &sim.content);
    let ghost = ghost(sim, hint, tasted);
    let what = asked(sim, &hint.input, text);
    let words = |key: &str| ctx.text_with(key, &[("what", &what)]);
    let known = view.outcome == Outcome::Known;
    if !known {
        view.says = words("kitchen.hint");
    }
    if ghost.item.is_some() {
        view.more = if known {
            words("kitchen.hint_other")
        } else {
            text.get("kitchen.hint_more")
        };
    } else {
        let mut from = match &hint.input {
            Input::Item { item, .. } => vec![*item],
            Input::Tag { tag, .. } => {
                let of = content.items_with_tag.get(tag);
                of.cloned().unwrap_or_default()
            }
        };
        // One of the kind is in already: it takes another.
        let all = from.len();
        from.retain(|i| !view.slots.iter().any(|slot| slot.item == i.0));
        let another = from.len() < all;
        view.go = source(sim, &from);
        let page = view
            .go
            .as_ref()
            .map(|p| place_name(view, sim, page, p, text));
        let [some, none] = match (known, another) {
            (true, _) => ["kitchen.hint_other_get", "kitchen.hint_other_none"],
            (false, true) => ["kitchen.get_other", "kitchen.have_no_other"],
            (false, false) => ["kitchen.get", "kitchen.have_none"],
        };
        view.more = match page {
            Some(page) => ctx.text_with(some, &[("what", &what), ("page", &page)]),
            None => words(none),
        };
    }
    view.ghost = (view.slots.len() < SLOTS).then_some(ghost);
}

/// Says in `view` that `items` make the new dish `new` in `vessel`: what one
/// uses and how likely it works, or what it still wants.
fn new_dish(
    view: &mut KitchenView,
    sim: &Sim,
    page: &PageDef,
    new: ActionId,
    (vessel, items): (Vessel, &[ItemId]),
    text: &Text<'_>,
) {
    let (ctx, content) = (text.ctx(), &sim.content);
    let fmt = Fmt::of(ctx);
    let items = items.to_vec();
    view.outcome = Outcome::New;
    view.says = text.get("kitchen.new");
    let amounts = kitchen::amounts(content, new, &items);
    let words = |(item, count): &(ItemId, u32)| {
        let name = item_name(content, *item, text).to_lowercase();
        ctx.text_with("kitchen.amount", &[("count", count), ("item", &name)])
    };
    let uses: Vec<String> = amounts.iter().map(words).collect();
    if !sim.unlocked(new) {
        let missing = sim.plan(new, None).ok().map(|plan| plan.missing);
        let why = missing.and_then(|all| all.into_iter().next());
        view.more = text.get("kitchen.hard");
        view.lack = why
            .as_ref()
            .and_then(|why| need::lack_of(sim, why, content.actions.get(new).skill, text));
        view.cost = why.map_or_default(|why| refusal_text(sim, &why, text));
        view.lacking = true;
        view.main = ButtonView {
            label: text.get("kitchen.save"),
            enabled: true,
            lit: true,
        };
        view.does = Some(Intent::Run(Command::Kitchen(KitchenCmd::Learn {
            vessel,
            items,
        })));
        return;
    }
    view.more = text.get("kitchen.new_more");
    let bank = &sim.world.bank;
    let mut few = amounts.iter().zip(&uses);
    let few = few.find(|((item, n), _)| bank.pick_item(*item, u64::from(*n), None).is_none());
    let cook = Command::Kitchen(KitchenCmd::Cook { vessel, items });
    // It is there, but locked: no more of it is wanted.
    let kept = few.map(|((item, _), _)| Refusal::NoInputs(*item));
    let kept = kept.filter(|lacks| locked_away(sim, lacks).is_some());
    if let Some(((item, _), _)) = few.filter(|_| kept.is_none()) {
        view.go = source(sim, &[*item]);
        if let Some(place) = &view.go {
            let from = place_name(view, sim, page, place, text);
            view.more = ctx.text_with("kitchen.get_more", &[("page", &from)]);
        }
    }
    view.lack = few.map(|((item, _), _)| need::plain(sim, Want::Item(*item), true, text));
    let few = few.map(|(_, words)| ctx.text_with("kitchen.few", &[("what", words)]));
    let kept = kept.map(|lacks| refusal_text(sim, &lacks, text));
    let why = kept.or(few).or_else(|| {
        let missing = sim.plan(new, None).map_or_default(|plan| plan.missing);
        let mut other = missing.iter();
        let other = other.find(|w| {
            !matches!(
                w,
                Refusal::NoInputs(_) | Refusal::NoneOf(_) | Refusal::NoneAllowed(..)
            )
        });
        view.lack = other.and_then(|why| need::lack(sim, why, text));
        other.map(|why| refusal_text(sim, why, text))
    });
    view.lacking = why.is_some();
    view.cost = why.unwrap_or_else(|| {
        let plan = sim.plan(new, None).ok();
        let uses = uses.join(", ");
        let chance = fmt.chance(plan.as_ref().map_or(0, |plan| plan.chance.0));
        let mut words = vec![("what", &uses as _), ("chance", &chance as _)];
        let Some(helps) = plan.and_then(|plan| plan.ware) else {
            return ctx.text_with("kitchen.uses", &words);
        };
        let ware = item_in_line(content, helps.key.item, text);
        let adds = fmt.ql(helps.adds.0);
        words.extend([("ware", &ware as _), ("adds", &adds as _)]);
        ctx.text_with("kitchen.uses_ware", &words)
    });
    view.main.enabled = !view.lacking;
    view.main.lit = !view.lacking;
    view.does = (!view.lacking).then_some(Intent::Run(cook));
}

/// Puts `item` in the next free slot, or takes it out if it is in one, and
/// shows the trays from the first: what goes with it is there.
fn toggle(ui: &mut UiState, item: ItemId) {
    ui.scrolls.remove(&ui.page);
    ui.kitchen.change();
    let slots = &mut ui.kitchen.slots;
    if let Some(at) = slots.iter().position(|i| *i == item) {
        slots.remove(at);
    } else if slots.len() < SLOTS {
        slots.push(item);
    }
}

/// What the pointer asks of the Discover tab this frame.
pub fn input(view: &KitchenView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if ui.bench.search.pointer(pointer, item::SEARCH) {
        ui.scrolls.remove(&ui.page);
    }
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    if let Some(tray) = item_of(pointer.clicked, widget::SLOT).and_then(|n| view.trays.get(n)) {
        toggle(ui, ItemId(tray.item));
        // It was looked for and found: now what goes with it.
        ui.bench.search = SearchBox::default();
        return Vec::new();
    }
    let pressed = pointer.clicked.filter(|hit| hit.widget == widget::BUTTON);
    let Some(pressed) = pressed.map(|hit| hit.item) else {
        return Vec::new();
    };
    let place = |first: u32| usize::try_from(pressed.checked_sub(first)?).ok();
    let slot = place(item::SLOT).filter(|n| *n < SLOTS);
    let vessel = place(item::VESSEL).filter(|n| *n < view.vessels.len());
    match pressed {
        // Off, it leaves what it says of the last dish.
        item::MAIN if view.does.is_some() => {
            ui.kitchen.moved = false;
            let lit = view.vessels.iter().position(|v| v.button.lit);
            ui.kitchen.stays = lit;
            return view.does.iter().cloned().collect();
        }
        item::OTHER if view.other_does.is_some() => {
            return view.other_does.iter().cloned().collect();
        }
        item::OTHER => {
            ui.kitchen.slots.clear();
            ui.kitchen.change();
        }
        item::GO => return view.go.iter().map(workbench::visit).collect(),
        _ => {}
    }
    if let Some(n) = slot {
        let ghost = view.ghost.as_ref().filter(|_| n == view.slots.len());
        let own = view.slots.get(n).map(|tray| tray.item);
        if let Some(item) = own.or_else(|| ghost.and_then(|g| g.item)) {
            toggle(ui, ItemId(item));
        }
    }
    if let Some(n) = vessel.filter(|&n| view.vessels[n].button.enabled) {
        ui.kitchen.vessel = Some(n);
        ui.kitchen.change();
    }
    Vec::new()
}
