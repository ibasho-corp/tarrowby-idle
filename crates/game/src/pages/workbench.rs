//! The Workbench body (architecture §13.6, design `ui.md` §3): a crafting
//! page's tabs, its recipe list on the left and the picked recipe's
//! detail on the right. The detail leads with the quality story (the
//! range a success makes, and what bounds it: what the skill allows, the
//! inputs' quality, the tool's term), then the chance, pips, time and
//! familiarity, every input with the quality it will use and how many the
//! bank holds, the tool's quality, what it makes, the gain and
//! items per hour, and Start or Stop under the attempt's bar. Every number
//! is the recipe's `Sim::plan`.
//!
//! A click on a recipe picks it; on the button starts or stops it; on a
//! tab shows it (ADR-0011: the pointer only). The shell scrolls the list
//! ([`crate::shell::scroll`]). A trade's Upgrade tab is another body ([`super::upgrade`]).
//!
//! A tab with many recipes has a search and filters over its list
//! ([`super::bench_list`], ticket 0412), and only the rows on screen are
//! planned and in the view.

use rules::allow::Taker;
use rules::content::Content;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, QlBy, Req};
use rules::ids::{MaterialId, ProjectId, SkillId, TagId};
use rules::projects::{self, ProjectCmd};
use rules::rarity::{Picked, RareCmd};
use rules::refusal::Refusal;
use rules::settings::SettingCmd;
use rules::state::{Activity, Pick, Until};
use rules::units::{Chance, Ql};
use rules::work::plan::Plan;
use rules::work::{pay, quality};
use rules::{ActionId, Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::allow;
use super::bench_list::{self, BenchMenu, BenchUi, LONG, Order};
use super::cards::item_of;
use super::ends::EndsView;
use super::homestead;
use super::need::{self, NeedView, Want};
use super::picks::{self, PickView};
use super::rares::{self, StrapView};
use super::ware::{self, WareView};
use super::{
    BarView, Place, PlanLabels, PlanView, action_icon, action_name, item_name, plan_view,
    refusal_text, running, toward,
};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::Shell;
use crate::shell::finds;
use crate::shell::intent::{Intent, ModalOpen, PageRef};
use crate::shell::layout::Head;
use crate::shell::state::UiState;
use crate::skin::glyph::cards::TAB_ROWS;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef, ScrollView, StackChip, TabView};

/// A recipe in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RecipeRow {
    /// The action's id.
    pub action: String,
    /// Its name, or that of the entry it is one of.
    pub name: String,
    /// Its icon; of an entry that of the one that runs.
    pub icon: IconRef,
    /// Whether it can't start now.
    pub locked: bool,
    /// Whether it is the action running, or shares an entry with it.
    pub active: bool,
    /// Whether it is the recipe picked.
    pub selected: bool,
    /// Its chance, or why it can't start.
    pub note: String,
    /// The best quality it makes now, and its band (none for a recipe that
    /// makes nothing).
    pub best: Option<(String, u8)>,
    /// How far the player's skill is toward the level it needs, when that
    /// is why.
    pub toward: Option<(u32, u32)>,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// The level it waits for, in a long list, when a skill is too low: with the skill's
    /// name, unless it is the list's own and the one number there.
    pub level: Option<String>,
    /// How many of its ingredients are held (`2/3`), in a long list, when
    /// only some lack.
    pub held: Option<String>,
    /// How much it has of what a long list is ordered by: its level, or a
    /// food value.
    pub much: Option<String>,
}

/// The menu open over a long list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct MenuView {
    /// The `BUTTON` item it hangs under.
    pub under: u32,
    /// Its rows, the one chosen lit.
    pub rows: Vec<ButtonView>,
    /// What opens each row whose recipes are all closed: it has a padlock.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub locks: Vec<Option<String>>,
    /// The icon of each row that is ticked by itself, beside its tick box; empty where
    /// only one row is chosen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ticks: Vec<Option<IconRef>>,
}

/// What stands round a long list: its search, its filters, its count.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FiltersView {
    /// The search box's words: the search, or its hint.
    pub search: String,
    /// Whether the search box takes typing.
    pub searching: bool,
    /// The mark that clears the search, while there is one.
    pub search_clear: Option<String>,
    /// Only what can be made now, lit while on.
    pub can_make: ButtonView,
    /// Whether they are patients, whom nothing makes.
    pub patients: bool,
    /// What the list is ordered by, lit when it isn't the level; none where
    /// there is nothing else to order by.
    pub order: Option<ButtonView>,
    /// The metal the tools listed are of, lit when it is one; none where no
    /// tools of better metals are made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metal: Option<ButtonView>,
    /// The kind of ingredient the recipes take, lit when one is chosen;
    /// none where they take no kinds.
    pub uses: Option<ButtonView>,
    /// The kinds it offers, in its menu's order.
    #[serde(skip)]
    pub kinds: Vec<TagId>,
    /// The metals, in their menu's order.
    #[serde(skip)]
    pub metals: Vec<MaterialId>,
    /// The menu open.
    pub menu: Option<MenuView>,
    /// How many recipes are listed of how many.
    pub count: String,
    /// What lists them all again, while something may be left out.
    pub clear: Option<String>,
    /// What the list says when it is empty.
    pub empty: Option<String>,
}

/// One of what bounds a quality: its label and its quality.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BoundView {
    /// What it is (`Your skill allows`).
    pub label: String,
    /// Its quality.
    pub ql: String,
}

/// An input of the recipe picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct InputLine {
    /// The item, how many an attempt takes and the quality it will use
    /// (none when the bank has too few).
    pub item: StackChip,
    /// The quality's band.
    pub band: u8,
    /// How many the bank holds.
    pub held: String,
    /// The same in words (`10 in bank`, `4 in pantry`).
    pub held_text: String,
    /// Whether the bank has too few.
    pub missing: bool,
    /// What it is and where it is had, enough of it or not: a click goes
    /// there.
    pub need: NeedView,
}

/// A part of the project a recipe builds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PartView {
    /// Its name.
    pub name: String,
    /// The pieces set of how many, in words (`64 of 180`).
    pub text: String,
    /// The same as numbers.
    pub done: (u32, u32),
    /// Whether it is the one being built.
    pub now: bool,
}

/// The project a recipe builds piece by piece (ticket 0325).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ProjectView {
    /// Its parts' heading: the pieces set of all.
    pub title: String,
    /// Its parts, in order.
    pub parts: Vec<PartView>,
    /// Whether it is finished.
    pub built: bool,
}

/// The recipe picked, quality first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RecipeDetail {
    /// The action's dense id, for its intents (not shown).
    #[serde(skip)]
    pub id: u16,
    /// The action's id.
    pub action: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// What bounds the quality a success makes: the skill, the inputs, the
    /// tool, the source.
    pub bounds: Vec<BoundView>,
    /// One attempt's numbers.
    pub plan: PlanView,
    /// Each input, in order.
    pub inputs: Vec<InputLine>,
    /// What the station it is done at burns meanwhile, where no work goes on
    /// without a fire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuel: Option<InputLine>,
    /// What it is better with, which it keeps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ware: Option<WareView>,
    /// Which quality it uses, where the player chooses.
    pub pick: Option<PickView>,
    /// The station it needs, by name.
    pub station: Option<String>,
    /// The work that takes what it makes, each with its icon and its name: a
    /// click goes there.
    pub uses: Vec<(IconRef, String, Place)>,
    /// What a success makes (`Makes 3-4 × Birch plank`, or only how many of
    /// what has the recipe's own name).
    pub makes: Vec<String>,
    /// What a meal of it is, in a line, for a dish; what gear made now would
    /// do, for gear; what a cure does; what else a thing does, at home or as a
    /// bow.
    pub food: Option<String>,
    /// What a thing loaded does at home, without what the best there does: for a sheet
    /// with no room for both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub food_alone: Option<String>,
    /// The project it builds, whose parts stand where others say what sets
    /// their quality.
    pub project: Option<ProjectView>,
    /// Why it can't start, if it can't.
    pub locked: Option<String>,
    /// What that is for want of, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// How far the player's skill is toward the level it needs, when that
    /// is why.
    pub toward: Option<(u32, u32)>,
    /// Start, which makes one after another, or Stop while it does.
    pub button: ButtonView,
    /// Makes one, then goes back to the work before; Stop while it does. None for
    /// what is loaded or built, which has a way of its own.
    pub one: Option<ButtonView>,
    /// Whether the one is being made.
    pub one_runs: bool,
    /// Opens what it sells as it is made, lit while it does; none where nothing it
    /// makes can be sold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_sell: Option<super::auto_sell::AutoSellButton>,
    /// When it stops by itself, and why.
    pub ends: Option<EndsView>,
    /// What goes on after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// What comes after the one being made.
    pub after: Option<String>,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// Whether it is the action running.
    pub active: bool,
    /// The rare things held that go in it.
    pub rare: Option<StrapView>,
    /// How it is loaded, for what goes on by itself in a station.
    pub load: Option<LoadView>,
    /// Whether it builds something: the work it interrupts goes on after it.
    #[serde(skip)]
    pub builds: bool,
}

