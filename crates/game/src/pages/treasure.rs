//! The Treasure tab of the Digging page (tickets 0388, 0389): the caskets
//! to open and what the last one held, and beside them the trail of the map
//! being followed, every step of it shown, with a button to the place of the
//! one to do now.

use rules::bank_cmd::BankCmd;
use rules::caskets;
use rules::event::Event;
use rules::hunt::camps;
use rules::{CasketId, Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::{Place, action_icon, action_name, refusal_text, tab_views, tabs};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::shell::toasts;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The `BUTTON` items of the page.
pub mod item {
    /// Goes to the place of the step to do now.
    pub const GO: u32 = 1;
    /// Opens the first casket, the others after it.
    pub const OPEN: u32 = 10;
}

/// A kind of casket held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CasketRow {
    /// Its dense id, for its intents (not shown).
    #[serde(skip)]
    pub id: u16,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many are held.
    pub count: String,
    /// Why it can't be opened now.
    pub why: Option<String>,
    /// Opens one.
    pub button: ButtonView,
}

/// A step of the trail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StepRow {
    /// Its work's icon.
    pub icon: IconRef,
    /// The work and its page, in words.
    pub name: String,
    /// How many are done of how many.
    pub count: String,
    /// The same as numbers.
    pub done: (u32, u32),
    /// Whether it is the one to do now.
    pub now: bool,
}

/// The trail being followed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TrailView {
    /// Its steps, in order.
    pub steps: Vec<StepRow>,
    /// What it ends at: its icon and words.
    pub end: (IconRef, String),
    /// Goes to the step to do now.
    pub go: ButtonView,
    /// Where that is (not shown).
    #[serde(skip)]
    pub place: Place,
}

/// The Treasure tab's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TreasureView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The heads of its two sides.
    pub heads: [String; 2],
    /// The caskets held.
    pub caskets: Vec<CasketRow>,
    /// Where caskets come from.
    pub about: String,
    /// What the last one opened held: its name, then each thing's icon and
    /// words.
    pub opened: Option<(String, Vec<(IconRef, String)>)>,
    /// The trail followed.
    pub trail: Option<TrailView>,
    /// What the trail's side says under it: the maps that wait, or where a map
    /// comes from.
    pub note: String,
}

/// The Treasure tab of the page `ui` shows.
// check-text: not a data name, text keys
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> TreasureView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return TreasureView::default();
    };
    let content = &sim.content;
    let (ctx, fmt) = (text.ctx(), Fmt::of(text.ctx()));
    let all = tabs(sim, page);
    let shown = super::shown_tab(ui, all.len());
    let state = &sim.world.veins.caskets;
    let named = |id: CasketId| {
        let def = content.caskets.get(id);
        let name = text.get(&format!("casket.{}", def.id));
        (
            IconRef::new(def.icon.clone()).with_book(Some(Entry::Casket(id))),
            name,
        )
    };
    // The plainest first.
    // A camp's chests are the Combat page's.
    let own = state.held.iter().map(|(&id, &n)| (id, n));
    let own = own.filter(|&(id, _)| !camps::is_chest(content, id));
    let mut all_held: Vec<(CasketId, u32)> = own.collect();
    all_held.sort_by_key(|&(id, _)| content.caskets.get(id).coins);
    let held = all_held.into_iter().map(|(id, n)| {
        let (icon, name) = named(id);
        let why = caskets::can_open(sim, id).err();
        CasketRow {
            id: id.0,
            icon,
            name,
            count: fmt.count(i64::from(n)),
            button: ButtonView {
                label: text.get("treasure.open"),
                enabled: why.is_none(),
                lit: true,
            },
            why: why.map(|why| refusal_text(sim, &why, text)),
        }
    });
    let trail = state.trail.as_ref().and_then(|trail| {
        let now = trail.at()?;
        let steps = trail.steps.iter().enumerate().map(|(n, step)| {
            let def = content.actions.get(step.action);
            let page = content.skills.get(def.skill).page;
            let page =
                page.map_or_default(|p| text.get(&format!("page.{}", content.pages.get(p).id)));
            let action = action_name(def, text);
            StepRow {
                icon: action_icon(content, def),
                name: ctx.text_with("treasure.step", &[("page", &page), ("action", &action)]),
                count: ctx.text_with("guide.count", &[("n", &step.done), ("of", &step.need)]),
                done: (step.done, step.need),
                now: n == now,
            }
        });
        let ends = content.caskets.get(trail.of).ends;
        let (icon, name) = ends.map_or_default(named);
        Some(TrailView {
            steps: steps.collect(),
            end: (icon, name),
            go: ButtonView {
                label: text.get("treasure.go"),
                enabled: true,
                lit: true,
            },
            place: place_of(sim, trail.steps[now].action),
        })
    });
    let waiting: u32 = state.maps.values().sum();
    let every = content.caskets.iter().find(|(_, c)| c.from.is_some());
    let every = every.map_or(0, |(_, c)| c.every);
    TreasureView {
        tabs: tab_views(sim, page, &all, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        heads: [text.get("treasure.caskets"), text.get("treasure.map")],
        caskets: held.collect(),
        about: ctx.text_with("treasure.about", &[("time", &fmt.duration_steps(every))]),
        opened: ui.opened.as_ref().map(|(id, events)| {
            let name = named(*id).1;
            let title = ctx.text_with("treasure.held", &[("casket", &name)]);
            (title, lines(sim, events, text, &fmt))
        }),
        note: match (waiting, &trail) {
            (0, None) => text.get("treasure.no_map"),
            (0, Some(_)) => text.get("treasure.no_hurry"),
            (1, _) => text.get("treasure.one_waits"),
            (n, _) => ctx.text_with("treasure.waits", &[("n", &n)]),
        },
        trail,
    }
}

/// What the casket that was opened with `events` held, a line a thing.
pub fn lines(sim: &Sim, events: &[Event], text: &Text<'_>, fmt: &Fmt) -> Vec<(IconRef, String)> {
    let parts = toasts::parts(events, sim, text).into_iter();
    parts
        .map(|(part, icon)| (IconRef::new(icon), toasts::words(&part, text, fmt)))
        .collect()
}

/// Where the work `action` is done.
fn place_of(sim: &Sim, action: rules::ActionId) -> Place {
    let content = &sim.content;
    let found = content.pages.iter().find_map(|(_, page)| {
        let all = tabs(sim, page);
        let tab = all.iter().position(|(_, a)| a.contains(&action))?;
        Some((page.id.clone(), u8::try_from(tab).unwrap_or(0)))
    });
    let (page, tab) = found.unwrap_or_default();
    Place {
        page,
        tab,
        action: content.actions.get(action).id.clone(),
    }
}

/// What the pointer asks of the tab this frame.
pub fn input(view: &TreasureView, pointer: &PointerInput) -> Vec<Intent> {
    let mut intents = Vec::new();
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX)));
    }
    let pressed = item_of(pointer.clicked, widget::BUTTON);
    let pressed = pressed.and_then(|n| u32::try_from(n).ok());
    match (pressed, &view.trail) {
        (Some(item::GO), Some(trail)) => intents.push(Intent::Go(trail.place.clone())),
        (Some(n), _) if n >= item::OPEN => {
            let row = usize::try_from(n - item::OPEN).ok();
            let row = row.and_then(|n| view.caskets.get(n));
            if let Some(row) = row.filter(|row| row.button.enabled) {
                let open = BankCmd::Open(CasketId(row.id));
                intents.push(Intent::Run(Command::Bank(open)));
            }
        }
        _ => {}
    }
    intents
}
