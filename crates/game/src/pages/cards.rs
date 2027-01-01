//! The Cards body (architecture §13.6, design `ui.md` §3): a gathering
//! page's tabs and a grid of action cards. Each card leads
//! with what the player weighs (the chance, the gain pips, the time and
//! the quality it will make), then what it uses and its familiarity; the
//! running card shows its attempt's progress. A locked card stays in
//! sight with its reason. Every number is the action's `Sim::plan`.
//!
//! A click on a card starts it, or stops it if it is running; a click on
//! a tab shows it (ADR-0011: the pointer only). The shell scrolls the grid
//! ([`crate::shell::scroll`]).

use rules::content::kinds::action::{ActionDef, Input};
use rules::content::kinds::item::ItemDef;
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::settings::SettingCmd;
use rules::state::Until;
use rules::{ActionId, Command, Mult, Sim};
use serde::Serialize;
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;

use super::need::{self, NeedView};
use super::trails::{self, TrailCard};
use super::veins::{self, PureView, RockView};
use super::{
    PlanLabels, PlanView, action_name, plan_view, refusal_text, running, toward, toward_text,
};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// One action card.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CardView {
    /// The action's dense id, for its intents (not shown).
    #[serde(skip)]
    pub id: u16,
    /// The action's id.
    pub action: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Why it can't start, if it can't.
    pub locked: Option<String>,
    /// What that is for want of, and where it is had; none for a level this
    /// very page raises.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// How far the player's skill is toward the level it needs, when that
    /// is why.
    pub toward: Option<(u32, u32)>,
    /// The same in words (`Woodcutting 4.93 of 5`).
    pub toward_text: String,
    /// Start, or Stop while it runs.
    pub button: ButtonView,
    /// One attempt's numbers.
    pub plan: PlanView,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// Whether it is the action running.
    pub active: bool,
    /// Whether it has never been done.
    pub new: bool,
    /// What it gives, in a sentence.
    pub about: String,
    /// Of what it uses up only to be faster: how much faster, and what comes when
    /// there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub speeds: Vec<String>,
    /// When it stops, and what goes on then: of the card at work and of the one the
    /// pointer is over.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<String>,
    /// How far the taming it is has come, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trust: Option<String>,
    /// Of a search for metal its chance of a pure seam, and of a pure seam what its last
    /// ore brings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pure: Option<PureView>,
    /// How far the trail it is has been followed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail: Option<TrailCard>,
}

/// A gathering page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CardsView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The tab's cards.
    pub cards: Vec<CardView>,
    /// The labels of their numbers.
    pub labels: PlanLabels,
    /// Whether anything runs, here or on another page.
    pub busy: bool,
    /// The page's id: whose place a card with no picture of its own shows.
    pub page: String,
    /// What the road to it gives, once a stretch is laid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road: Option<super::roads::RoadTag>,
    /// The rock face, on the tab of its veins: its rows in place of the grid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rock: Option<Box<RockView>>,
    /// Whether fights open with the bow, on the page of the skill it uses; lit
    /// while they do.
    pub bow: Option<ButtonView>,
}