/// How a recipe that goes on by itself is put in its station.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LoadView {
    /// The station, and what is in it now.
    pub state: String,
    /// What a unit that misses comes out as.
    pub miss: String,
    /// The load of this recipe that is done first.
    pub bar: Option<BarView>,
    /// Loads as many as fit and are held; one of what doesn't stack.
    pub all: ButtonView,
    /// Loads one, where `all` loads more.
    pub one: Option<ButtonView>,
    /// Whether `all` is one unit.
    #[serde(skip)]
    pub single: bool,
}

/// A crafting page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WorkbenchView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// How many recipes the list has.
    pub count: u16,
    /// The place in the list of the first of `recipes`.
    pub first: u16,
    /// The list's recipes; of a long one, those on screen.
    pub recipes: Vec<RecipeRow>,
    /// The place in the list of the recipe picked, unless it is left out.
    pub selected: Option<u16>,
    /// A long list's search and filters.
    pub filters: Option<Box<FiltersView>>,
    /// The picked recipe's detail.
    pub detail: Option<Box<RecipeDetail>>,
    /// The labels of its numbers.
    pub labels: PlanLabels,
    /// What it takes, as a heading.
    pub takes: String,
    /// What bounds its quality, as a heading.
    pub bounds: String,
    /// What the thing made goes into, as a heading.
    pub uses: String,
    /// How many of them have no room, `{n}` for the count (not shown).
    #[serde(skip)]
    pub more: String,
    /// How many recipes of the tab are still to find: a click goes to where
    /// they are found ([`super::kitchen`]).
    pub to_find: Option<String>,
    /// On the Butchery page: cutting every corpse, and what the character does
    /// by itself.
    pub butcher: Option<ButcherView>,
}

/// What stands over the corpses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ButcherView {
    /// Cuts every corpse, one kind after the other.
    pub all: ButtonView,
    /// Whether the character cuts between foes: a switch, lit while on.
    pub switch: ButtonView,
    /// What the button starts.
    #[serde(skip)]
    pub first: Option<ActionId>,
}

impl WorkbenchView {
    /// The place in the list of `action`'s recipe, if it is in the view.
    pub fn place(&self, action: &str) -> Option<u16> {
        let at = self.recipes.iter().position(|r| r.action == action)?;
        self.first.checked_add(u16::try_from(at).ok()?)
    }

    /// The recipe at `place` in the list, if it is in the view.
    pub fn recipe(&self, place: usize) -> Option<&RecipeRow> {
        self.recipes
            .get(place.checked_sub(usize::from(self.first))?)
    }
}

/// The rows of cells a page on `text`'s console has under its tabs.
pub fn list_cells(text: &Text<'_>) -> i32 {
    let body = Shell::layout(text.ctx(), Head::Scene).page.framed();
    (body.cells.h - TAB_ROWS).max(0)
}

/// The Workbench body of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> WorkbenchView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return WorkbenchView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let content = &sim.content;
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let actions: &[ActionId] = tabs.get(shown).map_or(&[], |(_, actions)| actions);
    let kept = bench_list::kept(sim, actions, &ui.bench, text);
    let id = |action: ActionId| &content.actions.get(action).id;
    let picked = ui.bench.picked.get(&bench_list::place(ui));
    let picked = actions.iter().copied().find(|&a| Some(id(a)) == picked);
    let picked = picked.or_else(|| {
        let own = bench_list::members(content, actions, *actions.first()?);
        bench_list::shown_of(sim, &own, &ui.bench)
    });
    let selected = kept.iter().position(|&a| Some(a) == picked);
    let small = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);

    let entries = bench_list::entries(content, actions);
    let long = entries > LONG;
    let order = bench_list::order(content, actions, &ui.bench);
    let window = if long {
        let shown = bench_list::shown_at_once(entries, list_cells(text));
        let scroll = ScrollView::new(ui.scroll(), shown, kept.len());
        let first = usize::from(scroll.first);
        first..(first + shown).min(kept.len())
    } else {
        0..kept.len()
    };
    let first = small(window.start);
    let recipes = kept[window].iter().filter_map(|&action| {
        let plan = sim.plan(action, None).ok()?;
        let mut row = row(sim, action, &plan, text, &fmt);
        row.selected = Some(action) == picked;
        if long {
            let def = content.actions.get(action);
            let much = order.of(content, def);
            let much = much.map(|much| super::food::share(much, &fmt));
            let by_level = much.is_none() && def.kind != ActionKind::Butcher;
            row.much = match (def.kind, def.inputs.first()) {
                (ActionKind::Butcher, Some(corpse)) => {
                    let n = held(sim, action, corpse, Pick::Best);
                    Some(fmt.count(i64::try_from(n).unwrap_or(i64::MAX)))
                }
                _ => much.or_else(|| Some(super::needs_level(def).whole().max(1).to_string())),
            };
            let asked = projects::inputs(content, &sim.world, def).len();
            let own = by_level.then_some(def.skill);
            long_row(&mut row, asked, &plan, own, (content, text));
            if def.one_of.is_some() {
                // The entry is open from its first on, whichever its sheet shows.
                let all = bench_list::members(content, actions, action);
                let first = content.actions.get(all.first().copied().unwrap_or(action));
                row.much = Some(super::needs_level(first).whole().max(1).to_string());
                if all.iter().any(|&a| sim.unlocked(a)) {
                    row.level = None;
                }
            }
        }
        Some(row)
    });
    let detail = picked.and_then(|id| {
        let rare = rares::picked(sim, ui, id);
        let plan = sim.plan_with(id, &rare).ok()?;
        let mut detail = detail(sim, id, (&plan, &rare, ui.bench.turned), text, &fmt);
        detail.pick = picks::build(sim, ui, id, text, &fmt);
        Some(Box::new(detail))
    });
    WorkbenchView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        count: small(kept.len()),
        first,
        recipes: recipes.collect(),
        selected: selected.map(small),
        filters: long.then(|| Box::new(filters(sim, actions, kept.len(), &ui.bench, text, &fmt))),
        detail,
        labels: PlanLabels::of(sim, picked, text),
        takes: text.get("bench.takes"),
        bounds: text.get(
            if picked.is_some_and(|a| content.actions.get(a).pays.is_some()) {
                "bench.bounds_pay"
            } else {
                "bench.bounds"
            },
        ),
        uses: text.get("bench.uses"),
        more: text.get("list.more"),
        to_find: None,
        butcher: actions
            .first()
            .filter(|&&a| content.actions.get(a).kind == ActionKind::Butcher)
            .map(|_| butcher(sim, text)),
    }
}

/// What stands over the corpses of `sim`'s world.
fn butcher(sim: &Sim, text: &Text<'_>) -> ButcherView {
    let first = rules::butchery::best(sim);
    ButcherView {
        all: ButtonView {
            label: text.get("bench.butcher_all"),
            enabled: first.is_some(),
            lit: true,
        },
        switch: ButtonView {
            label: text.get("bench.butcher_between"),
            enabled: true,
            lit: !sim.world.settings.no_butcher,
        },
        first,
    }
}

