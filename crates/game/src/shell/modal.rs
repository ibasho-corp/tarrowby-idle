//! Modals (architecture §13.6, §13.8): drawn inside the shell over its
//! page, so the world keeps running under them and the sidebar and the
//! header stay live (engine 2367, a modal over a running simulation, is
//! parked).
//!
//! The shell keeps what is open as a [`ModalOpen`]; [`shown`] builds its
//! [`ModalView`] each frame, the catch-up bar first: it shows, whatever is
//! open, while an away run is being simulated. [`pointer`] reads the
//! modal's clicks before anything else gets them: a button, its close
//! mark, or a click anywhere outside it, which closes it (all but the
//! catch-up bar). The mouse does everything (ADR-0011).
//!
//! [`after_away`] decides what an away run that closed shows: the report
//! ("While you were away") for [`AWAY_CARD_STEPS`] or more, or if a great beast
//! was beaten, a toast for less.

use std::collections::BTreeMap;

use rules::Command;
use rules::away::AwayReport;
use rules::content::kinds::action::ActionKind;
use rules::event::{Event, StopReason};
use rules::farm::FarmEvent;
use rules::ids::{ActionId, InstanceId, ItemId};
use rules::in_use::Thing;
use rules::rarity::{pass, sure};
use rules::state::{Activity, Rarity, Until};
use rules::units::{Mult, Pts, Ql};
use rules::{Holding, Refusal, Sim};
use shuyi::ui::input::PointerInput;

use crate::fmt::{Fmt, QL_SCALE};
use crate::pages::bank::Fact;
use crate::pages::bundles::Deal;
use crate::pages::in_use;
use crate::pages::need::{self, NeedView, Want};
use crate::pages::roads;
use crate::pages::{self, Place, action_icon, action_name, rares, refusal_text, workbench};
use crate::skin::widget;
use crate::text::Text;
use crate::view::overlay::{
    AwayRow, AwaySection, AwayView, CatchingUpView, ConfirmView, ModalBody, ModalView,
    QuantityView, UseRow, UsesView,
};
use crate::view::scroll::ScrollView;
use crate::view::{ButtonView, IconRef, NumberView};

use super::amount::{self, Of};
use super::finds;
use super::intent::{Intent, ModalOpen, PageRef};
use super::layout::Region;
use super::pets;
use super::state::UiState;
use super::toasts;

/// The away report's lists' ids, in order.
// check-text: not player text, the lists' ids
const SECTIONS: [&str; 14] = [
    "in_use",
    "pets",
    "came",
    "coats",
    "found",
    "hold",
    "homestead",
    "roads",
    "upgraded",
    "got",
    "used",
    "eaten",
    "skills",
    "chars",
];

/// The new actions the report names before it counts the rest.
const NEW_NAMED: usize = 3;

/// The most letters of a line of the report that is made to fit.
const SUMMARY: usize = 62;

/// How long the report takes no click outside its box: it comes up when the
/// player can't tell it will, over what they may be about to click.
pub const SETTLE_TICKS: u32 = 30;

/// The finds the report names; the rest are counted.
const FOUND: usize = 6;

/// An away run of at least this many steps (five minutes) shows its
/// report; a shorter one is a toast.
pub const AWAY_CARD_STEPS: u64 = 5 * 60 * 60;

/// The items of a modal's hits (`widget::MODAL`) besides its buttons,
/// which are their index.
pub mod hit {
    /// The modal's own box.
    pub const BOX: u32 = shuyi::ui::frame::Hit::AREA;
    /// The dimmed page around it.
    pub const OUTSIDE: u32 = u32::MAX - 1;
    /// Its close mark.
    pub const CLOSE: u32 = u32::MAX - 2;
    /// The number that can be typed; the shop's picker has it too.
    pub const NUMBER: u32 = 40;
    /// Leads to the bank's hold.
    pub const HOLD: u32 = 41;
    /// The buttons on top of its list, or in its lines, from here on.
    pub const SCOPE: u32 = 50;
    /// Its list's rows, from here on.
    pub const ROW: u32 = 100;
    /// "Only this" of each row of the list of what may be used, from here on.
    pub const ONLY: u32 = 1_000;
}

/// What a count picked is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityFor {
    /// Doing an action that many times.
    Start(ActionId),
    /// Making, selling or breaking up that many bundles.
    Bundles(Deal),
}

impl QuantityFor {
    /// The command of `count`.
    pub fn command(self, count: u32) -> Command {
        match self {
            QuantityFor::Start(action) => Command::Start {
                action,
                target: None,
                until: Until::Count(count),
            },
            QuantityFor::Bundles(deal) => deal.command(count.into()),
        }
    }
}

/// A count being picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantityOpen {
    /// What it is for, in words.
    pub title: String,
    /// The count picked, `0..=max`: the buttons keep it over 0.
    pub count: u32,
    /// The most it can be.
    pub max: u32,
    /// What it is for.
    pub then: QuantityFor,
}

/// A question asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmOpen {
    /// Its title.
    pub title: String,
    /// What it comes to, a line for each number.
    pub facts: Vec<Fact>,
    /// The question, or what else there is to know.
    pub question: String,
    /// What it is worth, in copper coins, if it is about a sale.
    pub copper: Option<u64>,
    /// The answer that does it.
    pub yes: String,
    /// The answer that doesn't, the one most mean to press.
    pub no: String,
    /// What Yes does.
    pub then: Intent,
}

/// The buttons of a quantity: the steps, the most, OK and Cancel.
const QUANTITY_STEPS: [i64; 4] = [-10, -1, 1, 10];
/// The most's button.
const QUANTITY_MAX: usize = 4;
/// OK's button.
const QUANTITY_OK: usize = 5;

