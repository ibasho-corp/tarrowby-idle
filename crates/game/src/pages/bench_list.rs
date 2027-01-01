//! A workbench's recipe list when it is long (ticket 0412): which recipes
//! the search and the filters keep, and in what order. A tab with more
//! than [`LONG`] recipes has a search box, a button for what can be made
//! now, one for the order, and one for a kind of ingredient; a shorter tab
//! lists everything, by level.
//!
//! A long tab that makes its things in several metals lists one metal at a
//! time, by what it makes and not by its name ([`metals`], tickets 0665 and 0712).
//!
//! The same work on several materials is one entry (`ActionDef::one_of`, ticket 0768): the
//! list has one row of it, that of the material [`shown_of`] says ([`super::one_of`]).
//!
//! What is kept is worked out from the content's own rows, so a list of
//! hundreds costs little; only [`BenchUi::can_make`] plans each recipe
//! ([`makeable`]).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use rules::content::Content;
use rules::content::kinds::action::{ActionDef, Input};
use rules::content::kinds::item::FoodDef;
use rules::content::kinds::material::MaterialClass;
use rules::ids::{MaterialId, TagId};
use rules::state::Pick;
use rules::units::{Mult, Ql};
use rules::{ActionId, ItemId, Refusal, Sim, body};

use crate::shell::intent::PageRef;
use crate::shell::state::UiState;
use crate::text::Text;

use super::search::SearchBox;
use super::standing::Kept;
use super::{action_name, item_name, running, workbench};

/// The most recipes a tab has without the search and the filters.
pub const LONG: usize = 12;
/// The rows of cells a long list's recipe takes.
pub const LONG_ROW: i32 = 2;
/// The rows of cells over a long list, for its buttons.
pub const FILTER_ROWS: i32 = 2;
/// The rows of cells under it, for its count.
pub const COUNT_ROWS: i32 = 1;
/// The quality dishes are compared at by how nourishing they are.
pub const FAIR: Ql = Ql(50 * Ql::SCALE);

/// The rows of cells a recipe takes in a list of `count`: taller while
/// they all fit.
pub const fn row_cells(count: usize) -> i32 {
    match count {
        0..=6 => 4,
        7..=LONG => 3,
        _ => LONG_ROW,
    }
}

/// How many recipes a tab of `count` shows at once in `cells` rows of
/// cells, those under the page's tabs.
pub fn shown_at_once(count: usize, cells: i32) -> usize {
    let round = if count > LONG {
        FILTER_ROWS + COUNT_ROWS
    } else {
        // Where some are still to find, a line says so.
        COUNT_ROWS
    };
    usize::try_from((cells - round) / row_cells(count)).unwrap_or(0)
}

/// What a long list is ordered by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// The level each needs, the lowest first.
    #[default]
    Level,
    /// How nourishing the dish is, the most first; the rest likewise.
    Nourishment,
    /// Its carbs.
    Carbs,
    /// Its protein.
    Protein,
    /// Its fat.
    Fat,
    /// Its vitamins.
    Vitamins,
}

impl Order {
    /// Every one, as the menu lists them; all but the first are of food.
    pub const ALL: [Order; 6] = [
        Order::Level,
        Order::Nourishment,
        Order::Carbs,
        Order::Protein,
        Order::Fat,
        Order::Vitamins,
    ];

    /// Its words' text key.
    // check-text: not player text, text keys
    pub const fn key(self) -> &'static str {
        match self {
            Order::Level => "bench.order.level",
            Order::Nourishment => "bench.order.nourishment",
            Order::Carbs => "bench.order.carbs",
            Order::Protein => "bench.order.protein",
            Order::Fat => "bench.order.fat",
            Order::Vitamins => "bench.order.vitamins",
        }
    }

    /// How much of it what `def` makes has; none for what has none of it,
    /// and by level.
    pub fn of(self, content: &Content, def: &ActionDef) -> Option<Mult> {
        let food = food(content, def)?;
        let much = match self {
            Order::Level => return None,
            Order::Nourishment => body::nourishment(&content.tuning.body.meal, food, FAIR),
            Order::Carbs => food.carbs,
            Order::Protein => food.protein,
            Order::Fat => food.fat,
            Order::Vitamins => food.vitamins,
        };
        (much > Mult::ZERO).then_some(much)
    }
}

/// The food `def` makes, if it makes one.
pub fn food<'a>(content: &'a Content, def: &ActionDef) -> Option<&'a FoodDef> {
    let made = def.outputs.first()?;
    content.items.get(made.item).food.as_ref()
}

/// A menu open under its button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchMenu {
    /// What to order by.
    Order,
    /// Which kind of ingredient.
    Uses,
    /// Which metal the things made are of.
    Metal,
    /// Which quality the craft shown uses ([`super::picks`]).
    Quality,
    /// Which trap is used in a fight ([`super::traps`]).
    Trap,
    /// For which foes one is.
    TrapFrom,
    /// At how many wounds the character steps back ([`super::step_back`]).
    StepBack,
}