/// The `BUTTON` item of a page of cards: the bow's switch.
pub const BOW: u32 = 0;
/// What `def` is for, in a sentence: its own words, or those of what it gives.
// check-text: not a data name, text keys
fn about(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> String {
    let own = || text.find(&format!("action.{}.about", def.id));
    let gives = || {
        def.gives(&sim.content).next().map_or_default(|item| {
            let item = &sim.content.items.get(item).id;
            text.get(&format!("item.{item}.about"))
        })
    };
    own().unwrap_or_else(gives)
}

/// `input` within a line of text (`bait`).
pub fn in_line(sim: &Sim, input: &Input, text: &Text<'_>) -> String {
    match input {
        Input::Item { item, .. } => super::item_in_line(&sim.content, *item, text),
        Input::Tag { tag, .. } => super::some_of(&sim.content, *tag, text),
    }
}

/// What `def` has of being faster with what it `uses` up, which it goes `without` now
/// or not ([`ActionDef::without`]).
// check-text: not a data name, text keys
fn speeds(
    sim: &Sim,
    def: &ActionDef,
    (without, uses): (bool, &[NeedView]),
    text: &Text<'_>,
) -> Vec<String> {
    let (Some(by), Some(input)) = (def.without, def.inputs.first()) else {
        return Vec::new();
    };
    let what = in_line(sim, input, text);
    // One decimal, where it is no whole number.
    let tenths = by.0 * 10 / Mult::SCALE;
    let times = match (tenths / 10, tenths % 10) {
        (whole, 0) => whole.to_string(),
        (whole, part) => format!("{whole}{}{part}", Fmt::of(text.ctx()).decimal()),
    };
    let words = [("what", &what as _), ("times", &times as _)];
    let say = |key| text.ctx().text_with(key, &words);
    let then = match (without, uses.iter().any(|need| need.short)) {
        (false, _) => "card.runs_out",
        (true, true) => "card.has_none",
        (true, false) => "card.not_used",
    };
    vec![say("card.speeds"), say(then)]
}

/// The card of action `id` in `sim`'s world, or none for an action that
/// can't be planned yet.
pub fn card(sim: &Sim, id: ActionId, text: &Text<'_>, fmt: &Fmt) -> Option<CardView> {
    let def = sim.content.actions.get(id);
    let plan = sim.plan(id, None).ok()?;
    let run = running(sim).filter(|(a, _)| *a == id);
    let locked = plan.missing.first().map(|r| refusal_text(sim, r, text));
    let mut plan_view = plan_view(sim, def, &plan, text, fmt);
    // A card has room for the tool only while there is none.
    plan_view.asks_tool = plan_view.asks_tool.filter(|need| need.short);
    Some(CardView {
        id: id.0,
        action: def.id.clone(),
        name: action_name(def, text),
        icon: links::work_icon(sim, id),
        locked,
        lack: plan
            .missing
            .first()
            .and_then(|r| need::lack_of(sim, r, def.skill, text)),
        toward: plan.missing.first().and_then(|r| toward(sim, r)),
        toward_text: plan
            .missing
            .first()
            .map_or_else(String::new, |r| toward_text(sim, r, text, fmt)),
        button: ButtonView {
            label: text.get(if run.is_some() {
                "pages.stop"
            } else {
                "pages.start"
            }),
            enabled: run.is_some() || plan.missing.is_empty(),
            lit: run.is_none() && plan.missing.is_empty(),
        },
        progress: run.map(|(_, p)| p),
        active: run.is_some(),
        about: about(sim, def, text),
        speeds: speeds(sim, def, (plan.without, &plan_view.uses), text),
        stops: Vec::new(),
        trust: super::ranch::trust(sim, def, text),
        pure: veins::pure(sim, id, text, fmt),
        trail: trails::card(sim, &plan, text, fmt),
        new: plan_view.familiarity.done == 0,
        plan: plan_view,
    })
}

/// The Cards body of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> CardsView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return CardsView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let first = tabs.get(shown).and_then(|(_, a)| a.first().copied());
    let cards: Vec<CardView> = tabs.get(shown).map_or_default(|(_, actions)| {
        actions
            .iter()
            .filter_map(|&a| card(sim, a, text, &fmt))
            .collect()
    });
    let rock = (super::layout(sim, ui) == Some(PageLayout::Rock))
        .then(|| veins::build(sim, &cards, text, &fmt))
        .flatten();
    CardsView {
        rock: rock.map(Box::new),
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        cards,
        labels: PlanLabels::of(sim, first, text),
        busy: running(sim).is_some(),
        page: page.id.clone(),
        road: super::roads::tag(sim, &page.hosts, text),
        bow: bow(sim, page, text),
    }
}

/// The switch of the bow on `page`, if a bow's skill is on it.
fn bow(sim: &Sim, page: &PageDef, text: &Text<'_>) -> Option<ButtonView> {
    let mut items = sim.content.items.iter();
    let shoots = |(_, def): (_, &ItemDef)| {
        let skill = def.shoots.as_ref().and_then(|s| s.skill);
        skill.is_some_and(|s| page.hosts.contains(&s))
    };
    let on = !sim.world.settings.no_bow;
    // check-text: not player text, text keys
    let label = if on { "bow.first_on" } else { "bow.first_off" };
    items.any(shoots).then(|| ButtonView {
        label: text.get(label),
        enabled: true,
        lit: on,
    })
}

/// What a click on card `i` asks: stop it if it runs, else start it
/// unless it is locked.
pub fn click(view: &CardsView, i: usize) -> Vec<Intent> {
    let Some(card) = view.cards.get(i) else {
        return Vec::new();
    };
    if card.active {
        vec![Intent::Run(Command::Stop)]
    } else if card.locked.is_none() {
        vec![Intent::Run(Command::Start {
            action: ActionId(card.id),
            target: None,
            until: Until::Forever,
        })]
    } else {
        Vec::new()
    }
}

/// The item of `hit` if it is `widget`'s.
pub fn item_of(hit: Option<Hit>, widget: shuyi::ui::frame::WidgetKey) -> Option<usize> {
    hit.filter(|h| h.widget == widget)
        .and_then(|h| usize::try_from(h.item).ok())
}