/// The modal shown over `sim`'s world: the catch-up bar while an away run
/// is open, else the one `ui` has open, its lists laid out in `region`
/// (the most a modal takes).
pub fn shown(
    sim: &Sim,
    ui: &UiState,
    region: &Region,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<ModalView> {
    if ui.elsewhere {
        let body = text.get("elsewhere.body");
        let here = button(text, "elsewhere.here");
        return Some(note(text.get("elsewhere.title"), body, None, here));
    }
    if let Some((done, total)) = catching_up(sim) {
        return Some(catching_up_view(done, total, text, fmt));
    }
    let mut view = build(ui.modal.as_ref()?, sim, text, fmt);
    let typed = |of, number: &mut NumberView| {
        *number = amount::shown(ui, of, std::mem::take(number));
    };
    match &mut view.body {
        ModalBody::Quantity(quantity) => typed(Of::Window, &mut quantity.number),
        ModalBody::AutoSell(sells) => {
            let numbers = sells.rows.iter_mut().filter_map(|row| row.number.as_mut());
            numbers.for_each(|number| typed(Of::AutoSell, number));
        }
        _ => {}
    }
    if let ModalBody::Away(away) = &mut view.body {
        add_opened(away, ui.news.away_rows(text), text);
        // Work that went on the whole time says when it stops.
        let kept = text.get("away.kept_on");
        let mut then = None;
        if let Some(line) = away.summary.iter_mut().find(|line| **line == kept)
            && let Some(ends) = ui.ends.now(sim, text, fmt)
        {
            let ends = [("ends", &ends.text as _)];
            *line = text.ctx().text_with("away.kept_on_ends", &ends);
            then = ui.ends.then(sim, text);
        }
        if let Some(then) = then {
            let at = away.summary.iter().position(|line| line.starts_with(&kept));
            away.summary.insert(at.map_or(0, |at| at + 1), then);
        }
        let shown = crate::skin::glyph::modal::away_rows(away, region);
        let all = crate::skin::glyph::modal::away_total(away, region);
        view.scroll = ScrollView::new(ui.modal_scroll, shown, all);
    }
    if let ModalBody::Allow(allow) = &view.body {
        let shown = crate::skin::glyph::modal::allow_rows(allow, region);
        view.scroll = ScrollView::new(ui.modal_scroll, shown, allow.rows.len());
    }
    if let ModalBody::Uses(uses) = &view.body {
        let shown = crate::skin::glyph::modal::use_rows(uses, region);
        view.scroll = ScrollView::new(ui.modal_scroll, shown, uses.rows.len());
    }
    Some(view)
}

/// Puts `rows`, what opened in the time away, in its report, over what the
/// skills gained.
// check-text: not player text, the lists' ids
fn add_opened(away: &mut AwayView, rows: Vec<AwayRow>, text: &Text<'_>) {
    const LEARNED: [&str; 2] = ["skills", "chars"];
    const OPENED: &str = "opened";
    if rows.is_empty() {
        return;
    }
    let opened = AwaySection {
        id: OPENED.to_owned(),
        title: text.get("away.section.opened"),
        rows,
    };
    let learned = |s: &AwaySection| LEARNED.contains(&s.id.as_str());
    let at = away.sections.iter().position(learned);
    let at = at.unwrap_or(away.sections.len());
    away.sections.insert(at, opened);
}

/// The open away run's steps simulated and credited.
pub fn catching_up(sim: &Sim) -> Option<(u64, u64)> {
    let run = sim.world.away.as_ref()?;
    Some((run.total.0.saturating_sub(run.left.0), run.total.0))
}

/// The catch-up bar at `done` of `total` steps.
pub fn catching_up_view(done: u64, total: u64, text: &Text<'_>, fmt: &Fmt) -> ModalView {
    let note = text.ctx().text_with(
        "modal.catching_up_note",
        &[
            ("done", &fmt.duration_steps(done)),
            ("total", &fmt.duration_steps(total)),
        ],
    );
    ModalView {
        title: text.get("modal.catching_up"),
        close: None,
        buttons: Vec::new(),
        scroll: ScrollView::default(),
        body: ModalBody::CatchingUp(CatchingUpView { done, total, note }),
    }
}

/// A button labelled with key `key`'s text.
fn button(text: &Text<'_>, key: &str) -> ButtonView {
    ButtonView {
        label: text.get(key),
        enabled: true,
        lit: false,
    }
}

/// `button`, the one most mean to press.
fn lit(button: ButtonView) -> ButtonView {
    ButtonView {
        lit: true,
        ..button
    }
}

/// A modal that says `words` over the button `press`.
fn note(title: String, words: String, close: Option<String>, press: ButtonView) -> ModalView {
    ModalView {
        title,
        close,
        buttons: vec![lit(press)],
        scroll: ScrollView::default(),
        body: ModalBody::Confirm(ConfirmView {
            facts: Vec::new(),
            question: words,
            copper: None,
        }),
    }
}

/// The box that asks how many.
fn quantity(
    (open, sim): (&QuantityOpen, &Sim),
    close: Option<String>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ModalView {
    // What there is may have changed since it was asked.
    let (max, yes, facts) = match open.then {
        QuantityFor::Start(_) => (open.max, "modal.ok", Vec::new()),
        QuantityFor::Bundles(deal) => {
            let max = open.max.min(deal.most(sim));
            let facts = deal.facts(sim, open.count.min(max), text, fmt);
            (max, deal.yes(), facts)
        }
    };
    let count = open.count.min(max);
    let mut buttons: Vec<ButtonView> = [
        "quantity.less_10",
        "quantity.less_1",
        "quantity.more_1",
        "quantity.more_10",
        "quantity.max",
        yes,
        "modal.cancel",
    ]
    .iter()
    .map(|key| button(text, key))
    .collect();
    for (i, step) in QUANTITY_STEPS.iter().enumerate() {
        buttons[i].enabled = stepped(count, max, *step) != count;
    }
    buttons[QUANTITY_MAX].enabled = count != max;
    buttons[QUANTITY_OK].enabled = count > 0;
    buttons[QUANTITY_OK].lit = true;
    ModalView {
        title: open.title.clone(),
        close,
        buttons,
        scroll: ScrollView::default(),
        body: ModalBody::Quantity(QuantityView {
            count,
            max,
            number: NumberView::new(count, max),
            facts,
        }),
    }
}

/// The view of `open`, its lists at their top.
pub fn build(open: &ModalOpen, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> ModalView {
    let close = Some(text.get("modal.close"));
    match open {
        ModalOpen::Away(report) => {
            let next = after_stop(report, sim, text);
            let buttons = match &next {
                Some((label, _)) => {
                    let go = ButtonView {
                        label: label.clone(),
                        enabled: true,
                        lit: true,
                    };
                    vec![go, button(text, "modal.cancel")]
                }
                None => vec![lit(button(text, "away.continue"))],
            };
            let mut view = away_view(report, sim, text, fmt);
            view.next = next.map(|(_, intent)| intent);
            ModalView {
                title: text.get("away.title"),
                close,
                buttons,
                scroll: ScrollView::default(),
                body: ModalBody::Away(view),
            }
        }
        ModalOpen::Confirm(open) => confirm(open, close),
        ModalOpen::Quantity(open) => quantity((open, sim), close, text, fmt),
        ModalOpen::Notice(words) => note(
            text.get("notice.title"),
            words.clone(),
            close,
            button(text, "modal.ok"),
        ),
        ModalOpen::Find(found) => {
            let mut find = finds::view(found, sim, text, fmt);
            let mut buttons = std::mem::take(&mut find.buttons);
            buttons.push(lit(button(text, "away.continue")));
            ModalView {
                title: text.get(toasts::rarity_key(find.rarity)),
                close,
                buttons,
                scroll: ScrollView::default(),
                body: ModalBody::Find(find),
            }
        }
        ModalOpen::Won(won) => ModalView {
            title: text.get("won.title"),
            close,
            buttons: vec![button(text, "won.see"), lit(button(text, "away.continue"))],
            scroll: ScrollView::default(),
            body: ModalBody::Won(pages::hunt::won_view(won, sim, text, fmt)),
        },
        ModalOpen::Pet(skill) => ModalView {
            title: text.get("pets.card_title"),
            close,
            buttons: vec![lit(button(text, "pets.see")), button(text, "modal.cancel")],
            scroll: ScrollView::default(),
            body: ModalBody::Pet(pets::card(sim, *skill, text)),
        },
        ModalOpen::Uses(holding) => ModalView {
            title: uses_title(sim, *holding, text),
            close,
            buttons: vec![button(text, "modal.cancel")],
            scroll: ScrollView::default(),
            body: ModalBody::Uses(uses_view(sim, *holding, text, fmt)),
        },
        ModalOpen::Allow(by, tag) => pages::allow::view(sim, (*by, *tag), close, text, fmt),
        ModalOpen::OneOf(action) => pages::one_of::view(sim, *action, close, text, fmt),
        ModalOpen::Fuel(p) => pages::fuel::view(sim, *p, close, text, fmt),
        ModalOpen::AutoSell(action) => pages::auto_sell::view(sim, *action, close, text, fmt),
        ModalOpen::Tool(open) => pages::tool_pick::view(sim, *open, close, text, fmt),
        ModalOpen::StorageFull => ModalView {
            title: text.get("storage_full.title"),
            close,
            buttons: vec![
                lit(button(text, "storage_full.open_bank")),
                button(text, "storage_full.open_shop"),
                button(text, "modal.cancel"),
            ],
            scroll: ScrollView::default(),
            body: ModalBody::StorageFull(vec![text.get("storage_full.body")]),
        },
    }
}

/// The question of `open`.
fn confirm(open: &ConfirmOpen, close: Option<String>) -> ModalView {
    ModalView {
        title: open.title.clone(),
        close,
        // What can't be undone is never the button to press.
        buttons: vec![
            ButtonView {
                label: open.yes.clone(),
                enabled: true,
                lit: false,
            },
            ButtonView {
                label: open.no.clone(),
                enabled: true,
                lit: true,
            },
        ],
        scroll: ScrollView::default(),
        body: ModalBody::Confirm(ConfirmView {
            facts: open.facts.clone(),
            question: open.question.clone(),
            copper: open.copper,
        }),
    }
}

/// What the list of recipes `holding` goes in is called: the thing itself.
fn uses_title(sim: &Sim, holding: Holding, text: &Text<'_>) -> String {
    let bank = &sim.world.bank;
    let item = pass::item_of(bank, holding);
    item.map_or_default(|item| finds::name(sim, item, pass::tier_of(bank, holding), text))
}

/// The recipes `holding` goes in, those that can be done now first, then the
/// highest level.
fn uses_view(sim: &Sim, holding: Holding, text: &Text<'_>, fmt: &Fmt) -> UsesView {
    let content = &sim.content;
    let ctx = text.ctx();
    let item = pass::item_of(&sim.world.bank, holding);
    let sure = item.is_some_and(|item| sure::is_sure(content, item));
    let recipes = rares::recipes(sim, holding).into_iter().rev();
    let mut rows: Vec<UseRow> = recipes
        .filter_map(|action| {
            let def = content.actions.get(action);
            let plan = sim.plan_with(action, &[(holding, 1)]).ok()?;
            let chance = plan.rare.passes.iter().map(|c| c.0).max().unwrap_or(0);
            let note = if sure {
                text.get("rare.uses_sure")
            } else {
                let chance = fmt.chance(chance);
                ctx.text_with("rare.uses_chance", &[("n", &chance)])
            };
            let lacks = plan.missing.first();
            Some(UseRow {
                icon: action_icon(content, def),
                name: action_name(def, text),
                note,
                lacks: lacks.map(|why| refusal_text(sim, why, text)),
                action: action.0,
            })
        })
        .collect();
    rows.sort_by_key(|row| row.lacks.is_some());
    UsesView {
        holding,
        about: text.get("rare.uses_about"),
        rows,
    }
}

/// `count` moved by `step`, kept in `1..=max`; from 0, which only typing gives, it goes up
/// alone.
fn stepped(count: u32, max: u32, step: i64) -> u32 {
    let moved = i64::from(count).saturating_add(step);
    let (least, most) = (count.min(1), max.max(1));
    u32::try_from(moved.clamp(least.into(), most.into())).unwrap_or(1)
}

/// Whether the report of an away run that closed is shown whole: a short
/// run's news are toasts, unless a great beast fell in it, which has none.
pub fn shows_card(report: &AwayReport, sim: &Sim) -> bool {
    toasts::away_steps(report) >= AWAY_CARD_STEPS || !pages::hunt::away_wins(report, sim).is_empty()
}

/// What to do about why the report's work stopped: the button's words, and
/// what it does.
fn after_stop(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Option<(String, Intent)> {
    let page = |page: PageRef| Place {
        page: page.id().to_owned(),
        ..Place::default()
    };
    let stopped = report.stopped.as_ref().map(|(why, _)| why);
    let why = stopped.or_else(|| report.went_back.last().map(|back| &back.why))?;
    if *why == StopReason::BankFull {
        let bank = workbench::visit(&page(PageRef::Bank));
        return Some((text.get("storage_full.open_bank"), bank));
    }
    // The line over it says what ran out: this, where there is more.
    let want = Want::of_stop(why)?;
    if want.choice(sim).is_some() {
        return Some((text.get("away.choose"), need::way(sim, want.lacking(sim))?));
    }
    let place = want.source(sim)?;
    let from = need::place_name(&place, text);
    let label = text.ctx().text_with("away.go", &[("page", &from)]);
    Some((label, workbench::visit(&place)))
}

/// The view of `report`, named from `sim`'s content.
pub fn away_view(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> AwayView {
    AwayView {
        away_steps: toasts::away_steps(report),
        simulated_steps: report.credited.0,
        rested_steps: report.rested_gained.0,
        headline: best_find(report, sim, text).unwrap_or_else(|| headline(report, sim, text)),
        time: fmt.duration_steps(toasts::away_steps(report)),
        going: ran(report) && report.stopped.is_none(),
        summary: summary(report, sim, text, fmt),
        heads: [text.get("away.things"), text.get("away.learned")],
        sections: sections(report, sim, text, fmt),
        next: None,
    }
}

/// The best thing found, if it is better than Rare: it leads the report.
fn best_find(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Option<String> {
    let better = report.finds.iter().filter(|f| f.tier > Rarity::Rare);
    let best = better.reduce(|best, f| if f.tier > best.tier { f } else { best })?;
    Some(finds::name(sim, best.item, best.tier, text))
}

/// A row of each thing found rare or better, the best first, then as they
/// came; past [`FOUND`], how many more.
fn rare_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let ctx = text.ctx();
    let mut found: Vec<_> = report.finds.iter().collect();
    found.sort_by_key(|f| (std::cmp::Reverse(f.tier), f.at));
    // cut: a last row says how many follow.
    let mut rows: Vec<AwayRow> = found
        .iter()
        .take(FOUND)
        .map(|f| {
            let def = sim.content.items.get(f.item);
            let after = fmt.duration_steps(f.at.0);
            AwayRow {
                id: def.id.clone(),
                icon: IconRef::new(def.icon.clone()),
                name: finds::name(sim, f.item, f.tier, text),
                value: ctx.text_with("away.found_after", &[("time", &after)]),
                rarity: toasts::tier_of(f.tier),
                raw: (1, i64::try_from(f.at.0).unwrap_or(i64::MAX)),
                ..AwayRow::default()
            }
        })
        .collect();
    let all: u32 = report.rarities.iter().sum();
    let named = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    let more = all.saturating_sub(named);
    if more > 0 {
        rows.push(AwayRow {
            // check-text: not player text, an icon's id
            icon: IconRef::new("spark"),
            name: ctx.text_with("away.found_more", &[("n", &more)]),
            raw: (more.into(), 0),
            ..AwayRow::default()
        });
    }
    rows
}

/// Whether the report's run opened on a fight. (A run a save from before
/// ticket 0240 left open only shows it by its kills and deaths.)
fn fought(report: &AwayReport) -> bool {
    let shows = !report.kills.is_empty() || report.deaths > 0;
    report.fighting_at_start || (report.activity_at_start.is_none() && shows)
}

/// Whether anything ran.
pub fn ran(report: &AwayReport) -> bool {
    report.activity_at_start.is_some() || fought(report)
}

/// What ran.
pub fn headline(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> String {
    let (content, ctx) = (&sim.content, text.ctx());
    match report.activity_at_start {
        Some(action) => {
            let def = content.actions.get(action);
            if let Some((project, _)) = def.upgrades {
                let item = pages::homestead::name_of(content, project, text).to_lowercase();
                return ctx.text_with("shell.upgrading", &[("item", &item)]);
            }
            // The one thing upgraded is what the player set going.
            let mut things = report.upgraded.keys();
            if let (ActionKind::Improve, Some(id), None) = (def.kind, things.next(), things.next())
                && let Some(item) = report.thing(&sim.world, *id)
            {
                let item = pages::item_name(content, item, text);
                return ctx.text_with("shell.upgrading", &[("item", &item)]);
            }
            // A dish cooked to learn it isn't told before it is.
            if !rules::kitchen::knows(content, &sim.world, action) {
                return text.get("kitchen.unknown");
            }
            action_name(def, text)
        }
        None if fought(report) => {
            let foe = match report.foe_at_start {
                Some(c) => text.get(&format!("creature.{}", content.creatures.get(c).id)),
                None => text.get("combat.any"),
            };
            ctx.text_with("away.fought", &[("foe", &foe)])
        }
        None => text.get("away.ran_nothing"),
    }
}

/// `one` thing of a kind or `many`, in words.
fn counted(n: u32, [one, many]: [&str; 2], text: &Text<'_>) -> Option<String> {
    let key = if n == 1 { one } else { many };
    (n > 0).then(|| text.ctx().text_with(key, &[("n", &n)]))
}

/// What is ripe on the farm now, what of it has no room in the bank, and what
/// has no seed left: a line of each there is.
fn on_the_farm(sim: &Sim, text: &Text<'_>) -> Vec<String> {
    use rules::farm::Due;
    if sim.world.farm.plots.is_empty() {
        // Nobody has touched it yet: its fields want no seed.
        return Vec::new();
    }
    let due = [false, true].map(|garden| rules::farm::due(&sim.content, &sim.world, garden));
    let line = |key: &str, n: fn(&Due) -> u32| {
        let all = [
            counted(n(&due[0]), ["away.field", "away.fields"], text),
            counted(n(&due[1]), ["away.bed", "away.beds"], text),
        ];
        let all: Vec<String> = all.into_iter().flatten().collect();
        let words = [("plots", &all.join(", ") as _)];
        (!all.is_empty()).then(|| text.ctx().text_with(key, &words))
    };
    let all = [
        line("away.ripe", |d| d.ripe),
        line("away.ripe_no_room", |d| d.no_room),
        line("away.no_seed", |d| d.no_seed),
    ];
    all.into_iter().flatten().collect()
}

/// What waits on the ranch now: what the rounds would bring in, births with
/// no room, and troughs that ran empty.
fn on_the_ranch(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    use rules::ranch::{breed, herd, work};
    let (content, world) = (&*sim.content, &sim.world);
    let ready: u64 = work::waiting(content, world).iter().map(|(_, n)| n).sum();
    let ready = (ready > 0).then(|| {
        let n = fmt.count(i64::try_from(ready).unwrap_or(i64::MAX));
        text.ctx().text_with("away.ranch", &[("n", &n)])
    });
    let small = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let births = small(breed::births_waiting(world));
    let empty = small(herd::ran_empty(content, world));
    let all = [
        ready,
        counted(births, ["away.birth_waits", "away.births_wait"], text),
        counted(empty, ["away.trough_empty", "away.troughs_empty"], text),
    ];
    all.into_iter().flatten().collect()
}

/// The lines on each piece of work, in order: how long it went on ([`how_long`]), and
/// the gathering the character went back to when it ended.
fn how_it_went(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    let mut lines = Vec::new();
    for (n, back) in report.went_back.iter().enumerate() {
        let ended = AwayReport {
            stopped: Some((back.why.clone(), back.at)),
            ..AwayReport::default()
        };
        if n == 0 {
            lines.push(how_long(&ended, sim, text, fmt));
        }
        let next = report.went_back.get(n + 1).map(|next| next.at);
        let until = next.or(report.stopped.as_ref().map(|(_, at)| *at));
        let until = until.unwrap_or(report.credited);
        let time = fmt.duration_steps(until.0.saturating_sub(back.at.0));
        let work = action_name(sim.content.actions.get(back.to), text);
        let words = [("work", &work as _), ("time", &time as _)];
        lines.push(text.ctx().text_with("away.went_back", &words));
    }
    if lines.is_empty() || report.stopped.is_some() {
        lines.push(how_long(report, sim, text, fmt));
    }
    lines
}

/// The line on how long the work went on: until it stopped, all the time, or
/// as long as it can while the player is away.
fn how_long(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    match &report.stopped {
        Some((StopReason::UntilMet, when)) => {
            let when = fmt.duration_steps(when.0);
            ctx.text_with("away.finished", &[("when", &when)])
        }
        Some((why, when)) => ctx.text_with(
            "away.stopped",
            &[
                ("when", &fmt.duration_steps(when.0)),
                ("why", &toasts::stop_words(why, sim, text)),
            ],
        ),
        None if ran(report) && report.beyond_cap.0 > 0 => {
            let worked = fmt.duration_steps(report.credited.0);
            ctx.text_with("away.capped", &[("worked", &worked)])
        }
        None if ran(report) => text.get("away.kept_on"),
        None => {
            let cap = fmt.duration_secs(rules::away::cap_seconds(sim));
            ctx.text_with("away.idle", &[("cap", &cap)])
        }
    }
}

/// What a report's skills opened, by name, the first few of them.
fn opened(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Option<String> {
    let new = pages::opened(sim, |skill| report.skills.get(&skill).copied());
    let content = &sim.content;
    let new = new
        .iter()
        .map(|&a| action_name(content.actions.get(a), text));
    let crops = pages::plots::opened(sim, |skill| report.skills.get(&skill).copied(), text);
    let new: Vec<String> = new.chain(crops).collect();
    let more = new.len().saturating_sub(NEW_NAMED);
    let first = new[..new.len() - more].join(&text.get("combat.drop_sep"));
    let ctx = text.ctx();
    match (new.len(), more) {
        (0, _) => None,
        (_, 0) => Some(ctx.text_with("away.new", &[("names", &first)])),
        _ => Some(ctx.text_with("away.new_more", &[("names", &first), ("n", &more)])),
    }
}

/// The line `says` makes of `kinds`, as many of them as fit in it, the first
/// ones, and how many more there are; none for no kinds.
fn kinds_line(kinds: &[String], text: &Text<'_>, says: impl Fn(&str) -> String) -> Option<String> {
    let sep = text.get("combat.drop_sep");
    let line = |named: usize| {
        let more = kinds.len() - named;
        let more = (more > 0).then(|| text.ctx().text_with("away.kinds_more", &[("n", &more)]));
        let all = kinds[..named].iter().cloned().chain(more);
        says(&all.collect::<Vec<_>>().join(&sep))
    };
    let most = kinds.len().min(4);
    let fits = |n: &usize| line(*n).chars().count() <= SUMMARY;
    (most > 0).then(|| line((1..=most).rev().find(fits).unwrap_or(1)))
}

/// What the character butchered by itself between its fights: the corpses and
/// how many wait now, then what came of them.
fn butchered(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    let (content, ctx) = (&sim.content, text.ctx());
    if report.butchered.is_empty() {
        return Vec::new();
    }
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let some = |n: u64, name: String| {
        ctx.text_with("combat.drop", &[("count", &count(n)), ("item", &name)])
    };
    let most_first = |mut all: Vec<(u64, String)>| -> Vec<String> {
        all.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        all.into_iter().map(|(n, name)| some(n, name)).collect()
    };
    let cut = report.butchered.iter().filter(|(_, all)| all.cut > 0);
    let cut = cut.map(|(&action, all)| {
        let name = action_name(content.actions.get(action), text);
        (u64::from(all.cut), name)
    });
    let waits = rules::butchery::waiting(sim);
    let cut = kinds_line(&most_first(cut.collect()), text, |all| {
        let words = [("corpses", &all as _), ("n", &count(waits) as _)];
        if waits > 0 {
            ctx.text_with("away.butchered_waits", &words)
        } else {
            ctx.text_with("away.butchered", &words[..1])
        }
    });
    let mut got: std::collections::BTreeMap<_, u64> = std::collections::BTreeMap::new();
    for (&item, &n) in report.butchered.values().flat_map(|all| &all.got) {
        *got.entry(item).or_default() += n;
    }
    let got = got.into_iter();
    let got = got.map(|(item, n)| (n, pages::item_name(content, item, text)));
    let got = kinds_line(&most_first(got.collect()), text, |all| {
        ctx.text_with("away.butchered_got", &[("goods", &all)])
    });
    cut.into_iter().chain(got).collect()
}

/// What patients paid, which goes before the things that came in.
// check-text: not player text, an icon's id
fn paid_row(report: &AwayReport, text: &Text<'_>) -> Option<AwayRow> {
    const COINS: &str = "coins";
    let (paid, _) = report.earned();
    (paid > 0).then(|| AwayRow {
        lack: None,
        paid: None,
        hold: false,
        id: COINS.to_owned(),
        icon: IconRef::new(COINS),
        name: text.get("away.paid"),
        value: String::new(),
        note: Fmt::purse(paid),
        rarity: 0,
        raw: (i64::try_from(paid).unwrap_or(i64::MAX), 0),
        spent: false,
    })
}

/// What came in as coins: what patients paid, then a row of each thing work sold as it
/// was made.
fn paid_rows(
    report: &AwayReport,
    sim: &Sim,
    text: &Text<'_>,
    fmt: &Fmt,
) -> impl Iterator<Item = AwayRow> {
    let sold = report.sold.iter().map(|(&item, &(n, paid))| {
        let def = sim.content.items.get(item);
        let name = pages::item_name(&sim.content, item, text);
        AwayRow {
            paid: Some(paid),
            hold: false,
            ..spent_row(fmt, (&def.id, &def.icon), name, text.get("away.sold"), n)
        }
    });
    paid_row(report, text).into_iter().chain(sold)
}

/// What needs repair and has nothing to repair it with: a line of each kind of
/// thing that takes, and what waits for it.
// check-text: not player text, text keys and their words' names
fn not_repaired(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Vec<String> {
    let (content, ctx) = (&sim.content, text.ctx());
    let mut kinds: std::collections::BTreeMap<_, Vec<String>> = std::collections::BTreeMap::new();
    for (&item, &tag) in &report.cant_restore {
        // There may be some that the player switched off.
        let why = pages::allow::none_to_restore(sim, item, tag);
        let off = matches!(why, Refusal::NoneAllowed(..));
        let item = pages::item_name(content, item, text);
        kinds.entry((tag, off)).or_default().push(item);
    }
    let lines = kinds.into_iter().filter_map(|((tag, off), items)| {
        let what = pages::some_of(content, tag, text);
        let what = if off {
            ctx.text_with("toast.allowed", &[("what", &what)])
        } else {
            what
        };
        if let [item] = &items[..] {
            let words = [("item", item as _), ("what", &what as _)];
            return Some(ctx.text_with("toast.cant_restore", &words));
        }
        kinds_line(&items, text, |all| {
            let words = [("what", &what as _), ("items", &all as _)];
            ctx.text_with("away.cant_restore", &words)
        })
    });
    lines.collect()
}

/// The report's lines above its lists.
fn summary(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    let (content, ctx) = (&sim.content, text.ctx());
    // A find that leads the report leaves what ran to be said here.
    let ran = best_find(report, sim, text).map(|_| headline(report, sim, text));
    let mut summary: Vec<String> = ran.into_iter().collect();
    summary.extend(how_it_went(report, sim, text, fmt));
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let on_things = report.activity_at_start.is_some_and(|action| {
        let kind = sim.content.actions.get(action).kind;
        kind == ActionKind::Improve
    });
    let laying = report.activity_at_start;
    let laying = laying.is_some_and(|a| content.road_of(a).is_some());
    // The corpses cut between fights have a line of their own.
    let cuts = report.butchered.values();
    let cuts: u64 = cuts.map(|b| u64::from(b.cut) + u64::from(b.missed)).sum();
    let attempts = report.completions.saturating_sub(cuts);
    // Upgrading is told by what got better.
    let (paid, coins) = report.earned();
    if attempts > 0 && paid > 0 && report.got.is_empty() {
        let words = [("attempts", &count(attempts)), ("coins", &Fmt::purse(paid))];
        let words = words.each_ref().map(|(key, word)| (*key, *word as _));
        summary.push(ctx.text_with("away.attempts_paid", &words));
    } else if attempts > 0 && !on_things {
        summary.push(ctx.text_with(
            if laying {
                "away.road_loads"
            } else {
                "away.attempts"
            },
            &[
                ("attempts", &count(attempts)),
                // Stacked things and single ones alike.
                ("made", &count(report.got.values().map(|(n, _)| n).sum())),
            ],
        ));
    }
    let mut kills: Vec<_> = report.kills.iter().collect();
    // A great beast before all others.
    let common = |c| rules::hunt::uniques::home(content, c).is_none();
    kills.sort_by_key(|&(&c, &n)| (common(c), std::cmp::Reverse(n)));
    let kills = kills.into_iter().map(|(&creature, &n)| {
        let name = text.get(&format!("creature.{}", content.creatures.get(creature).id));
        let words = [("count", &count(u64::from(n)) as _), ("item", &name as _)];
        ctx.text_with("combat.drop", &words)
    });
    let kills: Vec<String> = kills.collect();
    summary.extend(kinds_line(&kills, text, |all| {
        ctx.text_with("away.killed", &[("kills", &all)])
    }));
    summary.extend(butchered(report, sim, text, fmt));
    if let Some(when) = report.meal_over {
        let when = fmt.duration_steps(when.0);
        summary.push(ctx.text_with("away.meal_over", &[("when", &when)]));
    }
    // While that is what it fights still: it may have been too hard as well.
    let fights = match &sim.world.activity {
        Activity::Fighting(fight) => fight.pick,
        Activity::Dead { fight, .. } => fight.as_ref().and_then(|f| f.pick),
        _ => None,
    };
    if let Some((from, to)) = report.settled.filter(|&(_, to)| fights == Some(to)) {
        let name = |c| text.get(&format!("creature.{}", content.creatures.get(c).id));
        let (from, to) = (name(from), name(to));
        let words = [("from", &from as _), ("to", &to as _)];
        summary.push(ctx.text_with("away.settled", &words));
    }
    summary.extend(pages::hunt::told(report, sim, text));
    summary.extend(pages::camps::told(report, sim, text));
    summary.extend(pages::draughts::told(report, sim, text));
    let season = report.season.map(|season| FarmEvent::Season { season });
    let season = season.and_then(|s| pages::plots::news(&Event::Farm(s), sim, text));
    summary.extend(season.map(|(words, _)| words));
    summary.extend(on_the_farm(sim, text));
    summary.extend(on_the_ranch(sim, text, fmt));
    summary.extend(opened(report, sim, text));
    summary.extend(rested(report, sim, text, fmt));
    summary.extend(not_repaired(report, sim, text));
    if report.deaths > 0 {
        summary.push(ctx.text_with("away.deaths", &[("deaths", &report.deaths)]));
    }
    if report.rests > 0 {
        let rests = count(report.rests.into());
        summary.push(ctx.text_with("away.rests", &[("n", &rests)]));
    }
    if coins != 0 {
        let key = if coins < 0 {
            "away.coins_spent"
        } else {
            "away.coins_got"
        };
        let coins = Fmt::purse(coins.unsigned_abs());
        summary.push(ctx.text_with(key, &[("coins", &coins)]));
    }
    summary
}

/// The line on the time past the most that counts: the Rested it gave, or
/// what it would take to give some.
fn rested(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let ctx = text.ctx();
    let tuning = &sim.content.tuning.body.rested;
    if report.rested_gained.0 > 0 {
        let rested = fmt.duration_steps(report.rested_gained.0);
        let more = (tuning.gain.0.0.saturating_sub(Mult::SCALE)) * 100 / Mult::SCALE;
        let words = [("rested", &rested as _), ("more", &more as _)];
        return Some(ctx.text_with("away.rested", &words));
    }
    if report.beyond_cap.0 == 0 {
        return None;
    }
    if rules::buffs::bed(&sim.content, &sim.world).is_some() {
        let cap = fmt.duration_steps(tuning.cap.0.0);
        return Some(ctx.text_with("away.rested_full", &[("cap", &cap)]));
    }
    // Only where one can be made.
    pages::bed(sim)?;
    let cap = fmt.duration_steps(report.credited.0);
    Some(ctx.text_with("away.no_bed", &[("cap", &cap)]))
}

/// Whether a gain is too small to show in the report's two decimals.
fn shows((before, after): (Pts, Pts)) -> bool {
    after.0.saturating_sub(before.0) >= Pts::SCALE / 100
}

/// The roads laid further, each with what it gives now.
fn road_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Vec<AwayRow> {
    let roads = report.roads.iter().map(|(&road, &n)| {
        let def = sim.content.roads.get(road);
        let done = rules::roads::stretches(&sim.world, road);
        AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: roads::road_name(sim, road, text),
            value: roads::gives(sim, road, done, text),
            note: counted(n.into(), ["away.stretch", "away.stretches"], text).unwrap_or_default(),
            rarity: 0,
            raw: (n.into(), done.into()),
            spent: false,
        }
    });
    roads.collect()
}

/// The report's lists, each only when it has a row.
fn sections(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwaySection> {
    let content = &sim.content;
    let ctx = text.ctx();
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let spent = |id: &str, icon: &str, name, what: &str, n| {
        spent_row(fmt, (id, icon), name, text.get(what), n)
    };
    let item = |id: rules::ids::ItemId| {
        let def = content.items.get(id);
        let name = text.get(&format!("item.{}", def.id));
        (def.id.as_str(), def.icon.as_str(), name)
    };

    // What rose the most first.
    let gained = |(before, after): (Pts, Pts)| after.0.saturating_sub(before.0);
    let mut moved: Vec<_> = report.skills.iter().filter(|(_, m)| shows(**m)).collect();
    moved.sort_by_key(|(_, m)| std::cmp::Reverse(gained(**m)));
    let skills = moved.into_iter().map(|(&id, &moved)| {
        let def = content.skills.get(id);
        let name = text.get(&format!("skill.{}", def.id));
        points_row(text, fmt, (&def.id, &def.icon), name, moved)
    });
    let mut moved: Vec<_> = report.chars.iter().filter(|(_, m)| shows(**m)).collect();
    moved.sort_by_key(|(_, m)| std::cmp::Reverse(gained(**m)));
    let chars = moved.into_iter().map(|(&id, &moved)| {
        let def = content.chars.get(id);
        let name = text.get(&format!("char.{}", def.id));
        // check-text: not player text, an icon's id
        let icon = format!("char.{}", def.id);
        points_row(text, fmt, (&def.id, &icon), name, moved)
    });
    // What came in, the most of it first.
    // What was found rare has its own list.
    // What a great beast left is told of with it.
    let beasts = pages::hunt::away_wins(report, sim);
    let left = |item| beasts.iter().any(|(_, left)| left.contains(&item));
    let got = report.got.iter();
    let got = got.filter(|(key, _)| key.is_plain() && !left(key.item));
    let got = got.map(|(key, &n)| (key.item, n));
    let mut got: Vec<_> = got.collect();
    got.sort_by_key(|&(_, (n, _))| std::cmp::Reverse(n));
    let got = got.into_iter().map(|(of, (n, ql_sum))| {
        let (id, icon, name) = item(of);
        let ql = ql_sum / n.max(1);
        let ql_text = fmt.ql(u32::try_from(ql).unwrap_or(u32::MAX));
        AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: id.to_owned(),
            icon: IconRef::new(icon),
            name,
            value: ctx.text_with("away.ql", &[("ql", &ql_text)]),
            note: count(n),
            rarity: 0,
            raw: (
                i64::try_from(n).unwrap_or(i64::MAX),
                i64::try_from(ql).unwrap_or(i64::MAX),
            ),
            spent: false,
        }
    });
    let mut used: Vec<_> = report.used.iter().map(|(key, &n)| (*key, n)).collect();
    used.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let used = used.into_iter().map(|(of, n)| {
        let (id, icon, name) = item(of.item);
        let mut row = spent(id, icon, name, "away.used", n);
        row.rarity = toasts::tier_of(of.rarity);
        if let Some(at) = report.ran_out.get(&of.item) {
            let after = fmt.duration_steps(at.0);
            row.value = ctx.text_with("away.ran_out", &[("after", &after)]);
        }
        row
    });
    let mut eaten: Vec<_> = report.eaten.iter().collect();
    eaten.sort_by_key(|&(_, &n)| std::cmp::Reverse(n));
    let eaten = eaten.into_iter().map(|(&food, &n)| {
        let (id, icon, name) = item(food);
        spent(id, icon, name, "away.eaten", u64::from(n))
    });
    let lists: [Vec<AwayRow>; 14] = [
        used_rows(report, sim, text, fmt),
        pets::away_rows(report, sim, text),
        came_rows(report, sim, text),
        coat_rows(report, sim, text, fmt),
        all_found(report, sim, text, fmt),
        hold_rows(report, sim, text, fmt),
        homestead_rows(report, sim, text, fmt),
        road_rows(report, sim, text),
        upgraded_rows(report, sim, text, fmt),
        paid_rows(report, sim, text, fmt).chain(got).collect(),
        used.collect(),
        eaten.collect(),
        skills.collect(),
        chars.collect(),
    ];
    SECTIONS
        .iter()
        .zip(lists)
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(id, rows)| AwaySection {
            id: (*id).to_owned(),
            title: text.get(&format!("away.section.{id}")),
            rows,
        })
        .collect()
}

/// A row of each thing that took the place of another, and of each ware that work
/// used for the first time, which leads to it.
fn used_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let row = |(role, (from, to)): (_, &(Thing, Thing))| {
        let def = sim.content.items.get(to.item);
        let [.., before] = in_use::took_over(sim, role, (from, to), text, fmt);
        AwayRow {
            paid: None,
            hold: false,
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: finds::name(sim, to.item, to.rarity, text),
            value: text.ctx().text_with("use.was", &[("thing", &before)]),
            note: fmt.ql(to.ql.0),
            rarity: toasts::tier_of(to.rarity),
            raw: (i64::from(from.ql.0), i64::from(to.ql.0)),
            spent: false,
            lack: in_use::named(sim, to.what, text, fmt),
        }
    };
    let wares = report.wares_used.iter().map(|&ware| {
        let def = sim.content.items.get(ware);
        // To the one it uses; with none left, where it is made.
        let left = pages::ware::used(sim, ware);
        let named = left.and_then(|what| in_use::named(sim, what, text, fmt));
        let made = || Some(need::plain(sim, Want::Item(ware), false, text)).filter(NeedView::leads);
        AwayRow {
            paid: None,
            hold: false,
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: pages::item_name(&sim.content, ware, text),
            value: text.get("use.never_used_up"),
            // No quality: the words need the row.
            note: String::new(),
            rarity: 0,
            raw: (1, 0),
            spent: false,
            lack: named.or_else(made),
        }
    });
    report.took_over.iter().map(row).chain(wares).collect()
}

/// A row of each animal that was born or came home tamed.
fn came_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Vec<AwayRow> {
    let row = |&id: &rules::AnimalId| {
        let (name, what, icon) = crate::pages::ranch::called(sim, id, text)?;
        Some(AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: icon.clone(),
            icon: IconRef::new(icon),
            name,
            value: what,
            note: String::new(),
            rarity: 0,
            raw: (1, 0),
            spent: false,
        })
    };
    report.animals.iter().filter_map(row).collect()
}

/// A row of each kind of animal a coat was first owned of: the coats, and how
/// many of all; for a set that is whole now, what it gives.
fn coat_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    use pages::coats;
    use rules::ranch::coats as rule;
    let rows = report.coats.iter().map(|(&species, &new)| {
        let def = sim.content.species.get(species);
        let owned = rule::count(&sim.world, species);
        let whole = rule::whole(&sim.world, species);
        let coats = coats::of_bits(new).into_iter();
        let coats = coats.map(|coat| coats::coat_name(sim, species, coat, text));
        let coats = coats.collect::<Vec<_>>().join(&text.get("combat.drop_sep"));
        let words = [("n", &owned as _), ("of", &rule::all().len() as _)];
        AwayRow {
            id: def.id.clone(),
            icon: pages::ranch::icon(def),
            // check-text: not a data name, text keys
            name: text.get(&format!("species.{}", def.id)),
            value: if whole {
                coats::gives(sim, species, text, fmt)
            } else {
                coats
            },
            note: text.ctx().text_with("ranch.of", &words),
            rarity: 0,
            raw: (owned.into(), 0),
            spent: false,
            lack: None,
            paid: None,
            hold: false,
        }
    });
    rows.collect()
}

/// A row of each sure material that came, and how many.
fn sure_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let content = &sim.content;
    let came = report.got.iter();
    let came = came.filter(|(key, _)| sure::is_sure(content, key.item));
    came.map(|(key, &(n, ql_sum))| {
        let def = content.items.get(key.item);
        let name = finds::name(sim, key.item, key.rarity, text);
        let ql = fmt.ql(u32::try_from(ql_sum / n.max(1)).unwrap_or(u32::MAX));
        let what = text.ctx().text_with("away.ql", &[("ql", &ql)]);
        AwayRow {
            rarity: toasts::tier_of(key.rarity),
            ..count_row(fmt, (&def.id, &def.icon), name, what, n)
        }
    })
    .collect()
}

/// Great beasts beaten, then sure materials, rare finds, veins and caskets.
fn all_found(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let mut found = pages::hunt::away_rows(report, sim, text, fmt);
    found.extend(sure_rows(report, sim, text, fmt));
    found.extend(rare_rows(report, sim, text, fmt));
    found.extend(found_rows(report, sim, text, fmt));
    found
}

/// A row of each kind of vein found, with the ore taken from it, of each
/// casket, and of the steps of the trail done.
fn found_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let content = &sim.content;
    let veins = report.veins.iter().map(|(&action, &(found, ore))| {
        let def = content.actions.get(action);
        let icon = crate::pages::action_icon(content, def).id;
        let name = crate::pages::action_name(def, text);
        let ore = fmt.count(i64::try_from(ore).unwrap_or(i64::MAX));
        let what = text.ctx().text_with("away.vein", &[("ore", &ore)]);
        count_row(fmt, (&def.id, &icon), name, what, found.into())
    });
    let caskets = report.caskets.iter().map(|(&casket, &n)| {
        let def = content.caskets.get(casket);
        let name = text.get(&format!("casket.{}", def.id));
        count_row(
            fmt,
            (&def.id, &def.icon),
            name,
            text.get("away.casket"),
            n.into(),
        )
    });
    let steps = (report.trail_steps > 0).then(|| {
        let (name, what) = (text.get("treasure.map"), text.get("away.trail"));
        // check-text: not player text, an id and an icon's
        count_row(
            fmt,
            ("trail", "page.wayfaring"),
            name,
            what,
            report.trail_steps.into(),
        )
    });
    // What was left in the rock, last.
    let left = report.no_room.iter().filter_map(|&action| {
        let ore = content.actions.get(action).gives(content).next()?;
        let def = content.items.get(ore);
        Some(AwayRow {
            note: String::new(),
            ..spent_row(
                fmt,
                (&def.id, &def.icon),
                text.get(&format!("item.{}", def.id)),
                text.get("away.no_room"),
                0,
            )
        })
    });
    let found = veins.chain(caskets).chain(steps);
    found.chain(left).collect()
}

/// A row of each thing that went to the hold, then of each that was thrown away: a click
/// goes to the hold.
fn hold_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let row = |of: fn(&Fmt, (&str, &str), String, String, u64) -> AwayRow, key: &str| {
        let what = text.get(key);
        move |(&item, &n): (&ItemId, &u64)| {
            let def = sim.content.items.get(item);
            let name = text.get(&format!("item.{}", def.id));
            AwayRow {
                hold: true,
                ..of(fmt, (&def.id, &def.icon), name, what.clone(), n)
            }
        }
    };
    let held = report.held.iter().map(row(count_row, "away.held"));
    let thrown = report.thrown_away.iter();
    let thrown = thrown.map(row(spent_row, "away.thrown_away"));
    held.chain(thrown).collect()
}

