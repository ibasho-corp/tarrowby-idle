//! The Workbench body (architecture §13.6, design `ui.md` §3): a crafting
//! page's tabs, its recipe list on the left and the picked recipe's
//! detail on the right. The detail leads with the quality story (the
//! range a success makes, and what bounds it: what the skill allows, the
//! inputs' quality, the tool's term), then the chance, pips, time and
//! familiarity, every input with the quality it will use and how many the
//! bank holds, the tool's quality and damage, what it makes, the gain and
//! items per hour, and Start or Stop under the attempt's bar. Every number
//! is the recipe's `Sim::plan`.
//!
//! A click on a recipe picks it; on the button starts or stops it; on a
//! tab shows it (ADR-0011: the pointer only). The shell scrolls the list
//! ([`crate::shell::scroll`]). Improve and Repair tabs come with their system (ticket T19).

use rules::content::kinds::action::{ActionDef, ActionKind, Input};
use rules::state::Until;
use rules::units::Ql;
use rules::work::plan::Plan;
use rules::work::quality;
use rules::{ActionId, Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::{
    Place, PlanLabels, PlanView, action_icon, action_name, item_name, plan_view, refusal_text,
    running, source, toward,
};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, SelectRef};
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef, StackChip, TabView};

/// A recipe in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RecipeRow {
    /// The action's id.
    pub action: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Whether it can't start now.
    pub locked: bool,
    /// Whether it is the action running.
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
    /// The same in words (`10 in bank`).
    pub held_text: String,
    /// Whether the bank has too few.
    pub missing: bool,
    /// Where it is made, when the bank has too few: a click goes there.
    pub source: Option<Place>,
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
    /// The tool's damage in words.
    pub tool_damage: Option<String>,
    /// The station it needs, by name.
    pub station: Option<String>,
    /// The work that takes what it makes, each with its icon and its name: a
    /// click goes there.
    pub uses: Vec<(IconRef, String, Place)>,
    /// What a success makes (`3-4 × Birch plank`).
    pub makes: Vec<String>,
    /// What a meal of it is, in a line, for a dish.
    pub food: Option<String>,
    /// Why it can't start, if it can't.
    pub locked: Option<String>,
    /// How far the player's skill is toward the level it needs, when that
    /// is why.
    pub toward: Option<(u32, u32)>,
    /// Start, or Stop while it runs.
    pub button: ButtonView,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// Whether it is the action running.
    pub active: bool,
}

/// A crafting page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WorkbenchView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The tab's recipes.
    pub recipes: Vec<RecipeRow>,
    /// The recipe picked, in `recipes`.
    pub selected: u16,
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
}

/// The Workbench body of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> WorkbenchView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return WorkbenchView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let planned: Vec<(ActionId, Plan)> = tabs.get(shown).map_or_default(|(_, actions)| {
        actions
            .iter()
            .filter_map(|&a| sim.plan(a, None).ok().map(|p| (a, p)))
            .collect()
    });
    let picked = ui
        .selection
        .get(&ui.page)
        .map_or(0, |&i| usize::from(i))
        .min(planned.len().saturating_sub(1));
    let run = running(sim);
    let recipes = planned
        .iter()
        .enumerate()
        .map(|(i, (id, plan))| {
            let def = sim.content.actions.get(*id);
            let why = plan.missing.first();
            RecipeRow {
                action: def.id.clone(),
                name: action_name(def, text),
                icon: action_icon(&sim.content, def),
                locked: why.is_some(),
                active: run.is_some_and(|(a, _)| a == *id),
                progress: run.filter(|(a, _)| a == id).map(|(_, p)| p),
                best: (!def.outputs.is_empty())
                    .then(|| (fmt.ql(plan.ql.1.0), ql_band(plan.ql.1.0))),
                toward: why.and_then(|r| toward(sim, r)),
                selected: i == picked,
                note: why.map_or_else(|| fmt.chance(plan.chance.0), |r| refusal_text(sim, r, text)),
            }
        })
        .collect();
    let detail = planned
        .get(picked)
        .map(|(id, plan)| Box::new(detail(sim, *id, plan, text, &fmt)));
    WorkbenchView {
        tabs: super::tab_views(page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        recipes,
        selected: u16::try_from(picked).unwrap_or(u16::MAX),
        detail,
        labels: PlanLabels::of(sim, planned.get(picked).map(|(id, _)| *id), text),
        takes: text.get("bench.takes"),
        bounds: text.get("bench.bounds"),
        uses: text.get("bench.uses"),
    }
}