/// What the player asked of the workbenches' lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BenchUi {
    /// The rare units chosen for a recipe, by its action's id.
    pub rare: Option<(String, rules::rarity::Picked)>,
    /// How often the next of the rare units were asked for.
    pub turned: usize,
    /// The search.
    pub search: SearchBox,
    /// Whether only what can be made now is listed.
    pub can_make: bool,
    /// The order.
    pub order: Order,
    /// The kind of ingredient the recipes listed take.
    pub uses: Option<TagId>,
    /// The metal the player chose to list the things of, or all of them; until
    /// then the best one that is mostly open is listed.
    pub metal: Option<Option<MaterialId>>,
    /// The metal listed on the tab shown, once it is settled ([`settle`]).
    pub listed: Option<Option<MaterialId>>,
    /// The menu open.
    pub menu: Option<BenchMenu>,
    /// The recipe picked on each page's tab, by its action's id.
    pub picked: BTreeMap<(PageRef, u8), String>,
    /// The recipe last picked of each entry that has several, by the entry's id.
    pub last: BTreeMap<String, String>,
    /// The recipe the pointer went down on, by its action's id: the list may
    /// move under it before it comes up.
    pub pressed: Option<String>,
    /// Whether the list is to scroll to the recipe picked.
    pub reveal: bool,
    /// What the search finds, kept while the same is looked for.
    found: Kept<Looking, Vec<ActionId>>,
    /// Which of the recipes can be made, kept while the player has and can
    /// do the same.
    able: Kept<Vec<ActionId>, BTreeSet<ActionId>>,
}

/// What a search looks for: its words, among these recipes, in a language.
type Looking = (String, Vec<ActionId>, String);

/// The search `query` among `actions` in `text`'s language.
fn looking(actions: &[ActionId], query: &str, text: &Text<'_>) -> Looking {
    let lang = text.ctx().effective_lang().to_string();
    (query.to_owned(), actions.to_vec(), lang)
}

impl BenchUi {
    /// Another tab or page is shown: what was looked for here isn't there.
    pub fn leave(&mut self) {
        self.search = SearchBox::default();
        self.uses = None;
        self.listed = None;
        self.menu = None;
        self.reveal = true;
    }

    /// Lists every recipe again, by level; of a tab of several metals those of the one it
    /// begins with.
    pub fn clear(&mut self) {
        self.leave();
        self.can_make = false;
        self.order = Order::Level;
        self.metal = None;
    }

    /// Lists the things of `metal`, or all, here and from now on.
    pub fn list_metal(&mut self, metal: Option<MaterialId>) {
        self.metal = Some(metal);
        self.listed = self.metal;
    }

    /// The one metal whose things a list of `actions` has; none lists them all. A
    /// search looks through every metal until the player chose one.
    pub fn one_metal(&self, content: &Content, actions: &[ActionId]) -> Option<MaterialId> {
        let listed = self.listed.flatten()?;
        let search = self.metal != self.listed && !self.search.query.is_empty();
        (!search && metals(content, actions).contains(&listed)).then_some(listed)
    }

    /// Whether a list in `order` ([`order`]) isn't the whole of it by level.
    pub fn filters(&self, order: Order) -> bool {
        let searched = !self.search.query.trim().is_empty();
        searched || self.can_make || self.uses.is_some() || order != Order::Level
    }
}

/// The page and tab `ui` shows, as [`BenchUi::picked`] names them.
pub fn place(ui: &UiState) -> (PageRef, u8) {
    (ui.page.clone(), ui.tab())
}

/// How many entries a list of `actions` has: those of one entry are one.
pub fn entries(content: &Content, actions: &[ActionId]) -> usize {
    let mut seen = BTreeSet::new();
    let of = actions.iter().map(|&a| &content.actions.get(a).one_of);
    of.filter(|of| of.as_ref().is_none_or(|entry| seen.insert(entry)))
        .count()
}

/// Whether `a` and `b` share an entry, or are one recipe.
pub fn same_entry(content: &Content, a: ActionId, b: ActionId) -> bool {
    let of = |action| content.actions.get(action).one_of.as_ref();
    a == b || (of(a).is_some() && of(a) == of(b))
}

/// Those of `actions` in the entry of `action`: itself alone if it has none.
pub fn members(content: &Content, actions: &[ActionId], action: ActionId) -> Vec<ActionId> {
    let all = actions.iter().copied();
    all.filter(|&a| same_entry(content, a, action)).collect()
}

/// Which of the `members` of an entry its row and its sheet show: the one picked, else
/// the one that runs, else the last one picked, else the best that is open and whose
/// material is held, else the first.
pub fn shown_of(sim: &Sim, members: &[ActionId], ui: &BenchUi) -> Option<ActionId> {
    let first = members.first().copied()?;
    let def = |action| sim.content.actions.get(action);
    let Some(entry) = &def(first).one_of else {
        return Some(first);
    };
    let named = |id: &String| members.iter().copied().find(|&a| def(a).id == *id);
    let run = || {
        let (action, _) = running(sim)?;
        members.contains(&action).then_some(action)
    };
    let held = |&action: &ActionId| {
        let first = def(action).inputs.first();
        first.is_some_and(|input| workbench::held(sim, action, input, Pick::Best) > 0)
    };
    let best = || {
        let all = members.iter().copied();
        let open = all.filter(|a| sim.unlocked(*a) && held(a));
        open.max_by_key(|&a| def(a).difficulty)
    };
    let picked = ui.picked.values().find_map(named);
    let picked = picked.or_else(run);
    let picked = picked.or_else(|| ui.last.get(entry).and_then(named));
    picked.or_else(best).or(Some(first))
}