/// A row of each project finished, then of each station that emptied, and of
/// each fire that went out.
fn homestead_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let row = |id: rules::ProjectId, what: &str, n: Option<u32>| {
        // A station by the grade that stands.
        let top = rules::projects::grade(&sim.content, &sim.world, id);
        let def = sim.content.projects.get(top.map_or(id, |(top, _)| top));
        let icon = def.icon.clone().unwrap_or_default();
        AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: def.id.clone(),
            icon: IconRef::new(icon),
            name: text.get(&format!("project.{}", def.id)),
            value: text.get(what),
            note: n.map_or_default(|n| fmt.count(i64::from(n))),
            raw: (i64::from(n.unwrap_or(1)), 0),
            spent: false,
            rarity: 0,
        }
    };
    let built = report.built.iter().map(|&p| row(p, "away.built", None));
    let loads = report.loads.iter();
    let loads = loads.map(|(&p, &n)| {
        let what = if n == 1 { "away.load" } else { "away.loads" };
        row(p, what, Some(n))
    });
    let waits = report.waits.iter();
    let waits = waits.map(|&p| row(p, "away.load_waits", None));
    let dry = report.ran_dry.iter();
    // Its page shows what it wants.
    let lacking = |p: rules::ProjectId, what: &str| AwayRow {
        lack: Some(need::plain(sim, Want::Station(p), true, text)),
        ..row(p, what, None)
    };
    let dry = dry.map(|&p| lacking(p, "away.ran_dry"));
    let out = report.went_out.iter();
    // Where no work goes on without a fire, logs burnt once its fuel was gone.
    let logs = |p| rules::fires::needs(&sim.content, p);
    let out = out.map(|&p| {
        if logs(p) {
            AwayRow {
                lack: Some(need::plain(sim, Want::Station(p), false, text)),
                ..row(p, "away.fire_logs", None)
            }
        } else {
            lacking(p, "away.fire_out")
        }
    });
    let loads = built.chain(loads).chain(waits);
    loads.chain(dry).chain(out).collect()
}