/// The row of recipe `id`, whose plan is `plan`.
fn row(sim: &Sim, id: ActionId, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> RecipeRow {
    let def = sim.content.actions.get(id);
    let own = |a| bench_list::same_entry(&sim.content, a, id);
    let run = running(sim).filter(|(a, _)| own(*a));
    // What burns in a station is the recipe running there.
    let burns = sim.world.projects.rooms.values();
    let burns = burns
        .flat_map(|r| r.loads.iter().flatten())
        .filter(|l| own(l.action) && !l.done);
    let burns = burns.min_by_key(|l| l.left.remaining());
    let run = run.or_else(|| burns.map(|l| (l.action, (l.left.elapsed(), l.left.length()))));
    let why = plan.missing.first();
    RecipeRow {
        action: def.id.clone(),
        name: match &def.one_of {
            Some(entry) => text.get(&format!("entry.{entry}")),
            None => action_name(def, text),
        },
        icon: action_icon(
            &sim.content,
            run.map_or(def, |(a, _)| sim.content.actions.get(a)),
        ),
        locked: why.is_some(),
        active: run.is_some(),
        progress: run.map(|(_, p)| p),
        best: (!def.outputs.is_empty() || def.project.is_some())
            .then_some(())
            .filter(|()| !super::ql_unknown(def, plan))
            .map(|()| (fmt.ql(plan.ql.1.0), ql_band(plan.ql.1.0))),
        toward: why.and_then(|r| toward(sim, r)),
        selected: false,
        note: match (def.kind, why, def.inputs.first()) {
            // How many wait, before the chance to cut one well.
            (ActionKind::Butcher, None, Some(input)) => {
                let n =
                    fmt.count(i64::try_from(held(sim, id, input, Pick::Best)).unwrap_or(i64::MAX));
                let chance = fmt.chance(plan.chance.0);
                text.ctx()
                    .text_with("bench.corpses", &[("n", &n), ("chance", &chance)])
            }
            (ActionKind::Butcher, Some(Refusal::NoInputs(_)), _) => text.get("bench.no_corpses"),
            (_, None, _) => fmt.chance(plan.chance.0),
            (_, Some(r), _) => refusal_text(sim, r, text),
        },
        level: None,
        held: None,
        much: None,
    }
}

/// Says in the long list's `row`, which asks for `asked` things, what it waits for: the level, or
/// the ingredients. A list by the level of its skill `own` has that number alone; any other
/// level says whose it is.
fn long_row(
    row: &mut RecipeRow,
    asked: usize,
    plan: &Plan,
    own: Option<SkillId>,
    (content, text): (&Content, &Text<'_>),
) {
    if let Some(Refusal::Locked(Req::Skill(skill, level))) = plan.missing.first() {
        let number = level.whole().to_string();
        if own == Some(*skill) {
            row.level = Some(number);
            return;
        }
        let name = text.get(&format!("skill.{}", content.skills.get(*skill).id));
        let words = [("skill", &name as _), ("level", &number as _)];
        // check-text: not player text, a text key
        row.level = Some(text.ctx().text_with("open.level", &words));
        // The list's own beside it would be a second level, with no name.
        if own.is_some() {
            row.much = None;
        }
    } else if plan.takes.len() < asked {
        row.held = Some(format!("{}/{asked}", plan.takes.len()));
    }
}

/// The words of a list of `actions`, `shown` of them listed: how many there are, `count` unless
/// they aren't recipes, and the keys of its search box's words and of what it says when empty.
fn called(
    content: &Content,
    actions: &[ActionId],
    shown: usize,
    count: String,
    text: &Text<'_>,
) -> (String, &'static str, &'static str) {
    let ctx = text.ctx();
    let all = bench_list::entries(content, actions);
    let counted = |key| ctx.text_with(key, &[("shown", &shown), ("all", &all)]);
    let first = actions.first().map(|&a| content.actions.get(a));
    if first.is_some_and(|a| treats(content, a)) {
        // Nick, 2026-12-25: those healed are patients.
        let count = counted("bench.patients.count");
        // check-text: not player text, text keys
        return (count, "bench.patients.search", "bench.patients.none");
    }
    let count = match first {
        Some(a) if a.kind == ActionKind::Butcher => counted("bench.kinds"),
        _ => count,
    };
    // check-text: not player text, text keys
    (count, "bench.search_hint", "bench.no_match")
}

/// The highest level the first of `metal`'s `actions` waits for, while none of them is
/// open: the menu has room for one, and the recipe says them all.
fn metal_lock(
    sim: &Sim,
    actions: &[ActionId],
    metal: MaterialId,
    text: &Text<'_>,
) -> Option<String> {
    let content = &sim.content;
    let own = actions.iter().copied();
    let mut own = own.filter(|&a| bench_list::metal_of(content, a) == Some(metal));
    let first = own.next()?;
    let shut = !sim.unlocked(first) && !own.any(|a| sim.unlocked(a));
    let asked = content.actions.get(first).requires.iter();
    let waits = asked.filter_map(|req| match req {
        Req::Skill(skill, level) if sim.world.skill(*skill) < *level => Some((*skill, *level)),
        _ => None,
    });
    let last = waits.max_by_key(|&(_, level)| level).filter(|_| shut);
    last.map(|last| super::level_text(sim, last, text))
}

/// How many recipes a list in `order` has of how many: `shown` of `all`.
fn listed_words(order: Order, (shown, all): (usize, usize), text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    let mut count = ctx.text_with("bench.count", &[("shown", &shown), ("all", &all)]);
    if order == Order::Nourishment {
        // The better the dish, the more nourishing: they are compared alike.
        let ql = fmt.count(i64::from(bench_list::FAIR.0 / Ql::SCALE));
        count = ctx.text_with(
            "bench.count_at",
            &[("shown", &shown), ("all", &all), ("ql", &ql)],
        );
    }
    count
}

/// What stands round the long list of a tab's `actions`, `shown` of them
/// listed as `ui` asks.
fn filters(
    sim: &Sim,
    actions: &[ActionId],
    shown: usize,
    ui: &BenchUi,
    text: &Text<'_>,
    fmt: &Fmt,
) -> FiltersView {
    let content = &sim.content;
    let button = |label: String, lit: bool| ButtonView {
        label,
        enabled: true,
        lit,
    };
    let first = actions.first().map(|&a| content.actions.get(a));
    let patients = first.is_some_and(|a| treats(content, a));
    let kinds = bench_list::kinds(content, actions);
    let kind = |tag| text.get(&format!("tag.{}", content.tags.name(tag)));
    let order = bench_list::order(content, actions, ui);
    let feeds = bench_list::feeds(content, actions);
    let metals = bench_list::metals(content, actions);
    let named = |metal| {
        let id = &content.materials.get(metal).id;
        text.get(&format!("material.{id}"))
    };
    let listed = ui.one_metal(content, actions);
    let menu = ui.menu.and_then(|menu| match menu {
        BenchMenu::Order => Some(MenuView {
            under: item::ORDER,
            rows: Order::ALL
                .iter()
                .map(|&o| button(text.get(o.key()), o == order))
                .collect(),
            ..MenuView::default()
        }),
        BenchMenu::Uses => {
            let any = button(text.get("bench.all_kinds"), ui.uses.is_none());
            let each = kinds
                .iter()
                .map(|&tag| button(kind(tag), ui.uses == Some(tag)));
            Some(MenuView {
                under: item::USES,
                rows: std::iter::once(any).chain(each).collect(),
                ..MenuView::default()
            })
        }
        BenchMenu::Metal => {
            let any = button(text.get("bench.all_metals"), listed.is_none());
            let each = metals
                .iter()
                .map(|&metal| button(named(metal), listed == Some(metal)));
            let lock = |&metal: &MaterialId| metal_lock(sim, actions, metal, text);
            Some(MenuView {
                under: item::METAL,
                rows: std::iter::once(any).chain(each).collect(),
                locks: std::iter::once(None)
                    .chain(metals.iter().map(lock))
                    .collect(),
                ticks: Vec::new(),
            })
        }
        BenchMenu::Quality | BenchMenu::Trap | BenchMenu::TrapFrom | BenchMenu::StepBack => None,
    });
    let ctx = text.ctx();
    let all = bench_list::entries(content, actions);
    let count = listed_words(order, (shown, all), text, fmt);
    let (count, hint, none) = called(content, actions, shown, count, text);
    FiltersView {
        search: ui.search.words(|| text.get(hint)),
        searching: ui.search.typing.is_some(),
        search_clear: ui.search.mark(|| text.get("modal.close")),
        can_make: button(
            text.get(if patients {
                "bench.can_treat"
            } else {
                "bench.can_make"
            }),
            ui.can_make,
        ),
        patients,
        order: feeds.then(|| {
            let by = text.get(order.key());
            match order {
                // Until one is chosen it says what the button is.
                Order::Level => button(ctx.text_with("bench.sort", &[("by", &by)]), false),
                _ => button(by, true),
            }
        }),
        metal: (!metals.is_empty()).then(|| {
            let label = listed.map_or_else(|| text.get("bench.all_metals"), named);
            button(label, listed.is_some())
        }),
        uses: (!kinds.is_empty()).then(|| {
            let label = ui.uses.map_or_else(|| text.get("bench.all_kinds"), kind);
            button(label, ui.uses.is_some())
        }),
        kinds,
        metals,
        menu,
        count,
        clear: (shown == 0 || ui.filters(order)).then(|| text.get("bench.clear")),
        empty: (shown == 0).then(|| text.get(none)),
    }
}

/// How many of the bank's units and instances `input` of `action` asks for that
/// `pick` may take, of what may be used.
pub fn held(sim: &Sim, action: ActionId, input: &Input, pick: Pick) -> u64 {
    Want::of_input(input, Taker::Action(action)).held(sim, pick)
}

/// What of `input` the player switched off for `by`, in words, where `pick` finds
/// too little of what is on.
fn off_of(sim: &Sim, (by, input): (Taker, &Input), pick: Pick, text: &Text<'_>) -> Option<String> {
    let Input::Tag { tag, .. } = input else {
        return None;
    };
    let rule = rules::allow::rule(&sim.content, &sim.world, by, *tag);
    match rule.lacking(&sim.world.bank, pick) {
        Refusal::NoneAllowed(_, tag, off) => allow::off_words(&sim.content, (tag, off), text),
        _ => None,
    }
}

/// The inputs of `def` as `plan` takes them, in order.
pub fn inputs(
    sim: &Sim,
    def: &ActionDef,
    plan: &Plan,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<InputLine> {
    let content = &sim.content;
    let pick = sim.world.settings.pick(plan.action);
    let by = Taker::Action(plan.action);
    let asked = projects::inputs(content, &sim.world, def);
    let mut takes = plan.takes.iter().peekable();
    asked
        .iter()
        .map(|input| {
            let (count, fits): (u32, &dyn Fn(rules::ItemId) -> bool) = match input {
                Input::Item { item, count, .. } => (*count, &move |i| i == *item),
                Input::Tag { tag, count, .. } => {
                    (*count, &move |i| content.items.get(i).tags.contains(tag))
                }
            };
            // The rare units come first, each kind a take of its own.
            let (mut had, mut ql_sum) = (0, 0u64);
            let mut take = None;
            while had < count
                && let Some(next) = takes.next_if(|t| fits(t.item))
            {
                had += next.count;
                ql_sum += u64::from(next.ql.0) * u64::from(next.count);
                take = Some(next);
            }
            let short = had < count;
            let ql = u32::try_from(ql_sum / u64::from(had.max(1))).unwrap_or(u32::MAX);
            let item = take.map(|t| t.item).or_else(|| match input {
                Input::Item { item, .. } => Some(*item),
                Input::Tag { tag, .. } => {
                    super::plainest(content, rules::allow::fits(content, *tag))
                }
            });
            let icon = item.map(|i| IconRef::new(content.items.get(i).icon.clone()));
            let own = item.map_or_default(|i| item_name(content, i, text));
            // One that takes any of a kind is named by the kind, as it is
            // counted.
            let any = match input {
                Input::Tag { tag, .. } => {
                    let key = format!("tag.{}", content.tags.name(*tag));
                    content.text.contains_key(&key).then(|| text.get(&key))
                }
                Input::Item { .. } => None,
            };
            let chip = StackChip {
                icon: icon.unwrap_or_default(),
                name: any.clone().unwrap_or_else(|| own.clone()),
                count: fmt.count(i64::from(count)),
                ql: take.map_or_default(|_| fmt.ql(ql)),
            };
            let count = held(sim, plan.action, input, pick);
            let none = count == 0 && take.is_none();
            let held = fmt.count(i64::try_from(count).unwrap_or(i64::MAX));
            let need = need::plain(sim, Want::of_input(input, by), short, text);
            let made = need.source.as_ref().filter(|_| short);
            // check-text: not a data name, text keys
            let room = text.get(if item.is_some_and(|i| content.in_pantry(i)) {
                "bench.room.pantry"
            } else {
                "bench.room.bank"
            });
            let ctx = text.ctx();
            let off = off_of(sim, (by, input), pick, text).filter(|_| short);
            let words = match made {
                // It is there, and the player said no.
                _ if let Some(off) = off => off,
                // Of one quality only: what there is of it.
                _ if let Pick::Only(band) = pick => {
                    let band = picks::band_name(band);
                    ctx.text_with("bench.held_in", &[("held", &held), ("band", &band)])
                }
                Some(_) if need.bundled() && none => text.get("bench.in_bundle"),
                Some(_) if need.bundled() => {
                    ctx.text_with("bench.more_in_bundle", &[("held", &held)])
                }
                Some(_) => {
                    let page = need.from.clone();
                    // check-text: not player text, text keys
                    let key = if none {
                        "bench.source"
                    } else {
                        "bench.source_some"
                    };
                    ctx.text_with(key, &[("held", &held), ("page", &page)])
                }
                None if any.is_some() && take.is_some() => ctx.text_with(
                    "bench.held_any",
                    &[("held", &held), ("room", &room), ("item", &own)],
                ),
                None if none => text.get("bench.missing"),
                None if take.is_none() => {
                    ctx.text_with("bench.missing_some", &[("held", &held), ("room", &room)])
                }
                None => ctx.text_with("bench.held", &[("held", &held), ("room", &room)]),
            };
            InputLine {
                held_text: words,
                item: chip,
                band: take.map_or(0, |_| ql_band(ql)),
                held,
                missing: short,
                need,
            }
        })
        .collect()
}

/// The [`inputs`] on the sheet of `def`: a click on what work of an entry is done on
/// opens the list to pick another from, where each leads to where it is had.
fn sheet_inputs(
    sim: &Sim,
    def: &ActionDef,
    plan: &Plan,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<InputLine> {
    let mut lines = inputs(sim, def, plan, text, fmt);
    if let Some(line) = lines.first_mut().filter(|_| def.one_of.is_some()) {
        line.need = need::plain(sim, Want::OneOf(plan.action), line.missing, text);
        let held = [("held", &line.held_text as _)];
        // check-text: not player text, a text key
        line.held_text = text.ctx().text_with("one_of.change", &held);
    }
    lines
}

/// What bounds the quality `plan` aims at: what the skill allows, then
/// the inputs and the tool's term (making) or the source's cap
/// (gathering).
fn bounds(sim: &Sim, def: &ActionDef, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> Vec<BoundView> {
    let core = &sim.content.tuning.core;
    let eff = i64::from(plan.eff.0);
    let part = |key: &str, ql: Ql| BoundView {
        label: text.get(key),
        ql: fmt.ql(ql.0),
    };
    let mut parts = Vec::new();
    if def.kind == ActionKind::Gather {
        parts.push(part("bench.ql_skill", core.ql_from_skill.at(eff)));
        if let Some(cap) = def.source_cap {
            parts.push(part("bench.ql_source", cap));
        }
    } else {
        if def.ql_by == QlBy::Skill {
            parts.push(part("bench.ql_skill", core.ql_cap_make.at(eff)));
        }
        if super::ql_unknown(def, plan) {
            parts.push(BoundView {
                label: text.get("bench.ql_inputs"),
                ql: text.get("bench.missing"),
            });
        }
        let units: u64 = plan.takes.iter().map(|t| u64::from(t.count)).sum();
        let sum: u64 = plan
            .takes
            .iter()
            .map(|t| u64::from(t.count) * u64::from(t.ql.0))
            .sum();
        if let Some(avg) = sum.checked_div(units) {
            let avg = Ql(u32::try_from(avg).unwrap_or(u32::MAX));
            parts.push(part("bench.ql_inputs", avg.add_capped(plan.rare.ql)));
        }
        if plan.tool.is_some() {
            let mut tool = part("bench.ql_tool", quality::tool_term(core, plan.tool_ql));
            tool.ql.insert(0, '+');
            parts.push(tool);
        }
    }
    parts.extend(ware::bound(&sim.content, plan, text, fmt));
    parts
}

/// Whether `def` takes `item`, by itself or by its kind.
pub fn takes(sim: &Sim, def: &ActionDef, item: rules::ItemId) -> bool {
    let content = &sim.content;
    let of = def.project.map(|p| content.projects.get(p));
    let mut pieces = of.into_iter().flat_map(|p| &p.parts);
    let built_of = pieces.any(|part| {
        part.inputs.iter().any(|input| match input {
            Input::Item { item: own, .. } => *own == item,
            Input::Tag { tag, .. } => content.items.get(item).tags.contains(tag),
        })
    });
    built_of || def.uses_up(content, item)
}

/// The work that takes what `def` makes, in the pages' order.
fn uses(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> Vec<(IconRef, String, Place)> {
    let content = &sim.content;
    let mut out = Vec::new();
    // A station that stands can be upgraded.
    if let Some(place) = def.project.and_then(|p| super::upgrade::place_of(sim, p)) {
        out.push((action_icon(content, def), text.get("home.upgrade"), place));
    }
    for (_, page) in content.pages.iter() {
        for (tab, (_, actions)) in (0u8..).zip(super::tabs(sim, page)) {
            for action in actions.into_iter().map(|a| content.actions.get(a)) {
                let used = |item| action.ware == Some(item) || takes(sim, action, item);
                if def.outputs.iter().any(|o| used(o.item)) {
                    let place = Place {
                        page: page.id.clone(),
                        tab,
                        action: action.id.clone(),
                    };
                    let icon = action_icon(content, action);
                    out.push((icon, action_name(action, text), place));
                }
            }
        }
    }
    out
}

/// The `BUTTON` items of what a thing goes into start here.
pub const USES: u32 = 100;

/// All that `def`, a corpse's cut, gives: how many of each and how often.
fn gives(content: &Content, def: &ActionDef, text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    let each = def.outputs.iter().map(|out| {
        let name = item_name(content, out.item, text);
        let name = match out.count {
            (1, 1) => name,
            (least, most) => {
                let count = format!("{least}-{most}");
                ctx.text_with("pages.count_of", &[("count", &count), ("item", &name)])
            }
        };
        if out.chance == Chance::ONE {
            return name;
        }
        let chance = fmt.chance(out.chance.0);
        ctx.text_with("bench.at_times", &[("item", &name), ("chance", &chance)])
    });
    let all = each.collect::<Vec<_>>().join(&text.get("combat.drop_sep"));
    ctx.text_with("bench.gives", &[("items", &all)])
}

/// The project `def` builds, its parts as far as they are.
fn project(sim: &Sim, def: &ActionDef, text: &Text<'_>, fmt: &Fmt) -> Option<ProjectView> {
    let (content, ctx) = (&sim.content, text.ctx());
    let id = def.project?;
    let row = content.projects.get(id);
    let built = sim.world.projects.built.get(&id);
    let all = row.pieces();
    let set = match (built, sim.world.projects.going.get(&id)) {
        (_, Some(going)) => going.done,
        (Some(_), None) => all,
        (None, None) => 0,
    };
    let now = row.part_at(set).map(|(at, _)| at);
    let of = |done: u32, all: u32| {
        let (done, all) = (fmt.count(i64::from(done)), fmt.count(i64::from(all)));
        ctx.text_with("project.of", &[("done", &done), ("all", &all)])
    };
    let mut before = 0u32;
    let parts = row.parts.iter().enumerate().map(|(n, part)| {
        let done = set.saturating_sub(before).min(part.pieces);
        before = before.saturating_add(part.pieces);
        PartView {
            name: text.get(&format!("part.{}", part.id)),
            text: of(done, part.pieces),
            done: (done, part.pieces),
            now: now == Some(n),
        }
    });
    let parts = parts.collect();
    let title = match built {
        Some(ql) => ctx.text_with("project.built", &[("ql", &fmt.ql(ql.0))]),
        None => ctx.text_with("project.pieces", &[("of", &of(set, all))]),
    };
    Some(ProjectView {
        title,
        parts,
        built: built.is_some(),
    })
}

/// What a success of `def` pays, if it pays coins: from the least to the most, or how
/// many pay a copper where one alone pays less.
// check-text: not a data name, text keys
fn pay_words(
    sim: &Sim,
    def: &ActionDef,
    plan: &Plan,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let ctx = text.ctx();
    let (least, most) = pay::range(&sim.content, &sim.world, def, plan)?;
    if let Some(n) = pay::for_a_copper(&sim.content, &sim.world, def, plan) {
        let count = fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
        let words = [("coins", &Fmt::purse(1) as _), ("count", &count as _)];
        return Some(ctx.text_with("bench.pays_every", &words));
    }
    let coins = if least == most {
        Fmt::purse(least.0)
    } else {
        format!("{}-{}", Fmt::purse(least.0), Fmt::purse(most.0))
    };
    Some(ctx.text_with("bench.pays", &[("coins", &coins)]))
}

/// The detail of recipe `id`, whose plan is `plan`.
fn detail(
    sim: &Sim,
    id: ActionId,
    (plan, rare, turned): (&Plan, &Picked, usize),
    text: &Text<'_>,
    fmt: &Fmt,
) -> RecipeDetail {
    let content = &sim.content;
    let ctx = text.ctx();
    let def = content.actions.get(id);
    // With rare units chosen it is another job than the same one plainly.
    let run = running(sim).filter(|(a, _)| *a == id && rares::runs_with(sim, id, rare));
    let locked = plan.missing.first().map(|r| refusal_text(sim, r, text));
    let plan_view = plan_view(sim, def, plan, text, fmt);
    let own_name = action_name(def, text);
    let project = project(sim, def, text, fmt);
    let makes = if def.kind == ActionKind::Butcher {
        vec![gives(content, def, text, fmt)]
    } else {
        def.outputs
            .iter()
            .map(|o| {
                let count = count_words(o.count);
                let name = item_name(content, o.item, text);
                if name == own_name {
                    // The sheet's title has said it.
                    return ctx.text_with("bench.makes_own", &[("count", &count)]);
                }
                if treats(content, def) {
                    // The patient's thanks: nothing is made.
                    let thanks =
                        ctx.text_with("pages.count_of", &[("count", &count), ("item", &name)]);
                    return ctx.text_with("bench.gives", &[("items", &thanks)]);
                }
                ctx.text_with("bench.makes", &[("count", &count), ("item", &name)])
            })
            .collect()
    };
    let makes = match pay_words(sim, def, plan, text, fmt) {
        Some(pays) => vec![pays],
        None => makes,
    };
    let active = run.is_some();
    let load = (def.kind == ActionKind::Burn).then(|| load_view(sim, id, text, fmt));
    let makes = match def.project {
        Some(project) => built_words(sim, project, plan, text, fmt),
        None => makes,
    };
    let (button, one, one_runs) = buttons(
        sim,
        def,
        (active, locked.is_none(), rare),
        load.as_ref(),
        text,
    );
    RecipeDetail {
        id: id.0,
        action: def.id.clone(),
        name: own_name,
        icon: links::work_icon(sim, id),
        bounds: bounds(sim, def, plan, text, fmt),
        inputs: sheet_inputs(sim, def, plan, text, fmt),
        fuel: super::fuel::line(sim, def, plan, text, fmt),
        ware: ware::of(sim, def, plan, text, fmt),
        plan: plan_view,
        toward: plan.missing.first().and_then(|r| toward(sim, r)),
        lack: plan
            .missing
            .first()
            .and_then(|r| need::lack_of(sim, r, def.skill, text)),
        station: homestead::station_words(sim, def, true, text, fmt).filter(|_| load.is_none()),
        makes,
        food: def.outputs.first().and_then(|o| {
            let item = content.items.get(o.item);
            let food = super::food::short(sim, o.item, text, fmt);
            let line = food.or_else(|| super::goods::line(sim, item, plan.ql.1, text, fmt));
            let line = line.or_else(|| super::wear_facts::short(sim, o.item, plan.ql.1, text, fmt));
            // What a tool's metal gives goes before what it does in a fight.
            let metal =
                super::gear_facts::metal_named(content, o.item, rules::gear::Work::All, text, fmt);
            let said: Vec<String> = metal.into_iter().chain(line).collect();
            (!said.is_empty()).then(|| said.join(" · "))
        }),
        food_alone: def
            .outputs
            .first()
            .filter(|_| load.is_some())
            .and_then(|o| {
                super::goods::alone(content, content.items.get(o.item), plan.ql.1, text, fmt)
            }),
        project,
        uses: uses(sim, def, text),
        pick: None,
        button,
        one,
        after: one_runs.then(|| after(sim, def, text)),
        one_runs,
        auto_sell: super::auto_sell::button(sim, id, text, fmt),
        ends: None,
        then: None,
        load,
        builds: def.project.is_some(),
        locked,
        progress: run.map(|(_, p)| p),
        rare: rares::strap(sim, id, (plan, rare, turned), text, fmt),
        active,
    }
}

/// The buttons of `def`: Start, or Stop, and Make 1 where it makes something; and
/// whether that is what runs. `active` and `open` say whether it is under way and can
/// begin, with the units `rare`.
fn buttons(
    sim: &Sim,
    def: &ActionDef,
    (active, open, rare): (bool, bool, &Picked),
    load: Option<&LoadView>,
    text: &Text<'_>,
) -> (ButtonView, Option<ButtonView>, bool) {
    if let Some(load) = load {
        return (load.all.clone(), None, false);
    }
    let one = def.project.is_none();
    let work = &sim.world.activity;
    let due = matches!(work, Activity::Working(w) if w.until == Until::Due);
    let one_runs = one && active && due;
    let label = |runs, key| text.get(if runs { "pages.stop" } else { key });
    let button = ButtonView {
        label: label(active && !one_runs, "pages.start"),
        // Rare units go in one at a time.
        enabled: active && !one_runs || open && rare.is_empty(),
        lit: rare.is_empty(),
    };
    let one = one.then(|| ButtonView {
        label: label(
            one_runs,
            if treats(&sim.content, def) {
                "pages.treat_one"
            } else {
                "pages.make_one"
            },
        ),
        // While it makes one after another there is nothing to go back to but that.
        enabled: one_runs || !active && open,
        lit: !rare.is_empty(),
    });
    (button, one, one_runs)
}

/// Whether what `def` does is done to a patient, not made.
pub fn treats(content: &Content, def: &ActionDef) -> bool {
    // check-text: not player text, a skill's id
    content.skills.get(def.skill).id == "healing"
}

/// How many `(least, most)` is, in words (`6-10`).
fn count_words((least, most): (u32, u32)) -> String {
    if least == most {
        least.to_string()
    } else {
        format!("{least}-{most}")
    }
}

/// What one attempt of `def` that works makes, and what comes after it: the work it
/// took the place of, or nothing.
fn after(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> String {
    let ctx = text.ctx();
    let does = match &def.outputs[..] {
        _ if treats(&sim.content, def) => text.get("pages.one_treats"),
        [one] => ctx.text_with("pages.one_makes", &[("count", &count_words(one.count))]),
        // Several things at once have no one number.
        _ => text.get("pages.one_gives"),
    };
    match &rules::work::then(sim, None) {
        Some(Activity::Working(work)) => {
            let what = action_name(sim.content.actions.get(work.action), text);
            ctx.text_with("pages.one_back", &[("does", &does), ("what", &what)])
        }
        Some(Activity::Fighting(_)) => ctx.text_with("pages.one_fight", &[("does", &does)]),
        _ => ctx.text_with("pages.one_stops", &[("does", &does)]),
    }
}

/// How recipe `id` is loaded in its station.
fn load_view(sim: &Sim, id: ActionId, text: &Text<'_>, fmt: &Fmt) -> LoadView {
    let content = &sim.content;
    let ctx = text.ctx();
    let def = content.actions.get(id);
    let can = projects::loadable(sim, id);
    let most = projects::most_units(sim, id);
    let single = !projects::goes_again(content, id);
    let units = if single { 1 } else { most.max(1) };
    let button = |n: u32, lit: bool| ButtonView {
        label: ctx.text_with("bench.load", &[("n", &n)]),
        enabled: can.is_ok(),
        lit,
    };
    let station = homestead::station_words(sim, def, false, text, fmt).unwrap_or_default();
    let rooms = def.station.and_then(|p| sim.world.projects.rooms.get(&p));
    let mut loads: Vec<_> = rooms.map_or_default(|r| r.loads.iter().flatten().collect());
    loads.sort_by_key(|l| (l.done, l.left.remaining()));
    let own = loads.iter().find(|l| l.action == id && !l.done);
    let room = def
        .station
        .and_then(|p| projects::station(content, &sim.world, p))
        .map_or(0, |s| s.room);
    let state = match (own, loads.first()) {
        (Some(load), _) => ctx.text_with(
            "bench.load_own",
            &[("station", &station), ("n", &load.units)],
        ),
        (None, Some(load)) if can == Err(Refusal::Rule(projects::REFUSED_ROOMS_FULL)) => {
            if load.done {
                ctx.text_with("bench.load_waits", &[("station", &station)])
            } else {
                let left = fmt.duration_steps(load.left.remaining().into());
                ctx.text_with("bench.load_full", &[("station", &station), ("left", &left)])
            }
        }
        _ => ctx.text_with("bench.load_room", &[("station", &station), ("room", &room)]),
    };
    LoadView {
        state,
        miss: text.get("bench.load_miss"),
        bar: own.map(|load| BarView::of(load.left, fmt)),
        all: button(units, true),
        one: (units > 1).then(|| button(1, false)),
        single,
    }
}

/// What a project gives once built, in words; how far it is stands beside.
fn built_words(
    sim: &Sim,
    project: ProjectId,
    plan: &Plan,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<String> {
    let def = sim.content.projects.get(project);
    let gives = homestead::gives(def, plan.ql.1, text, fmt);
    // A shed and a boat say what they are for; a station's page does.
    // check-text: not player text, a text key
    let about = text.find(&format!("project.{}.about", def.id));
    match about.filter(|_| def.station.is_none()) {
        Some(about) => vec![about],
        None => gives.into_iter().collect(),
    }
}

/// What a click on the detail's button asks: load the recipe if it goes on by
/// itself; stop it if it runs,
/// else start it unless it can't.
pub fn press(view: &WorkbenchView) -> Vec<Intent> {
    let Some(detail) = &view.detail else {
        return Vec::new();
    };
    if let Some(load) = &detail.load {
        let units = u32::from(load.single);
        return put_in(detail, load.all.enabled, units);
    }
    if detail.active && !detail.one_runs {
        vec![Intent::Run(Command::Stop)]
    } else if detail.button.enabled {
        vec![Intent::Run(Command::Start {
            action: ActionId(detail.id),
            target: None,
            until: if detail.builds {
                Until::Due
            } else {
                Until::Forever
            },
        })]
    } else {
        Vec::new()
    }
}

/// What a click on Make 1 asks: one of the recipe, with the rare units chosen, or that
/// it stops.
pub fn press_one(view: &WorkbenchView) -> Vec<Intent> {
    let detail = view.detail.as_ref();
    let Some(detail) = detail.filter(|d| d.one.as_ref().is_some_and(|one| one.enabled)) else {
        return Vec::new();
    };
    let action = ActionId(detail.id);
    let rare = detail.rare.as_ref().filter(|r| !r.picked.is_empty());
    let asked = match rare {
        _ if detail.one_runs => Command::Stop,
        Some(rare) => Command::Rare(RareCmd::Use {
            action,
            with: rare.picked.clone(),
        }),
        None => Command::Start {
            action,
            target: None,
            until: Until::Due,
        },
    };
    vec![Intent::Run(asked)]
}

/// Loads `units` (0: the most) of the recipe `detail` shows, if it can be.
fn put_in(detail: &RecipeDetail, can: bool, units: u32) -> Vec<Intent> {
    let action = ActionId(detail.id);
    let load = Command::Project(ProjectCmd::Load { action, units });
    can.then_some(Intent::Run(load)).into_iter().collect()
}

/// Where the `BUTTON` item `n` of the picked recipe goes: from [`USES`] on
/// what it goes into.
pub fn source_of(view: &WorkbenchView, n: usize) -> Option<&Place> {
    let detail = view.detail.as_ref()?;
    let n = n.checked_sub(usize::try_from(USES).ok()?)?;
    detail.uses.get(n).map(|(_, _, place)| place)
}

/// What a click on a link to `place` asks: the page, its recipe picked if it
/// names one.
pub fn visit(place: &Place) -> Intent {
    if place.action.is_empty() {
        Intent::Open(PageRef::from_id(&place.page))
    } else {
        Intent::Go(place.clone())
    }
}

/// The `BUTTON` items round a long list; [`USES`] are above them.
pub mod item {
    /// The search box.
    pub const SEARCH: u32 = 50;
    /// Only what can be made now.
    pub const CAN_MAKE: u32 = 51;
    /// The order's menu.
    pub const ORDER: u32 = 52;
    /// The menu of kinds of ingredient.
    pub const USES: u32 = 53;
    /// Everything again.
    pub const CLEAR: u32 = 54;
    /// How many recipes are still to find. 55 is the search's mark, 90 which
    /// quality is used ([`crate::pages::picks::ITEM`]).
    pub const TO_FIND: u32 = 56;
    /// One unit in the station.
    pub const LOAD_ONE: u32 = 57;
    /// Every corpse, one kind after the other.
    pub const BUTCHER_ALL: u32 = 59;
    /// Whether the character cuts corpses between foes.
    pub const BUTCHER: u32 = 58;
    /// The menu of metals.
    pub const METAL: u32 = 60;
    /// One of the recipe, then back to the work before.
    pub const MAKE_ONE: u32 = 61;
    /// What the recipe sells as it is made.
    pub const AUTO_SELL: u32 = 62;
}

/// Does what row `n` of the open `menu` says.
fn choose(filters: &FiltersView, ui: &mut UiState, menu: BenchMenu, n: usize) {
    match menu {
        BenchMenu::Order => ui.bench.order = Order::ALL.get(n).copied().unwrap_or_default(),
        BenchMenu::Quality | BenchMenu::Trap | BenchMenu::TrapFrom | BenchMenu::StepBack => {}
        BenchMenu::Metal => {
            // The first row is every metal.
            let metal = n
                .checked_sub(1)
                .and_then(|n| filters.metals.get(n).copied());
            ui.bench.list_metal(metal);
            ui.bench.reveal = true;
        }
        BenchMenu::Uses => {
            // The first row is every kind.
            ui.bench.uses = n.checked_sub(1).and_then(|n| filters.kinds.get(n).copied());
        }
    }
    ui.scrolls.remove(&ui.page);
}

/// What the pointer asks of a long list's search and filters. Says whether
/// it was theirs alone: an open menu takes the page's click that closes it.
fn filter(filters: &FiltersView, ui: &mut UiState, pointer: &PointerInput) -> bool {
    if let Some(menu) = ui.bench.menu {
        let row = item_of(pointer.clicked, widget::MODAL);
        let rows = filters.menu.as_ref().map_or(0, |menu| menu.rows.len());
        if let Some(n) = row.filter(|&n| n < rows) {
            choose(filters, ui, menu, n);
        }
        if pointer.clicked.is_some() || pointer.released {
            ui.bench.menu = None;
        }
        return true;
    }
    if ui.bench.search.pointer(pointer, item::SEARCH) {
        ui.scrolls.remove(&ui.page);
    }
    let pressed = pointer.clicked.filter(|hit| hit.widget == widget::BUTTON);
    match pressed.map(|hit| hit.item) {
        Some(item::CAN_MAKE) => {
            ui.bench.can_make = !ui.bench.can_make;
            ui.scrolls.remove(&ui.page);
        }
        Some(item::ORDER) => ui.bench.menu = Some(BenchMenu::Order),
        Some(item::METAL) => ui.bench.menu = Some(BenchMenu::Metal),
        Some(item::USES) => ui.bench.menu = Some(BenchMenu::Uses),
        Some(item::CLEAR) => ui.bench.clear(),
        _ => return false,
    }
    true
}

/// Whether the button `item` of the page is off.
pub fn off(view: &WorkbenchView, item: u32) -> bool {
    let detail = view.detail.as_ref();
    match item {
        0 => detail.is_some_and(|d| !d.button.enabled),
        item::MAKE_ONE => {
            let one = detail.and_then(|d| d.one.as_ref());
            one.is_some_and(|one| !one.enabled)
        }
        item::LOAD_ONE => {
            let one = detail.and_then(|d| d.load.as_ref()?.one.as_ref());
            one.is_some_and(|one| !one.enabled)
        }
        item::BUTCHER_ALL => view.butcher.as_ref().is_some_and(|b| !b.all.enabled),
        _ => false,
    }
}

/// What the pointer asks of the Workbench body this frame.
pub fn input(view: &WorkbenchView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let mut intents = Vec::new();
    let pick = view.detail.as_ref().and_then(|d| d.pick.as_ref());
    if let Some(asked) = picks::input(pick, ui, pointer) {
        return asked;
    }
    if let Some(filters) = &view.filters
        && filter(filters, ui, pointer)
    {
        return intents;
    }
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX)));
    }
    let action = |hit| Some(view.recipe(item_of(hit, widget::RECIPE)?)?.action.clone());
    if pointer.pressed {
        ui.bench.pressed = action(pointer.over);
    }
    if item_of(pointer.clicked, widget::RECIPE).is_some() {
        let pressed = ui.bench.pressed.take();
        if let Some(picked) = pressed.or_else(|| action(pointer.clicked)) {
            ui.bench.picked.insert(bench_list::place(ui), picked);
            ui.bench.rare = None;
        }
    }
    let pressed = item_of(pointer.clicked, widget::BUTTON);
    let pressed = pressed.and_then(|n| u32::try_from(n).ok());
    if let Some(butcher) = &view.butcher {
        match pressed {
            Some(item::BUTCHER_ALL) => {
                intents.extend(butcher.first.map(|action| {
                    Intent::Run(Command::Start {
                        action,
                        target: None,
                        until: Until::Forever,
                    })
                }));
                return intents;
            }
            Some(item::BUTCHER) => {
                let on = SettingCmd::Butcher(!butcher.switch.lit);
                intents.push(Intent::Run(Command::Setting(on)));
                return intents;
            }
            _ => {}
        }
    }
    let tray = pointer.clicked.filter(|hit| hit.widget == widget::FIND);
    if tray.is_some_and(|hit| hit.item == finds::hit::MORE) {
        ui.bench.turned = ui.bench.turned.wrapping_add(1);
    }
    if let Some(n) = tray.and_then(|hit| hit.item.checked_sub(finds::hit::PICK))
        && let Some(detail) = view.detail.as_ref()
        && let Some(strap) = detail.rare.as_ref().filter(|s| !s.runs)
        && let Some(tray) = usize::try_from(n).ok().and_then(|n| strap.trays.get(n))
    {
        ui.bench.rare = Some((detail.action.clone(), tray.next.clone()));
    }
    match item_of(pointer.clicked, widget::BUTTON) {
        Some(0) => {
            intents.extend(press(view));
            ui.bench.rare = None;
        }
        Some(n) if u32::try_from(n) == Ok(item::MAKE_ONE) => {
            intents.extend(press_one(view));
            ui.bench.rare = None;
        }
        Some(n) if u32::try_from(n) == Ok(item::AUTO_SELL) => {
            let sheet = view.detail.as_ref().filter(|d| d.auto_sell.is_some());
            let of = sheet.map(|d| ModalOpen::AutoSell(ActionId(d.id)));
            intents.extend(of.map(Intent::Modal));
        }
        // Its tab is the last.
        Some(n) if u32::try_from(n) == Ok(item::TO_FIND) => {
            intents.extend(u8::try_from(view.tabs.len().saturating_sub(1)).map(Intent::Tab));
        }
        Some(n) if u32::try_from(n) == Ok(item::LOAD_ONE) => {
            if let Some(d) = &view.detail
                && let Some(one) = d.load.as_ref().and_then(|load| load.one.as_ref())
            {
                intents.extend(put_in(d, one.enabled, 1));
            }
        }
        Some(n) => intents.extend(source_of(view, n).map(visit)),
        None => {}
    }
    intents
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;
    use rules::event::Discard;
    use rules::state::Rarity;

    /// The tiny content's page, on its carpentry tab, as a workbench.
    fn saw_tab() -> UiState {
        let mut ui = UiState::on(PageRef::Page("woodland".to_owned()));
        ui.tabs.insert(ui.page.clone(), 1);
        ui
    }

    /// Picks `action` on the tab `ui` shows.
    fn pick(ui: &mut UiState, action: &str) {
        let place = bench_list::place(ui);
        ui.bench.picked.insert(place, action.to_owned());
    }

    fn view_of(sim: &Sim, ui: &UiState) -> WorkbenchView {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &sim.content.text);
        build(sim, ui, &text)
    }

    fn grant_logs(sim: &mut Sim, n: u32) {
        let log = sim.content.items.find("log_birch").map(|(i, _)| i).unwrap();
        sim.world
            .bank
            .put(log, Rarity::Common, u64::from(n), Ql(25 * Ql::SCALE));
    }

    #[test]
    fn a_part_that_does_not_stack_shows_as_the_input_it_is() {
        let mut sim = Sim::new(fixtures::with_parts(), 1);
        let content = sim.content.clone();
        let find = |name: &str| content.items.find(name).map(|(i, _)| i).unwrap();
        for ql in [20, 40] {
            let ql = Ql(ql * Ql::SCALE);
            sim.world.grant(&content, find("saw_blade"), 1, ql);
        }
        sim.world
            .grant(&content, find("plank_birch"), 3, Ql(25 * Ql::SCALE));
        let id = content.actions.find("fit_saw").unwrap().0;
        let plan = sim.plan(id, None).unwrap();
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &content.text);
        let fmt = Fmt::of(&ctx);
        let lines = inputs(&sim, content.actions.get(id), &plan, &text, &fmt);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| !l.missing), "{lines:?}");
        assert_eq!(lines[0].item.name, "Saw blade");
        assert_eq!(lines[0].item.ql, "40.00", "the best one");
        assert_eq!((lines[0].held.as_str(), lines[1].held.as_str()), ("2", "3"));
    }

    #[test]
    fn the_detail_leads_with_the_quality_story_of_its_plan() {
        let mut sim = Sim::new(fixtures::tiny(), 1);
        grant_logs(&mut sim, 7);
        let view = view_of(&sim, &saw_tab());
        assert_eq!(view.recipes.len(), 2);
        assert!(view.recipes[0].selected);
        assert!(!view.recipes[0].locked);
        assert!(view.recipes[1].locked, "no oak logs");
        let detail = view.detail.unwrap_or_else(|| panic!("no detail"));
        assert_eq!(detail.action, "saw_plank_birch");
        let id = sim.content.actions.find("saw_plank_birch").unwrap().0;
        let plan = sim.plan(id, None).unwrap();
        assert_eq!(detail.plan.ql, Some((plan.ql.0.0, plan.ql.1.0)));
        assert_eq!(detail.plan.chance_ppb, plan.chance.0);
        assert_eq!(detail.plan.steps, plan.steps);
        assert!(detail.plan.ql_text.ends_with(&detail.plan.ql_span));
        assert_eq!(detail.bounds.len(), 3, "{:?}", detail.bounds);
        assert_eq!(detail.bounds[1].ql, "25.00", "the inputs' quality");
        assert!(detail.bounds[2].ql.starts_with('+'), "the tool adds");
        assert_eq!(detail.inputs.len(), 1);
        let input = &detail.inputs[0];
        assert_eq!(input.item.name, "Birch log");
        assert_eq!(input.item.ql, "25.00");
        assert_eq!(input.held, "7");
        assert_eq!(input.held_text, "7 in bank");
        assert_eq!(input.band, 1, "25 is in the second band");
        assert!(!input.missing);
        assert_eq!(detail.makes, ["Makes 4 × Birch plank"]);
        assert!(detail.button.enabled);
        assert_eq!(detail.locked, None);
        assert_eq!(press(&view_of(&sim, &saw_tab())).len(), 1);
    }

    #[test]
    fn a_line_that_takes_any_of_a_kind_names_and_counts_the_kind() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let mut sim = Sim::new(ctx.game.own.clone(), 1);
        let content = sim.content.clone();
        sim.world.bank.stacks.clear();
        for (id, n) in [("log_birch", 30), ("log_oak", 20)] {
            let (item, _) = content.items.find(id).unwrap();
            sim.world.grant(&content, item, n, Ql(20 * Ql::SCALE));
        }
        let mut ui = UiState::on(PageRef::Page("carpentry".to_owned()));
        let view = view_of(&sim, &ui);
        assert!(view.place("carve_shaft").is_some());
        pick(&mut ui, "carve_shaft");
        let detail = view_of(&sim, &ui).detail.unwrap();
        let input = &detail.inputs[0];
        assert_eq!(
            (input.item.name.as_str(), input.held.as_str()),
            ("Any log", "50")
        );
        assert!(input.held_text.contains(" log"), "{}", input.held_text);
        // Every kind the game's recipes ask for has its words.
        for (_, action) in content.actions.iter() {
            for input in &action.inputs {
                if let Input::Tag { tag, .. } = input {
                    let key = format!("tag.{}", content.tags.name(*tag));
                    assert!(content.text.contains_key(&key), "{key}");
                }
            }
        }
        // And a thing made says what it goes into, a click away.
        let view = view_of(&sim, &ui);
        let first = usize::try_from(USES).unwrap();
        let to = (first..).map_while(|n| source_of(&view, n));
        let smithy = to.filter(|to| to.page == "smithing" && to.tab == 2);
        assert!(smithy.count() > 0, "a shaft is fitted at the smithy");
    }

    #[test]
    fn a_recipe_short_of_inputs_names_them_and_cant_start() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut ui = saw_tab();
        pick(&mut ui, "saw_plank_oak");
        let view = view_of(&sim, &ui);
        assert_eq!(view.selected, Some(1));
        let detail = view.detail.clone().unwrap();
        assert_eq!(detail.action, "saw_plank_oak");
        assert!(detail.inputs[0].missing);
        assert_eq!(detail.inputs[0].item.name, "Oak log");
        assert_eq!(detail.inputs[0].held, "0");
        assert!(detail.locked.is_some());
        assert!(!detail.button.enabled);
        assert_eq!(press(&view), Vec::new());
    }

    #[test]
    fn the_picked_recipe_runs_and_the_button_stops_it() {
        let mut sim = Sim::new(fixtures::tiny(), 1);
        grant_logs(&mut sim, 7);
        let ui = saw_tab();
        let start = press(&view_of(&sim, &ui));
        let [Intent::Run(command)] = start.as_slice() else {
            panic!("{start:?}")
        };
        sim.apply_to(command, &mut Discard).unwrap();
        sim.apply_to(&Command::Advance { steps: 12 }, &mut Discard)
            .unwrap();
        let view = view_of(&sim, &ui);
        assert!(view.recipes[0].active);
        let detail = view.detail.clone().unwrap();
        assert!(detail.active);
        assert_eq!(detail.progress, Some((12, detail.plan.steps)));
        assert_eq!(detail.button.label, "Stop");
        assert_eq!(press(&view), [Intent::Run(Command::Stop)]);
    }

    #[test]
    fn a_pick_the_tab_does_not_have_shows_its_first() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut ui = saw_tab();
        pick(&mut ui, "fell_birch");
        assert_eq!(view_of(&sim, &ui).selected, Some(0));
        assert_eq!(view_of(&sim, &UiState::default()), WorkbenchView::default());
    }
}