/// `kept` with one recipe of each entry, where the first of it is.
fn fold(sim: &Sim, kept: &[ActionId], ui: &BenchUi) -> Vec<ActionId> {
    let content = &sim.content;
    let mut seen = BTreeSet::new();
    let rows = kept.iter().copied().filter(|&action| {
        let of = content.actions.get(action).one_of.as_ref();
        of.is_none_or(|entry| seen.insert(entry))
    });
    rows.filter_map(|action| shown_of(sim, &members(content, kept, action), ui))
        .collect()
}

/// The kinds of ingredient `actions` take, those most take first: each that
/// has words, asked for as a kind or by a thing of it.
pub fn kinds(content: &Content, actions: &[ActionId]) -> Vec<TagId> {
    let mut asked: BTreeMap<TagId, usize> = BTreeMap::new();
    for &action in actions {
        let mut own: BTreeSet<TagId> = BTreeSet::new();
        for input in &content.actions.get(action).inputs {
            match input {
                Input::Tag { tag, .. } => own.extend([*tag]),
                Input::Item { item, .. } => own.extend(&content.items.get(*item).tags),
            }
        }
        for tag in own {
            *asked.entry(tag).or_default() += 1;
        }
    }
    let mut kinds: Vec<(Reverse<usize>, TagId)> = asked
        .into_iter()
        .filter(|(tag, _)| {
            let words = format!("tag.{}", content.tags.name(*tag));
            content.text.contains_key(&words)
        })
        .map(|(tag, n)| (Reverse(n), tag))
        .collect();
    kinds.sort_unstable();
    kinds.into_iter().map(|(_, tag)| tag).collect()
}

/// The metals the things of a tab's `actions` are made of, by the level each
/// begins at. None on a tab that doesn't make several things each in several
/// metals: a smelter's lumps are one of each, and all belong in one list.
pub fn metals(content: &Content, actions: &[ActionId]) -> Vec<MaterialId> {
    if entries(content, actions) <= LONG {
        return Vec::new();
    }
    let mut made: BTreeMap<MaterialId, usize> = BTreeMap::new();
    for metal in actions.iter().filter_map(|&a| made_of(content, a)) {
        *made.entry(metal).or_default() += 1;
    }
    if made.values().filter(|&&n| n > 1).count() < 2 {
        return Vec::new();
    }
    let mut metals: Vec<MaterialId> = Vec::new();
    // They come by level.
    for metal in actions.iter().filter_map(|&a| metal_of(content, a)) {
        if !metals.contains(&metal) {
            metals.push(metal);
        }
    }
    metals
}

/// The metal `item` is of.
fn metal(content: &Content, item: ItemId) -> Option<MaterialId> {
    let metal = content.items.get(item).material?;
    (content.materials.get(metal).class == MaterialClass::Metal).then_some(metal)
}

/// The metal of the thing `action` makes, where there is one of each metal.
fn made_of(content: &Content, action: ActionId) -> Option<MaterialId> {
    metal(content, content.actions.get(action).outputs.first()?.item)
}

/// The metal `action` is found under: of what it makes, else of the lump it
/// takes (a crown is only made of one metal, so the crown itself has none).
pub fn metal_of(content: &Content, action: ActionId) -> Option<MaterialId> {
    let lump = || {
        let lump = content.tags.get("lump")?;
        let inputs = content.actions.get(action).inputs.iter();
        let mut items = inputs.filter_map(|input| match input {
            Input::Item { item, .. } => Some(*item),
            Input::Tag { .. } => None,
        });
        let item = items.find(|&item| content.items.get(item).tags.contains(&lump))?;
        metal(content, item)
    };
    made_of(content, action).or_else(lump)
}

/// Whether `action` is listed under `metal`: what is of no metal (a cut gem, a
/// piece of dragonscale) is listed under each.
pub fn under(content: &Content, action: ActionId, metal: MaterialId) -> bool {
    metal_of(content, action).is_none_or(|of| of == metal)
}

/// The best metal of `metals` that at least half the recipes of `actions` are open
/// for, else the first: the first hammer of a metal doesn't put the rest away, nor
/// does a metal only one thing is made of.
fn best_metal(sim: &Sim, actions: &[ActionId], metals: &[MaterialId]) -> Option<MaterialId> {
    let open = |&metal: &MaterialId| {
        let own = actions.iter().copied();
        let own = own.filter(|&a| metal_of(&sim.content, a) == Some(metal));
        let (open, shut): (Vec<_>, Vec<_>) = own.partition(|&a| sim.unlocked(a));
        open.len() > 1 && open.len() >= shut.len()
    };
    let best = metals.iter().rev().copied().find(open);
    best.or(metals.first().copied())
}