/// A row of each thing brought back towards its best, then of each upgraded,
/// that is still there.
fn upgraded_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let ctx = text.ctx();
    let row = |(id, &(from, to)): (&InstanceId, &(Ql, Ql))| {
        let item = report.thing(&sim.world, *id)?;
        let def = sim.content.items.get(item);
        let [before, after] = [from, to].map(|ql| fmt.ql(ql.0));
        let words = [("before", &before as _), ("after", &after as _)];
        let gained = fmt.ql(to.0.saturating_sub(from.0));
        Some(AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: text.get(&format!("item.{}", def.id)),
            value: ctx.text_with("away.change", &words),
            note: ctx.text_with("away.gained", &[("gained", &gained)]),
            rarity: 0,
            raw: (i64::from(from.0), i64::from(to.0)),
            spent: false,
        })
    };
    // One thing has a new number each time it was as new and is used again: those of an
    // item are told together.
    let mut by_item: BTreeMap<ItemId, u32> = BTreeMap::new();
    for (id, back) in &report.restored {
        if let Some(item) = report.thing(&sim.world, *id) {
            let all = by_item.entry(item).or_default();
            *all = all.saturating_add(back.0);
        }
    }
    // Before what it was raised to from there.
    let restored = by_item.into_iter().map(|(item, back)| {
        let def = sim.content.items.get(item);
        AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: text.get(&format!("item.{}", def.id)),
            value: text.get("away.restored"),
            note: ctx.text_with("away.gained", &[("gained", &fmt.ql(back))]),
            rarity: 0,
            raw: (0, i64::from(back)),
            spent: false,
        }
    });
    let restored: Vec<_> = restored.collect();
    let upgraded = report.upgraded.iter().filter_map(row);
    let raised = report.raised.iter().map(|(&p, &(from, to))| {
        let (before, after) = (fmt.ql(from.0), fmt.ql(to.0));
        let gained = fmt.ql(to.sub_floor(from).0);
        let words = [("before", &before as _), ("after", &after as _)];
        AwayRow {
            lack: None,
            paid: None,
            hold: false,
            id: sim.content.projects.get(p).id.clone(),
            icon: pages::homestead::icon_of(&sim.content, p),
            name: pages::homestead::name_of(&sim.content, p, text),
            value: ctx.text_with("away.change", &words),
            note: ctx.text_with("away.gained", &[("gained", &gained)]),
            rarity: 0,
            raw: (i64::from(from.0), i64::from(to.0)),
            spent: false,
        }
    });
    let raised: Vec<_> = raised.collect();
    restored.into_iter().chain(upgraded).chain(raised).collect()
}