/// What the pointer asks of the Cards body this frame.
pub fn input(view: &CardsView, pointer: &PointerInput) -> Vec<Intent> {
    let mut intents = Vec::new();
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX)));
    }
    if let Some(i) = item_of(pointer.clicked, widget::CARD) {
        intents.extend(click(view, i));
    }
    intents.extend(super::roads::tag_input(view.road.as_ref(), pointer));
    if let (Some(rock), Some(n)) = (&view.rock, item_of(pointer.clicked, widget::BUTTON)) {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        intents.extend(veins::pressed(rock, n));
    }
    if let Some(bow) = &view.bow
        && item_of(pointer.clicked, widget::BUTTON) == Some(BOW as usize)
    {
        let on = SettingCmd::Bow(!bow.lit);
        intents.push(Intent::Run(Command::Setting(on)));
    }
    intents
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::intent::PageRef;
    use rules::content::fixtures;
    use rules::event::Discard;

    fn woodland() -> UiState {
        UiState::on(PageRef::Page("woodland".to_owned()))
    }

    fn view_of(sim: &Sim, ui: &UiState) -> CardsView {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &sim.content.text);
        build(sim, ui, &text)
    }

    fn id(sim: &Sim, action: &str) -> ActionId {
        sim.content
            .actions
            .find(action)
            .map_or_else(|| panic!("no {action}"), |(id, _)| id)
    }

    #[test]
    fn a_cards_numbers_are_its_plans() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let view = view_of(&sim, &woodland());
        let names: Vec<&str> = view.tabs.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(view.tabs.len(), 2, "{names:?}");
        assert!(view.tabs[0].current);
        let birch = &view.cards[0];
        assert_eq!(birch.action, "fell_birch");
        assert_eq!(birch.name, "Fell Birch");
        let plan = sim.plan(id(&sim, "fell_birch"), None).unwrap();
        assert_eq!(birch.plan.chance_ppb, plan.chance.0);
        assert_eq!(birch.plan.steps, plan.steps);
        assert_eq!(birch.plan.ql, Some((plan.ql.0.0, plan.ql.1.0)));
        assert_eq!(birch.plan.stars, plan.stars);
        assert_eq!(birch.locked, None);
        assert!(birch.new);
        let tool = birch
            .plan
            .tool
            .as_ref()
            .unwrap_or_else(|| panic!("no tool"));
        assert_eq!(tool.name, "Hatchet");
        assert!(!birch.active);
    }

    #[test]
    fn a_card_above_the_skill_is_locked_and_says_why() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let view = view_of(&sim, &woodland());
        let oak = &view.cards[1];
        assert_eq!(oak.action, "fell_oak");
        let why = oak.locked.as_deref().unwrap_or_else(|| panic!("open"));
        assert!(why.contains("Woodcutting") && why.contains("10"), "{why}");
        let (have, need) = oak.toward.unwrap_or_else(|| panic!("no way to go"));
        assert_eq!(need, 10_000_000);
        assert!(have < need, "{have}");
        assert_eq!(click(&view, 1), Vec::new(), "a locked card starts nothing");
    }

    #[test]
    fn a_card_without_its_tool_says_so() {
        let mut sim = Sim::new(fixtures::tiny(), 1);
        let hatchet = sim.content.items.find("hatchet").map(|(i, _)| i).unwrap();
        sim.world
            .bank
            .instances
            .retain(|_, inst| inst.item != hatchet);
        let view = view_of(&sim, &woodland());
        let birch = &view.cards[0];
        assert_eq!(birch.plan.tool, None);
        let why = birch.locked.as_deref().unwrap_or_else(|| panic!("open"));
        assert!(why.contains("hatchet"), "{why}");
        assert_eq!(birch.toward, None, "a tool is no level to reach");
    }

    #[test]
    fn the_running_card_shows_its_progress_and_a_click_stops_it() {
        let mut sim = Sim::new(fixtures::tiny(), 1);
        let ui = woodland();
        let view = view_of(&sim, &ui);
        let start = click(&view, 0);
        let [Intent::Run(command)] = start.as_slice() else {
            panic!("{start:?}")
        };
        sim.apply_to(command, &mut Discard).unwrap();
        sim.apply_to(&Command::Advance { steps: 30 }, &mut Discard)
            .unwrap();
        let view = view_of(&sim, &ui);
        let birch = &view.cards[0];
        assert!(birch.active);
        assert_eq!(birch.progress, Some((30, birch.plan.steps)));
        assert!(!view.cards[1].active);
        assert_eq!(click(&view, 0), [Intent::Run(Command::Stop)]);
        assert_eq!(click(&view, 9), Vec::new());
    }

    #[test]
    fn the_second_tab_lists_its_skills_actions() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut ui = woodland();
        ui.tabs.insert(ui.page.clone(), 1);
        let view = view_of(&sim, &ui);
        assert_eq!(view.tab, 1);
        assert!(view.tabs[1].current);
        let ids: Vec<&str> = view.cards.iter().map(|c| c.action.as_str()).collect();
        assert_eq!(ids, ["saw_plank_birch", "saw_plank_oak"]);
        let saw = &view.cards[0];
        assert_eq!(saw.plan.takes.len(), 0, "no logs in a new world's bank");
        assert!(saw.locked.is_some());
    }

    #[test]
    fn a_page_that_isnt_a_content_page_has_no_cards() {
        let sim = Sim::new(fixtures::tiny(), 1);
        assert_eq!(view_of(&sim, &UiState::default()), CardsView::default());
    }
}