/// Before the list of `actions` is built: settles which metal's things it has, as
/// the player chose, else of the recipe that runs, else of the best metal mostly open.
/// It holds until the player leaves, so the list never changes under the pointer.
fn settle_metal(sim: &Sim, ui: &mut BenchUi, actions: &[ActionId]) {
    if ui.listed.is_some() {
        return;
    }
    let metals = metals(&sim.content, actions);
    if metals.is_empty() {
        return;
    }
    let run = running(sim).map(|(action, _)| action);
    let run = run.filter(|action| actions.contains(action));
    let run = run.and_then(|action| metal_of(&sim.content, action));
    let own = || run.or_else(|| best_metal(sim, actions, &metals));
    // One chosen on another tab may not be among these.
    let chosen = ui
        .metal
        .filter(|of| of.is_none_or(|of| metals.contains(&of)));
    ui.listed = Some(chosen.unwrap_or_else(own));
}

/// Whether `def` takes `kind`, or a thing of that kind.
fn uses(content: &Content, def: &ActionDef, kind: TagId) -> bool {
    def.inputs.iter().any(|input| match input {
        Input::Tag { tag, .. } => *tag == kind,
        Input::Item { item, .. } => content.items.get(*item).tags.contains(&kind),
    })
}

/// Whether an attempt of `action` has all it needs. A full bank is no lack:
/// it is another matter than what to cook.
pub fn makeable(sim: &Sim, action: ActionId) -> bool {
    let plan = sim.plan(action, None);
    plan.is_ok_and(|p| p.missing.iter().all(|why| *why == Refusal::BankFull))
}

/// The recipes of `actions` that `query` finds: those with each of its
/// words in their name, their ingredients' or their kinds', and those that
/// take a thing of that name as one of a kind (`trout` finds what takes any
/// fish too).
fn search(content: &Content, actions: &[ActionId], query: &str, text: &Text<'_>) -> Vec<ActionId> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return actions.to_vec();
    }
    let found = |line: &str| words.iter().all(|word| line.contains(word));
    let items = content.items.iter().map(|(item, _)| item);
    let named = |&item: &ItemId| found(&item_name(content, item, text).to_lowercase());
    let named: Vec<ItemId> = items.filter(named).collect();
    let finds = |&action: &ActionId| {
        let def = content.actions.get(action);
        let mut line = action_name(def, text);
        if let Some(entry) = &def.one_of {
            line.push('\n');
            line.push_str(&text.get(&format!("entry.{entry}")));
        }
        for input in &def.inputs {
            line.push('\n');
            line.push_str(&match input {
                Input::Item { item, .. } => item_name(content, *item, text),
                Input::Tag { tag, .. } => text.get(&format!("tag.{}", content.tags.name(*tag))),
            });
        }
        found(&line.to_lowercase()) || named.iter().any(|&item| def.uses_up(content, item))
    };
    actions.iter().copied().filter(finds).collect()
}

/// The recipes of a tab's `actions` (by level) that `ui` lists, in its
/// order, one of each entry. A short tab lists them all.
pub fn kept(sim: &Sim, actions: &[ActionId], ui: &BenchUi, text: &Text<'_>) -> Vec<ActionId> {
    let content = &sim.content;
    if entries(content, actions) <= LONG {
        return fold(sim, actions, ui);
    }
    let def = |action| content.actions.get(action);
    let query = &ui.search.query;
    let found = ui.found.get(&looking(actions, query, text), sim);
    let mut kept = found.map_or_else(|| search(content, actions, query, text), Vec::clone);
    if let Some(kind) = ui.uses {
        kept.retain(|&a| uses(content, def(a), kind));
    }
    if let Some(metal) = ui.one_metal(content, actions) {
        kept.retain(|&a| under(content, a, metal));
    }
    let order = order(content, actions, ui);
    if order != Order::Level {
        let much = |a: &ActionId| order.of(content, def(*a));
        kept.retain(|a| much(a).is_some());
        // Stable: those with as much stay by level.
        kept.sort_by_cached_key(|a| Reverse(much(a)));
    }
    if ui.can_make {
        let run = running(sim).map(|(action, _)| action);
        let able = ui.able.get(&actions.to_vec(), sim);
        let can = |a| able.map_or_else(|| makeable(sim, a), |able| able.contains(&a));
        kept.retain(|&a| run == Some(a) || can(a));
    }
    fold(sim, &kept, ui)
}

/// The order `ui` lists `actions` in: a food's only where food is made.
pub fn order(content: &Content, actions: &[ActionId], ui: &BenchUi) -> Order {
    if feeds(content, actions) {
        ui.order
    } else {
        Order::Level
    }
}

/// Whether any of `actions` makes food.
pub fn feeds(content: &Content, actions: &[ActionId]) -> bool {
    let mut defs = actions.iter().map(|&a| content.actions.get(a));
    defs.any(|def| food(content, def).is_some())
}

/// The recipe to show first of a tab's `actions`, by level: on a long tab
/// the one that runs, else the highest that can be made now, else the
/// first; on a short one the first.
fn first_pick(sim: &Sim, actions: &[ActionId]) -> Option<ActionId> {
    let first = actions.first().copied();
    if entries(&sim.content, actions) <= LONG {
        return first;
    }
    let run = running(sim).map(|(action, _)| action);
    let run = run.filter(|action| actions.contains(action));
    let best = || actions.iter().rev().copied().find(|&a| makeable(sim, a));
    run.or_else(best).or(first)
}