/// A row of a skill or characteristic that moved `before` to `after`.
fn points_row(
    text: &Text<'_>,
    fmt: &Fmt,
    (id, icon): (&str, &str),
    name: String,
    (before, after): (Pts, Pts),
) -> AwayRow {
    let ctx = text.ctx();
    // Two decimals, as a quality has: a page's head alone shows all six.
    let short = |p: Pts| fmt.ql(p.0 / (Pts::SCALE / QL_SCALE));
    let gained = Pts(after.0.saturating_sub(before.0));
    AwayRow {
        lack: None,
        paid: None,
        hold: false,
        id: id.to_owned(),
        icon: IconRef::new(icon),
        name,
        value: ctx.text_with(
            "away.change",
            &[("before", &short(before)), ("after", &short(after))],
        ),
        note: ctx.text_with("away.gained", &[("gained", &short(gained))]),
        rarity: 0,
        raw: (i64::from(before.0), i64::from(after.0)),
        spent: false,
    }
}

/// A row of `n` of something that was found, and `what` came of it.
fn count_row(fmt: &Fmt, of: (&str, &str), name: String, what: String, n: u64) -> AwayRow {
    AwayRow {
        note: fmt.count(i64::try_from(n).unwrap_or(i64::MAX)),
        spent: false,
        ..spent_row(fmt, of, name, what, n)
    }
}