/// How many of the bank's units and instances `input` asks for, of any
/// quality.
fn held(sim: &Sim, input: &Input) -> u64 {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let fits = |i: rules::ItemId| match input {
        Input::Item { item, .. } => i == *item,
        Input::Tag { tag, .. } => content.items.get(i).tags.contains(tag),
    };
    let stacks = bank.stacks.iter().filter(|(key, _)| fits(key.item));
    let instances = bank.instances.values().filter(|i| fits(i.item));
    stacks
        .map(|(_, s)| s.count)
        .chain(instances.map(|_| 1))
        .sum()
}

/// The inputs of `def` as `plan` takes them, in order.
fn inputs(sim: &Sim, def: &ActionDef, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> Vec<InputLine> {
    let content = &sim.content;
    let mut takes = plan.takes.iter().peekable();
    def.inputs
        .iter()
        .map(|input| {
            let (count, fits): (u32, &dyn Fn(rules::ItemId) -> bool) = match input {
                Input::Item { item, count, .. } => (*count, &move |i| i == *item),
                Input::Tag { tag, count, .. } => {
                    (*count, &move |i| content.items.get(i).tags.contains(tag))
                }
            };
            let take = takes.next_if(|t| fits(t.item));
            let item = take.map(|t| t.item).or_else(|| match input {
                Input::Item { item, .. } => Some(*item),
                Input::Tag { tag, .. } => content
                    .items_with_tag
                    .get(tag)
                    .and_then(|items| items.first().copied()),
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
                ql: take.map_or_default(|t| fmt.ql(t.ql.0)),
            };
            let held = fmt.count(i64::try_from(held(sim, input)).unwrap_or(i64::MAX));
            let made = item
                .filter(|_| take.is_none())
                .and_then(|item| source(sim, item));
            let words = match &made {
                Some(place) => {
                    let page = text.get(&format!("page.{}", place.page));
                    text.ctx()
                        .text_with("bench.source", &[("held", &held), ("page", &page)])
                }
                None if any.is_some() && take.is_some() => text
                    .ctx()
                    .text_with("bench.held_any", &[("held", &held), ("item", &own)]),
                None => text.ctx().text_with("bench.held", &[("held", &held)]),
            };
            InputLine {
                held_text: words,
                item: chip,
                band: take.map_or(0, |t| ql_band(t.ql.0)),
                held,
                missing: take.is_none(),
                source: made,
            }
        })
        .collect()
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
    if def.kind == ActionKind::Make {
        parts.push(part("bench.ql_skill", core.ql_cap_make.at(eff)));
        let units: u64 = plan.takes.iter().map(|t| u64::from(t.count)).sum();
        let sum: u64 = plan
            .takes
            .iter()
            .map(|t| u64::from(t.count) * u64::from(t.ql.0))
            .sum();
        if let Some(avg) = sum.checked_div(units) {
            parts.push(part(
                "bench.ql_inputs",
                Ql(u32::try_from(avg).unwrap_or(u32::MAX)),
            ));
        }
        if plan.tool.is_some() {
            let mut tool = part("bench.ql_tool", quality::tool_term(core, plan.tool_ql));
            tool.ql.insert(0, '+');
            parts.push(tool);
        }
    } else {
        parts.push(part("bench.ql_skill", core.ql_from_skill.at(eff)));
        if let Some(cap) = def.source_cap {
            parts.push(part("bench.ql_source", cap));
        }
    }
    parts
}

/// Whether `def` takes `item`, by itself or by its kind.
pub fn takes(sim: &Sim, def: &ActionDef, item: rules::ItemId) -> bool {
    def.uses_up(&sim.content, item)
}

/// The work that takes what `def` makes, in the pages' order.
fn uses(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> Vec<(IconRef, String, Place)> {
    let content = &sim.content;
    let mut out = Vec::new();
    for (_, page) in content.pages.iter() {
        for (tab, (_, actions)) in (0u8..).zip(super::tabs(sim, page)) {
            for action in actions.into_iter().map(|a| content.actions.get(a)) {
                if def.outputs.iter().any(|o| takes(sim, action, o.item)) {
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

/// The `BUTTON` items of what a thing goes into start here, past its
/// inputs'.
pub const USES: u32 = 100;

/// The detail of recipe `id`, whose plan is `plan`.
fn detail(sim: &Sim, id: ActionId, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> RecipeDetail {
    let content = &sim.content;
    let ctx = text.ctx();
    let def = content.actions.get(id);
    let run = running(sim).filter(|(a, _)| *a == id);
    let locked = plan.missing.first().map(|r| refusal_text(sim, r, text));
    let plan_view = plan_view(sim, def, plan, text, fmt);
    let makes = def
        .outputs
        .iter()
        .map(|o| {
            let (lo, hi) = o.count;
            let count = if lo == hi {
                lo.to_string()
            } else {
                format!("{lo}-{hi}")
            };
            let name = item_name(content, o.item, text);
            ctx.text_with("bench.makes", &[("count", &count), ("item", &name)])
        })
        .collect();
    let tool_damage = plan_view
        .tool
        .as_ref()
        .map(|t| ctx.text_with("bench.damage", &[("damage", &t.damage)]));
    let active = run.is_some();
    RecipeDetail {
        id: id.0,
        action: def.id.clone(),
        name: action_name(def, text),
        icon: action_icon(content, def),
        bounds: bounds(sim, def, plan, text, fmt),
        inputs: inputs(sim, def, plan, text, fmt),
        plan: plan_view,
        tool_damage,
        toward: plan.missing.first().and_then(|r| toward(sim, r)),
        station: def
            .station
            .map(|p| text.get(&format!("project.{}", content.projects.get(p).id))),
        makes,
        food: def.outputs.first().and_then(|o| {
            let food = content.items.get(o.item).food.as_ref()?;
            Some(super::food::short(content, food, text, fmt))
        }),
        uses: uses(sim, def, text),
        button: ButtonView {
            label: text.get(if active { "pages.stop" } else { "pages.start" }),
            enabled: active || locked.is_none(),
            lit: true,
        },
        locked,
        progress: run.map(|(_, p)| p),
        active,
    }
}

/// What a click on the detail's button asks: stop the recipe if it runs,
/// else start it unless it can't.
pub fn press(view: &WorkbenchView) -> Vec<Intent> {
    let Some(detail) = &view.detail else {
        return Vec::new();
    };
    if detail.active {
        vec![Intent::Run(Command::Stop)]
    } else if detail.button.enabled {
        vec![Intent::Run(Command::Start {
            action: ActionId(detail.id),
            target: None,
            until: Until::Forever,
        })]
    } else {
        Vec::new()
    }
}

/// Where the `BUTTON` item `n` of the picked recipe goes: its `n - 1`th
/// input's source, or from [`USES`] on what it goes into.
pub fn source_of(view: &WorkbenchView, n: usize) -> Option<&Place> {
    let detail = view.detail.as_ref()?;
    let first = usize::try_from(USES).ok()?;
    if let Some(n) = n.checked_sub(first) {
        return detail.uses.get(n).map(|(_, _, place)| place);
    }
    detail.inputs.get(n.checked_sub(1)?)?.source.as_ref()
}

/// What the pointer asks of the Workbench body this frame.
pub fn input(view: &WorkbenchView, pointer: &PointerInput) -> Vec<Intent> {
    let mut intents = Vec::new();
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX)));
    }
    if let Some(row) = item_of(pointer.clicked, widget::RECIPE) {
        intents.push(Intent::Select(SelectRef::Body(
            u16::try_from(row).unwrap_or(u16::MAX),
        )));
    }
    match item_of(pointer.clicked, widget::BUTTON) {
        Some(0) => intents.extend(press(view)),
        Some(n) => intents.extend(source_of(view, n).cloned().map(Intent::Go)),
        None => {}
    }
    intents
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::intent::PageRef;
    use rules::content::fixtures;
    use rules::event::Discard;
    use rules::state::Rarity;

    /// The tiny content's page, on its carpentry tab, as a workbench.
    fn saw_tab() -> UiState {
        let mut ui = UiState::on(PageRef::Page("woodland".to_owned()));
        ui.tabs.insert(ui.page.clone(), 1);
        ui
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
        let at = view.recipes.iter().position(|r| r.action == "carve_shaft");
        let at = at.and_then(|at| u16::try_from(at).ok()).unwrap();
        ui.selection.insert(ui.page.clone(), at);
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
        let smithy = to.filter(|to| to.page == "smithing" && to.tab == 1);
        assert!(smithy.count() > 0, "a shaft is fitted at the smithy");
    }

    #[test]
    fn a_recipe_short_of_inputs_names_them_and_cant_start() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut ui = saw_tab();
        ui.selection.insert(ui.page.clone(), 1);
        let view = view_of(&sim, &ui);
        assert_eq!(view.selected, 1);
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
    fn a_selection_past_the_list_picks_its_last() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut ui = saw_tab();
        ui.selection.insert(ui.page.clone(), 40);
        assert_eq!(view_of(&sim, &ui).selected, 1);
        assert_eq!(view_of(&sim, &UiState::default()), WorkbenchView::default());
    }
}