/// Before the page is built: works out what a long tab's search finds and
/// what can be made, if anything they rest on changed.
fn look(sim: &Sim, ui: &mut BenchUi, actions: &[ActionId], text: &Text<'_>) {
    if entries(&sim.content, actions) <= LONG {
        return;
    }
    let query = &ui.search.query;
    if !query.trim().is_empty() {
        let asked = looking(actions, query, text);
        ui.found
            .keep(asked, sim, || search(&sim.content, actions, query, text));
    }
    if ui.can_make {
        ui.able.keep(actions.to_vec(), sim, || {
            let all = actions.iter().copied();
            all.filter(|&a| makeable(sim, a)).collect()
        });
    }
}

/// Before the page is built: picks a recipe on a tab with none picked yet,
/// and scrolls a list of `cells` rows of cells to the one picked when it
/// is asked to.
pub fn settle(sim: &Sim, ui: &mut UiState, text: &Text<'_>, cells: i32) {
    let place = place(ui);
    let Some((_, page)) = super::page_of(sim, ui) else {
        return;
    };
    let tabs = super::tabs(sim, page);
    let Some((_, actions)) = tabs.get(super::shown_tab(ui, tabs.len())) else {
        return;
    };
    look(sim, &mut ui.bench, actions, text);
    settle_metal(sim, &mut ui.bench, actions);
    // A recipe of another metal than those listed is no pick.
    let content = &sim.content;
    let of = |id: &String| metal_of(content, content.actions.find(id)?.0);
    let one = ui.bench.one_metal(content, actions);
    if let Some(metal) = one
        && let Some(of) = ui.bench.picked.get(&place).and_then(of)
        && of != metal
    {
        ui.bench.picked.remove(&place);
    }
    // The one of an entry that was picked is shown again, whatever is picked next.
    if let Some(id) = ui.bench.picked.get(&place)
        && let Some((_, def)) = content.actions.find(id)
        && let Some(entry) = &def.one_of
        && ui.bench.last.get(entry) != Some(id)
    {
        ui.bench.last.insert(entry.clone(), id.clone());
    }
    let new = !ui.bench.picked.contains_key(&place);
    if !new && !ui.bench.reveal {
        return;
    }
    ui.bench.reveal = false;
    let id = |action| &sim.content.actions.get(action).id;
    let listed: Vec<ActionId> = match one {
        Some(metal) => {
            let all = actions.iter().copied();
            all.filter(|&a| under(content, a, metal)).collect()
        }
        None => actions.clone(),
    };
    if new
        && let Some(first) = first_pick(sim, &listed)
        && let Some(first) = shown_of(sim, &members(content, &listed, first), &ui.bench)
    {
        ui.bench.picked.insert(place.clone(), id(first).clone());
    }
    let picked = ui.bench.picked.get(&place);
    let kept = kept(sim, actions, &ui.bench, text);
    let at = kept.iter().position(|&a| Some(id(a)) == picked);
    let shown = shown_at_once(entries(content, actions), cells);
    let from = usize::from(ui.scroll());
    if let Some(at) = at.filter(|at| !(from..from + shown).contains(at)) {
        // With some of what comes before it in sight.
        let first = at.saturating_sub(shown / 3);
        ui.scrolls
            .insert(place.0, u16::try_from(first).unwrap_or(u16::MAX));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rules::Command;
    use rules::content::fixtures;
    use rules::content::kinds::action::Req;
    use rules::event::Discard;
    use rules::ids::Table;
    use rules::state::{Rarity, Until};
    use rules::units::Pts;
    use shuyi::prelude::Ctx;

    use super::*;
    use crate::Data;
    use crate::pages::tabs;

    /// How many recipes [`many`] adds.
    const ADDED: u32 = 100;
    /// What they make, in turn, and what they take.
    const MAKES: [&str; 5] = ["bread", "steak", "nuts", "greens", "stew"];

    /// The rules' small content with a hundred made-up dishes on its second
    /// tab, `Dish 0` to `Dish 99`: a birch log, any log, an oak log and any
    /// plank, or nuts go into each in turn. Every tenth needs a level the
    /// one before it does.
    fn many(made: u32) -> Sim {
        let mut content = (*fixtures::with_food()).clone();
        let item = |id: &str| content.items.find(id).unwrap().0;
        let tag = |id: &str| content.tags.get(id).unwrap();
        let one = |item| Input::Item {
            item,
            count: 1,
            min_ql: None,
        };
        let any = |tag| Input::Tag {
            tag,
            count: 1,
            min_ql: None,
        };
        let takes = [
            vec![one(item("log_birch"))],
            vec![any(tag("log"))],
            vec![one(item("log_oak")), any(tag("plank"))],
            vec![one(item("nuts"))],
        ];
        let base = content.actions.find("sieve_stew").unwrap().1.clone();
        let added = (0..made).map(|n| {
            let mut def = base.clone();
            def.id = format!("dish_{n}");
            let level = Pts::points((n - n % 10) * 7 % 90);
            def.requires = vec![Req::Skill(def.skill, level)];
            def.inputs = takes[n as usize % takes.len()].clone();
            def.outputs[0].item = item(MAKES[n as usize % MAKES.len()]);
            (def.id.clone(), def)
        });
        let own = content.actions.iter();
        let own = own.map(|(_, def)| (def.id.clone(), def.clone()));
        let actions = Table::new(own.chain(added).collect::<Vec<_>>());
        content.actions = actions;
        content.index();
        let mut say = |key: String, words: String| content.text.insert(key, words);
        for n in 0..made {
            say(format!("action.dish_{n}"), format!("Dish {n}"));
        }
        say("tag.log".to_owned(), "Any log".to_owned());
        say("tag.plank".to_owned(), "Any plank".to_owned());
        Sim::new(Arc::new(content), 1)
    }

    /// The tab the dishes are on.
    fn tab() -> UiState {
        let mut ui = UiState::on(PageRef::Page("woodland".to_owned()));
        ui.tabs.insert(ui.page.clone(), 1);
        ui
    }

    fn game() -> Ctx<Data> {
        crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn actions(sim: &Sim) -> Vec<ActionId> {
        let (_, page) = sim.content.pages.find("woodland").unwrap();
        tabs(sim, page).swap_remove(1).1
    }

    /// The ids of what `ui` lists.
    fn listed(sim: &Sim, ui: &BenchUi) -> Vec<String> {
        let ctx = game();
        let text = Text::over(&ctx, &sim.content.text);
        let kept = kept(sim, &actions(sim), ui, &text);
        let id = |a: ActionId| sim.content.actions.get(a).id.clone();
        kept.into_iter().map(id).collect()
    }

    fn looking(query: &str) -> BenchUi {
        BenchUi {
            search: SearchBox {
                query: query.to_owned(),
                typing: None,
            },
            ..BenchUi::default()
        }
    }

    fn give(sim: &mut Sim, id: &str, n: u64) {
        let item = sim.content.items.find(id).unwrap().0;
        sim.world.bank.put(item, Rarity::Common, n, FAIR);
    }

    fn level(sim: &mut Sim, points: u32) {
        let skill = sim.content.skills.find("carpentry").unwrap().0;
        sim.world.skills[usize::from(skill.0)] = Pts::points(points);
    }

    /// The number of a dish's id.
    fn n(id: &str) -> Option<u32> {
        id.strip_prefix("dish_")?.parse().ok()
    }

    #[test]
    fn the_search_finds_by_name_by_ingredient_and_by_kind() {
        let sim = many(ADDED);
        assert_eq!(listed(&sim, &looking("DISH 42")), ["dish_42"]);
        assert_eq!(listed(&sim, &looking("  ")).len(), actions(&sim).len());
        // An ingredient by its own name, and what takes it as any log.
        let birch = listed(&sim, &looking("birch log"));
        assert!(birch.contains(&"saw_plank_birch".to_owned()));
        assert!(birch.iter().filter_map(|id| n(id)).all(|n| n % 4 < 2));
        assert_eq!(birch.iter().filter_map(|id| n(id)).count(), 50);
        // A kind by its words, and two words of two ingredients.
        let any = listed(&sim, &looking("any log"));
        assert!(any.iter().filter_map(|id| n(id)).any(|n| n % 4 == 1));
        let both = listed(&sim, &looking("plank oak"));
        assert_eq!(both.iter().filter_map(|id| n(id)).count(), 25);
        assert_eq!(listed(&sim, &looking("pizza")), Vec::<String>::new());
    }

    #[test]
    fn a_thing_taken_only_as_one_of_a_kind_is_still_found() {
        let mut sim = many(ADDED);
        let mut content = (*sim.content).clone();
        let key = "item.plank_oak".to_owned();
        content.text.insert(key, "Zebrawood".to_owned());
        sim.content = Arc::new(content);
        let found = listed(&sim, &looking("zebra"));
        assert_eq!(found.len(), 25);
        assert!(found.iter().filter_map(|id| n(id)).all(|n| n % 4 == 2));
    }

    #[test]
    fn what_can_be_made_now_is_listed_and_what_runs_stays() {
        let mut sim = many(ADDED);
        level(&mut sim, 99);
        let mut ui = BenchUi {
            can_make: true,
            ..BenchUi::default()
        };
        assert_eq!(listed(&sim, &ui), Vec::<String>::new());
        give(&mut sim, "nuts", 1);
        let nuts = listed(&sim, &ui);
        assert_eq!(nuts.len(), 25);
        assert!(nuts.iter().all(|id| n(id).unwrap() % 4 == 3));
        // A full bank is no lack.
        sim.world.bank.slots = sim.world.bank.used(&sim.content);
        assert_eq!(listed(&sim, &ui), nuts);
        sim.world.bank.slots += 9;
        // Its last nut in the pan, the dish on the fire is still there.
        let action = sim.content.actions.find("dish_3").unwrap().0;
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        sim.apply_to(&start, &mut Discard).unwrap();
        sim.world.bank.stacks.clear();
        assert_eq!(listed(&sim, &ui), ["dish_3"]);
        ui.can_make = false;
        assert_eq!(listed(&sim, &ui).len(), actions(&sim).len());
    }

    #[test]
    fn a_kind_keeps_what_takes_it_or_a_thing_of_it() {
        let sim = many(ADDED);
        let kinds = kinds(&sim.content, &actions(&sim));
        let tag = |id: &str| sim.content.tags.get(id).unwrap();
        assert_eq!(kinds, [tag("log"), tag("plank")], "the most taken first");
        // One taken by name offers its kind; a tag with no words doesn't.
        let of_birch = sim.content.actions.find("dish_0").unwrap().0;
        assert_eq!(super::kinds(&sim.content, &[of_birch]), [tag("log")]);
        let of = |uses| {
            listed(
                &sim,
                &BenchUi {
                    uses,
                    ..BenchUi::default()
                },
            )
        };
        let logs = of(Some(tag("log")));
        let dishes = logs.iter().filter_map(|id| n(id));
        assert!(dishes.clone().all(|n| n % 4 != 3));
        assert_eq!(dishes.count(), 75);
        let planks = of(Some(tag("plank")));
        assert_eq!(planks.len(), 25);
    }

    #[test]
    fn a_food_order_puts_the_most_first_and_leaves_out_the_rest() {
        let sim = many(ADDED);
        let by = |order| {
            listed(
                &sim,
                &BenchUi {
                    order,
                    ..BenchUi::default()
                },
            )
        };
        let level = by(Order::Level);
        assert_eq!(level.len(), actions(&sim).len());
        // Steak is all protein, a stew less than half.
        let protein = by(Order::Protein);
        assert_eq!(protein.len(), 40);
        let kind = |id: &String| n(id).unwrap() % 5;
        assert!(protein[..20].iter().all(|id| kind(id) == 1));
        assert!(protein[20..].iter().all(|id| kind(id) == 4));
        // As much of it: by level, as the list is without an order.
        let steaks = level.iter().filter(|id| n(id).is_some_and(|n| n % 5 == 1));
        assert!(steaks.eq(&protein[..20]));
        assert_eq!(by(Order::Fat).len(), 20);
        // Every food nourishes; planks don't.
        let all = by(Order::Nourishment);
        assert_eq!(all.len(), 101, "the dishes and the sieved stew");
        assert!(all[..20].iter().all(|id| kind(id) == 4), "{all:?}");
    }

    #[test]
    fn the_search_and_the_filters_apply_together() {
        let mut sim = many(ADDED);
        level(&mut sim, 99);
        give(&mut sim, "log_birch", 9);
        let ui = BenchUi {
            can_make: true,
            order: Order::Carbs,
            uses: sim.content.tags.get("log"),
            ..looking("dish 4")
        };
        // Those with a 4 in their number, of birch or any log, bread or stew.
        let wanted = |n: &u32| n.to_string().contains('4') && n % 4 < 2 && matches!(n % 5, 0 | 4);
        let wanted: Vec<u32> = (0..ADDED).filter(wanted).collect();
        let mut found: Vec<u32> = listed(&sim, &ui).iter().filter_map(|id| n(id)).collect();
        found.sort_unstable();
        assert_eq!(found, wanted);
    }

    /// The pick of `ui` and whether its row is in the view.
    fn shown(sim: &Sim, ui: &mut UiState) -> (String, bool) {
        let ctx = game();
        let text = Text::over(&ctx, &sim.content.text);
        settle(sim, ui, &text, workbench::list_cells(&text));
        let view = workbench::build(sim, ui, &text);
        let picked = view.detail.unwrap().action.clone();
        let row = view.recipes.iter().find(|r| r.selected);
        assert_eq!(
            row.is_some(),
            view.selected.is_some_and(|at| {
                let end = usize::from(view.first) + view.recipes.len();
                (usize::from(view.first)..end).contains(&at.into())
            })
        );
        (
            picked,
            row.is_some_and(|r| r.action == ui.bench.picked[&place(ui)]),
        )
    }

    #[test]
    fn a_long_list_opens_on_the_best_that_can_be_made() {
        let mut sim = many(ADDED);
        let first = &sim.content.actions.get(actions(&sim)[0]).id;
        assert_eq!(shown(&sim, &mut tab()), (first.clone(), true));
        level(&mut sim, 99);
        give(&mut sim, "nuts", 1);
        // The last by level of those that take nuts.
        let best = actions(&sim).into_iter().rev();
        let mut best = best.map(|a| sim.content.actions.get(a).id.clone());
        let best = best.find(|id| n(id).is_some_and(|n| n % 4 == 3));
        assert_eq!(shown(&sim, &mut tab()), (best.unwrap(), true));
        let action = sim.content.actions.find("dish_7").unwrap().0;
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        sim.apply_to(&start, &mut Discard).unwrap();
        assert_eq!(shown(&sim, &mut tab()), ("dish_7".to_owned(), true));
    }

    #[test]
    fn the_pick_stays_whatever_the_list_does() {
        let mut sim = many(ADDED);
        level(&mut sim, 99);
        give(&mut sim, "nuts", 1);
        let mut ui = tab();
        let place = place(&ui);
        ui.bench.picked.insert(place.clone(), "dish_7".to_owned());
        ui.bench.reveal = true;
        assert_eq!(shown(&sim, &mut ui), ("dish_7".to_owned(), true));
        // Filtered out, then out of stock.
        ui.bench.search.query = "dish 50".to_owned();
        assert_eq!(shown(&sim, &mut ui), ("dish_7".to_owned(), false));
        ui.bench.clear();
        ui.bench.can_make = true;
        assert_eq!(shown(&sim, &mut ui), ("dish_7".to_owned(), true));
        sim.world.bank.stacks.clear();
        assert_eq!(shown(&sim, &mut ui), ("dish_7".to_owned(), false));
        // And with other recipes above it.
        ui.bench.clear();
        let fewer = many(ADDED / 2);
        assert_eq!(shown(&fewer, &mut ui), ("dish_7".to_owned(), true));
        ui.bench.reveal = true;
        assert_eq!(shown(&sim, &mut ui), ("dish_7".to_owned(), true));
    }

    /// The rows and filters of `ui`'s list, on its tab's `actions`.
    fn view(sim: &Sim, ui: &UiState) -> workbench::WorkbenchView {
        let ctx = game();
        workbench::build(sim, ui, &Text::over(&ctx, &sim.content.text))
    }

    #[test]
    fn a_row_says_what_it_is_ordered_by_and_what_it_waits_for() {
        let mut sim = many(ADDED);
        level(&mut sim, 20);
        give(&mut sim, "plank_oak", 1);
        let mut ui = tab();
        ui.bench.search.query = "dish 22".to_owned();
        // Level 50 at 20, by level.
        let row = view(&sim, &ui).recipes.swap_remove(0);
        assert_eq!(
            (row.much.as_deref(), row.level.as_deref()),
            (Some("50"), Some("50"))
        );
        assert_eq!(row.held, None);
        // By food too it says it is locked, beside how much there is.
        ui.bench.order = Order::Fat;
        let row = view(&sim, &ui).recipes.swap_remove(0);
        assert_eq!(
            (row.much.as_deref(), row.level.as_deref()),
            (Some("100%"), Some("Carpentry 50"))
        );
        // Opened, one of its two ingredients is held; then both.
        level(&mut sim, 60);
        let row = view(&sim, &ui).recipes.swap_remove(0);
        assert_eq!((row.level, row.held.as_deref()), (None, Some("1/2")));
        give(&mut sim, "log_oak", 1);
        let row = view(&sim, &ui).recipes.swap_remove(0);
        assert_eq!((row.held, row.locked), (None, false));
    }

    #[test]
    fn a_food_order_is_no_filter_where_no_food_is_made() {
        let sim = many(ADDED);
        let mut ui = tab();
        ui.bench.order = Order::Fat;
        assert!(view(&sim, &ui).filters.unwrap().clear.is_some());
        let mut content = (*sim.content).clone();
        let foodless = content.items.iter().map(|(_, def)| {
            let mut def = def.clone();
            def.food = None;
            (def.id.clone(), def)
        });
        content.items = Table::new(foodless.collect::<Vec<_>>());
        let sim = Sim::new(Arc::new(content), 1);
        let filters = view(&sim, &ui).filters.unwrap();
        assert_eq!((filters.clear, filters.order), (None, None));
    }

    #[test]
    fn the_recipe_pressed_is_the_one_picked_though_the_list_moves() {
        use shuyi::prelude::Rect;
        use shuyi::ui::frame::Hit;
        use shuyi::ui::input::PointerInput;
        let sim = many(ADDED);
        let mut ui = tab();
        let hit = Hit::new(Rect::new(0, 0, 1, 1), crate::skin::widget::RECIPE, 2);
        let before = view(&sim, &ui);
        let mut down = PointerInput::at(0, 0);
        (down.over, down.pressed) = (Some(hit), true);
        workbench::input(&before, &mut ui, &down);
        // The rows over it are gone before the pointer comes up.
        ui.bench.search.query = "dish 9".to_owned();
        let after = view(&sim, &ui);
        assert_ne!(after.recipes[2].action, before.recipes[2].action);
        let mut up = PointerInput::at(0, 0);
        (up.over, up.clicked, up.released) = (Some(hit), Some(hit), true);
        workbench::input(&after, &mut ui, &up);
        assert_eq!(ui.bench.picked[&place(&ui)], before.recipes[2].action);
    }

    #[test]
    fn a_short_tab_lists_everything_and_has_no_filters() {
        let sim = many(3);
        let count = actions(&sim).len();
        assert!(count <= LONG);
        let ui = BenchUi {
            can_make: true,
            order: Order::Fat,
            ..looking("pizza")
        };
        assert_eq!(listed(&sim, &ui).len(), count);
        let ctx = game();
        let text = Text::over(&ctx, &sim.content.text);
        let mut state = tab();
        state.bench = ui;
        let view = workbench::build(&sim, &state, &text);
        assert!(view.filters.is_none());
        assert_eq!(view.recipes.len(), count);
    }
}