/// A row of `n` of something that is gone, and `what` became of it.
fn spent_row(fmt: &Fmt, (id, icon): (&str, &str), name: String, what: String, n: u64) -> AwayRow {
    let n = i64::try_from(n).unwrap_or(i64::MAX);
    AwayRow {
        lack: None,
        paid: None,
        hold: false,
        id: id.to_owned(),
        icon: IconRef::new(icon),
        name,
        value: what,
        note: fmt.count(-n),
        rarity: 0,
        raw: (n, 0),
        spent: true,
    }
}

/// Whether a click on what `view` shows counts yet: the report of a time away
/// comes by itself, under a pointer that may be clicking.
pub fn takes(view: &ModalView, ui: &UiState) -> bool {
    !matches!(view.body, ModalBody::Away(_)) || ui.modal_age >= SETTLE_TICKS
}

/// What the pointer asks of the modal `view` this frame, before the rest
/// of the shell sees it: a click on a button does what it says; a click on its close mark, or outside it
/// (the dimmed page, the sidebar, the header), closes it if it closes. A
/// toast's click is the toast's.
pub fn pointer(view: &ModalView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    // The shell's own: a toast, the way to something needed, and a book.
    if matches!(hit.widget, widget::TOAST | widget::NEED | widget::ALMANAC) {
        return Vec::new();
    }
    let outside = hit.widget != widget::MODAL || hit.item == hit::OUTSIDE;
    if outside && !takes(view, ui) {
        return Vec::new();
    }
    if outside || hit.item == hit::CLOSE {
        return if view.closable() {
            vec![Intent::Close]
        } else {
            Vec::new()
        };
    }
    if hit.item == hit::HOLD {
        return vec![Intent::Close, Intent::Hold];
    }
    if let (ModalBody::Uses(uses), Some(row)) = (&view.body, hit.item.checked_sub(hit::ROW)) {
        let row = usize::try_from(row).ok().and_then(|n| uses.rows.get(n));
        return row.map_or_default(|row| {
            let action = ActionId(row.action);
            vec![Intent::Close, Intent::UseIn(action, uses.holding)]
        });
    }
    if let (ModalBody::Allow(allow), Some(row)) = (&view.body, hit.item.checked_sub(hit::ROW)) {
        let nth = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
        if let Some(picked) = allow.sheets.get(nth(row)) {
            // One alone is picked: its sheet is seen at once.
            let place = pages::bench_list::place(ui);
            ui.bench.picked.insert(place, picked.clone());
            ui.bench.rare = None;
            return vec![Intent::Close];
        }
        let act = match hit.item.checked_sub(hit::ONLY).map(nth) {
            Some(n) => {
                let only = allow.rows.get(n).and_then(|row| row.only.as_ref());
                only.filter(|b| b.enabled).and_then(|_| allow.onlys.get(n))
            }
            None => allow.acts.get(nth(row)),
        };
        return act.map_or_default(|act| vec![Intent::Run(act.clone())]);
    }
    if let (ModalBody::Allow(allow), Some(n)) = (&view.body, hit.item.checked_sub(hit::SCOPE)) {
        let nth = usize::try_from(n).unwrap_or(usize::MAX);
        return allow.scope_opens.get(nth).cloned().into_iter().collect();
    }
    if let (ModalBody::AutoSell(sells), Some(n)) = (&view.body, hit.item.checked_sub(hit::SCOPE)) {
        let nth = usize::try_from(n).unwrap_or(usize::MAX);
        let mut buttons = sells.rows.iter().flat_map(|row| &row.buttons);
        let on = buttons.nth(nth).filter(|button| button.enabled);
        let act = on.and_then(|_| sells.acts.get(nth));
        return act.cloned().map(Intent::Run).into_iter().collect();
    }
    match usize::try_from(hit.item) {
        Ok(i) if view.buttons.get(i).is_some_and(|b| b.enabled) => {
            pressed(&view.body, ui, i, view.buttons.len() > 2)
        }
        _ => Vec::new(),
    }
}

/// What button `i` of a modal showing `body` does; a find's has a Use it if
/// some recipe `uses` it.
fn pressed(body: &ModalBody, ui: &mut UiState, i: usize, uses: bool) -> Vec<Intent> {
    if ui.elsewhere {
        return vec![Intent::PlayHere];
    }
    match (body, ui.modal.as_mut()) {
        (ModalBody::Confirm(_), Some(ModalOpen::Confirm(open))) if i == 0 => {
            vec![open.then.clone(), Intent::Close]
        }
        (ModalBody::Quantity(_), Some(ModalOpen::Quantity(open))) => match i {
            QUANTITY_OK => vec![Intent::Run(open.then.command(open.count)), Intent::Close],
            QUANTITY_MAX => {
                open.count = open.max.max(1);
                Vec::new()
            }
            _ => match QUANTITY_STEPS.get(i) {
                Some(&step) => {
                    open.count = stepped(open.count, open.max, step);
                    Vec::new()
                }
                None => vec![Intent::Close],
            },
        },
        (ModalBody::Find(_), Some(ModalOpen::Find(found))) => {
            let holding = found.holding;
            // The last closes it; Use it is there for what some recipe takes.
            match i {
                0 => vec![Intent::Close, Intent::See(holding)],
                1 if uses => vec![Intent::Modal(ModalOpen::Uses(holding))],
                _ => vec![Intent::Close],
            }
        }
        (ModalBody::Allow(allow), _) if let Some(press) = allow.presses.get(i) => press.clone(),
        (ModalBody::StorageFull(_), _) if i == 0 => {
            vec![Intent::Close, Intent::Open(PageRef::Bank)]
        }
        (ModalBody::Won(won), _) if i == 0 => {
            let tab = won.tab.clone().map(Intent::Go);
            std::iter::once(Intent::Close).chain(tab).collect()
        }
        (ModalBody::Pet(_), Some(ModalOpen::Pet(skill))) if i == 0 => {
            vec![Intent::Close, Intent::Pet(*skill)]
        }
        (ModalBody::StorageFull(_), _) if i == 1 => {
            vec![Intent::Close, Intent::Open(PageRef::Shop)]
        }
        (ModalBody::Away(view), _) if i == 0 => {
            let next = view.next.clone();
            std::iter::once(Intent::Close).chain(next).collect()
        }
        (ModalBody::CatchingUp(_), _) => Vec::new(),
        _ => vec![Intent::Close],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::away::WentBack;
    use rules::content::fixtures;
    use rules::state::StackKey;
    use rules::units::Steps;
    use shuyi::ui::frame::Hit;
    use std::collections::BTreeMap;

    /// No intent.
    const NONE: [Intent; 0] = [];

    /// A report of an hour's felling on the tiny content.
    fn report(sim: &Sim) -> AwayReport {
        let c = &sim.content;
        let (birch, _) = c.items.find("log_birch").unwrap();
        let (skill, _) = c.skills.find("woodcutting").unwrap();
        let (fell, _) = c.actions.find("fell_birch").unwrap();
        let (rat, _) = c.creatures.find("large_rat").unwrap();
        AwayReport {
            credited: Steps(216_000),
            beyond_cap: Steps(0),
            rested_gained: Steps(0),
            activity_at_start: Some(fell),
            stopped: Some((rules::event::StopReason::BankFull, Steps(151_200))),
            completions: 400,
            skills: BTreeMap::from([(skill, (Pts(12_004_100), Pts(14_551_200)))]),
            got: BTreeMap::from([(StackKey::common(birch), (48, 48 * 234_100))]),
            kills: BTreeMap::from([(rat, 3)]),
            from: Steps(600),
            at: Steps(216_600),
            ..AwayReport::default()
        }
    }

    /// Each piece of work has its line, in order, with its time.
    #[test]
    fn the_away_view_says_what_went_on_after_the_work() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(fixtures::tiny(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let to = sim.content.actions.names.get("fell_birch").unwrap();
        let why = StopReason::BankFull;
        let mut report = AwayReport {
            stopped: None,
            went_back: vec![WentBack {
                why,
                to,
                at: Steps(36_000),
            }],
            ..report(&sim)
        };
        let view = away_view(&report, &sim, &text, &fmt);
        assert!(view.going);
        let lines = |view: &AwayView| view.summary[..3].join("\n");
        let said = lines(&view);
        let (first, then) = said.split_once('\n').unwrap();
        assert!(first.contains(&fmt.duration_steps(36_000)), "{said}");
        assert!(then.contains(&text.get("action.fell_birch")), "{said}");
        assert!(then.contains(&fmt.duration_steps(180_000)), "{said}");
        assert!(!said.contains(&text.get("away.kept_on")), "{said}");
        // That ended too.
        report.stopped = Some((StopReason::BankFull, Steps(72_000)));
        let said = lines(&away_view(&report, &sim, &text, &fmt));
        assert_eq!(said.matches(&fmt.duration_steps(36_000)).count(), 2);
        assert!(said.contains(&fmt.duration_steps(72_000)), "{said}");
    }

    #[test]
    fn the_away_view_says_what_the_report_holds() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(fixtures::tiny(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let report = report(&sim);
        let view = away_view(&report, &sim, &text, &fmt);
        assert_eq!(view.away_steps, 216_000);
        assert_eq!(view.simulated_steps, 216_000);
        assert!(view.time.contains(&fmt.duration_steps(216_000)), "{view:?}");
        let ran = text.get("action.fell_birch");
        assert!(view.headline == ran, "{view:?}");
        assert!(!view.going, "the bank was full");
        // 400 attempts and the 48 logs they gave (ticket 0409).
        assert!(
            view.summary
                .iter()
                .any(|l| l.contains("400") && l.contains("48")),
            "{view:?}"
        );
        let ids: Vec<&str> = view.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["got", "skills"]);
        let skill = &view.sections[1].rows[0];
        assert_eq!(skill.raw, (12_004_100, 14_551_200));
        assert!(skill.value.contains("12.00"), "{skill:?}");
        assert!(skill.value.contains("14.55"), "{skill:?}");
        assert_eq!(
            skill.note,
            ctx.text_with("away.gained", &[("gained", &"2.54")])
        );
        let got = &view.sections[0].rows[0];
        assert_eq!(got.raw, (48, 234_100));
        assert!(got.value.contains("23.41"), "{got:?}");
        let (_, log) = sim.content.items.find("log_birch").unwrap();
        assert_eq!(got.icon.id, log.icon);
        let rat = text.get("creature.large_rat");
        let killed = view.summary.iter().any(|l| l.contains(&rat));
        assert!(killed, "{view:?}");
        let [things, learned] = view.columns();
        // Each a head and a row.
        assert_eq!((things.len(), learned.len(), view.lines()), (2, 2, 1));
    }

    /// The view of `report`, and the game's text.
    fn told(report: &AwayReport, sim: &Sim) -> (AwayView, ModalView) {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let open = ModalOpen::Away(Box::new(report.clone()));
        let modal = build(&open, sim, &text, &fmt);
        (away_view(report, sim, &text, &fmt), modal)
    }

    #[test]
    fn what_was_made_one_by_one_is_listed_and_what_was_used_is_a_loss() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let (hatchet, _) = sim.content.items.find("hatchet").unwrap();
        let mut report = report(&sim);
        let (log, _) = sim.content.items.find("log_birch").unwrap();
        report.got.clear();
        report.made = 60;
        let made = StackKey::common(hatchet);
        report.got.insert(made, (60, 60 * 300_000));
        report.used.insert(StackKey::common(log), 58);
        let (view, _) = told(&report, &sim);
        let made = &view.sections[0].rows[0];
        assert_eq!((made.id.as_str(), made.note.as_str()), ("hatchet", "60"));
        assert!(made.value.contains("30.00"), "{made:?}");
        let used = &view.sections[1].rows[0];
        assert_eq!((used.note.as_str(), used.spent), ("-58", true));
        assert!(!view.haul(), "what is gone is no haul");
    }

    #[test]
    fn a_fight_with_no_kill_is_still_a_fight() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let (rat, _) = sim.content.creatures.find("large_rat").unwrap();
        let mut report = AwayReport {
            credited: Steps(216_000),
            fighting_at_start: true,
            foe_at_start: Some(rat),
            stopped: Some((StopReason::Died, Steps(60))),
            ..AwayReport::default()
        };
        let (view, _) = told(&report, &sim);
        assert!(
            view.headline.contains("Rat") || view.headline.contains("rat"),
            "{view:?}"
        );
        report.fighting_at_start = false;
        let (idle, _) = told(&report, &sim);
        assert_ne!(view.headline, idle.headline);
    }

    #[test]
    fn an_easier_foe_is_told_of_while_it_is_fought() {
        let mut sim = Sim::new(fixtures::tiny(), 1);
        let (rat, _) = sim.content.creatures.find("large_rat").unwrap();
        let report = AwayReport {
            fighting_at_start: true,
            settled: Some((rat, rat)),
            ..report(&sim)
        };
        let lines = |sim: &Sim| told(&report, sim).0.summary.len();
        // That one was too hard as well, and the fight is over.
        let over = lines(&sim);
        let fight = |pick| Box::new(rules::combat::Fight::new(rules::AreaId(0), pick));
        sim.world.activity = Activity::Fighting(fight(Some(rat)));
        assert_eq!(lines(&sim), over + 1);
        // Any creature of the place is another fight.
        sim.world.activity = Activity::Fighting(fight(None));
        assert_eq!(lines(&sim), over);
    }

    #[test]
    fn work_cut_short_by_the_most_time_away_says_how_long_it_went_on() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut report = report(&sim);
        report.stopped = None;
        let (whole, _) = told(&report, &sim);
        report.beyond_cap = Steps(3 * 216_000);
        let (cut, _) = told(&report, &sim);
        assert_ne!(whole.summary[0], cut.summary[0]);
        assert!(cut.summary[0].contains("1h 00m"), "{cut:?}");
        assert!(cut.time.contains("4h 00m"), "{cut:?}");
    }

    #[test]
    fn a_gain_too_small_to_show_is_left_out() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut report = report(&sim);
        for moved in report.skills.values_mut() {
            moved.1 = Pts(moved.0.0 + 9_999);
        }
        let (view, _) = told(&report, &sim);
        assert!(view.sections.iter().all(|s| s.id != "skills"), "{view:?}");
    }

    #[test]
    fn work_that_stopped_has_a_button_for_what_to_do_about_it() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let mut report = report(&sim);
        let (_, full) = told(&report, &sim);
        let mut ui = UiState::default();
        assert_eq!(full.buttons.len(), 2);
        assert_eq!(
            pressed(&full.body, &mut ui, 0, false),
            [Intent::Close, Intent::Open(PageRef::Bank)]
        );
        assert_eq!(pressed(&full.body, &mut ui, 1, false), [Intent::Close]);
        report.stopped = None;
        let (_, on) = told(&report, &sim);
        assert_eq!(on.buttons.len(), 1);
        assert_eq!(pressed(&on.body, &mut ui, 0, false), [Intent::Close]);
    }

    #[test]
    fn five_minutes_away_shows_the_report_and_less_a_toast() {
        let sim = Sim::new(fixtures::tiny(), 7);
        let mut report = AwayReport {
            credited: Steps(AWAY_CARD_STEPS - 1),
            ..AwayReport::default()
        };
        assert!(!shows_card(&report, &sim));
        report.beyond_cap = Steps(1);
        assert!(shows_card(&report, &sim));
    }

    #[test]
    fn a_quantity_steps_within_one_and_its_most() {
        assert_eq!(stepped(1, 50, -10), 1);
        assert_eq!(stepped(45, 50, 10), 50);
        assert_eq!(stepped(5, 0, 1), 1);
        let mut ui = UiState::default();
        let (fell, _) = fixtures::tiny().actions.find("fell_birch").unwrap();
        ui.modal = Some(ModalOpen::Quantity(QuantityOpen {
            title: String::new(),
            count: 1,
            max: 30,
            then: QuantityFor::Start(fell),
        }));
        let body = ModalBody::Quantity(QuantityView::default());
        assert_eq!(pressed(&body, &mut ui, 3, false), NONE);
        assert_eq!(pressed(&body, &mut ui, 2, false), NONE);
        let intents = pressed(&body, &mut ui, QUANTITY_OK, false);
        assert_eq!(
            intents,
            [
                Intent::Run(Command::Start {
                    action: fell,
                    target: None,
                    until: Until::Count(12)
                }),
                Intent::Close
            ]
        );
        assert_eq!(pressed(&body, &mut ui, QUANTITY_MAX, false), NONE);
        let Some(ModalOpen::Quantity(open)) = &ui.modal else {
            panic!("{:?}", ui.modal)
        };
        assert_eq!(open.count, 30);
        assert_eq!(
            pressed(&body, &mut ui, QUANTITY_OK + 1, false),
            [Intent::Close]
        );
    }

    #[test]
    fn a_click_outside_closes_all_but_the_catch_up_bar() {
        let click = |widget, item| {
            let mut pointer = PointerInput::at(0, 0);
            pointer.clicked = Some(Hit::new(
                shuyi::prelude::Rect::new(0, 0, 1, 1),
                widget,
                item,
            ));
            pointer
        };
        let mut ui = UiState {
            modal: Some(ModalOpen::StorageFull),
            ..UiState::default()
        };
        let notice = ModalView {
            close: Some(String::new()),
            buttons: vec![ButtonView::default(); 3],
            ..ModalView::default()
        };
        for (widget, item) in [
            (widget::MODAL, hit::OUTSIDE),
            (widget::MODAL, hit::CLOSE),
            (widget::SIDEBAR, 3),
            (widget::HEADER, 0),
        ] {
            assert_eq!(
                pointer(&notice, &mut ui, &click(widget, item)),
                [Intent::Close]
            );
        }
        assert_eq!(
            pointer(&notice, &mut ui, &click(widget::MODAL, hit::BOX)),
            NONE
        );
        assert_eq!(pointer(&notice, &mut ui, &click(widget::TOAST, 0)), NONE);
        // A disabled button does nothing; the notice's first opens the bank.
        assert_eq!(pointer(&notice, &mut ui, &click(widget::MODAL, 0)), NONE);
        let mut notice = notice;
        notice.buttons[0].enabled = true;
        assert_eq!(
            pointer(&notice, &mut ui, &click(widget::MODAL, 0)),
            [Intent::Close, Intent::Open(PageRef::Bank)]
        );
        let bar = ModalView {
            body: ModalBody::CatchingUp(CatchingUpView::default()),
            ..ModalView::default()
        };
        assert_eq!(
            pointer(&bar, &mut ui, &click(widget::MODAL, hit::OUTSIDE)),
            NONE
        );
        assert_eq!(pointer(&bar, &mut ui, &click(widget::SIDEBAR, 0)), NONE);
        // The report comes up unasked: a click meant for the page under it
        // doesn't close it unread.
        let report = ModalView {
            close: Some(String::new()),
            buttons: vec![lit(ButtonView {
                enabled: true,
                ..ButtonView::default()
            })],
            body: ModalBody::Away(AwayView::default()),
            ..ModalView::default()
        };
        let outside = click(widget::SIDEBAR, 0);
        assert_eq!(pointer(&report, &mut ui, &outside), NONE);
        assert_eq!(
            pointer(&report, &mut ui, &click(widget::MODAL, 0)),
            [Intent::Close]
        );
        ui.modal_age = SETTLE_TICKS;
        assert_eq!(pointer(&report, &mut ui, &outside), [Intent::Close]);
    }
}
