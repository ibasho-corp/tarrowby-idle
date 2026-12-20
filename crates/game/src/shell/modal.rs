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
//! ("While you were away") for [`AWAY_CARD_STEPS`] or more, a toast for
//! less.

use rules::Command;
use rules::Sim;
use rules::away::AwayReport;
use rules::ids::ActionId;
use rules::state::Until;
use rules::units::Pts;
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;

use crate::fmt::Fmt;
use crate::skin::widget;
use crate::text::Text;
use crate::view::ButtonView;
use crate::view::overlay::{
    AwayRow, AwaySection, AwayView, CatchingUpView, ConfirmView, ModalBody, ModalView, QuantityView,
};

use super::intent::{Intent, ModalOpen, PageRef};
use super::state::UiState;
use super::toasts::{self, Part};

/// The away report's lists' ids, in order.
// check-text: not player text, the lists' ids
const SECTIONS: [&str; 7] = ["skills", "chars", "got", "used", "eaten", "kills", "broke"];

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
}

/// What a count picked is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityFor {
    /// Doing an action that many times.
    Start(ActionId),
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
        }
    }
}

/// A count being picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantityOpen {
    /// What it is for, in words.
    pub title: String,
    /// The count picked, `1..=max`.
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
    /// The question.
    pub question: String,
    /// What Yes does.
    pub then: Command,
}

/// The buttons of a quantity: the steps, the most, OK and Cancel.
const QUANTITY_STEPS: [i64; 4] = [-10, -1, 1, 10];
/// The most's button.
const QUANTITY_MAX: usize = 4;
/// OK's button.
const QUANTITY_OK: usize = 5;

/// The modal shown over `sim`'s world: the catch-up bar while an away run
/// is open, else the one `ui` has open.
pub fn shown(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> Option<ModalView> {
    if let Some((done, total)) = catching_up(sim) {
        return Some(catching_up_view(done, total, text, fmt));
    }
    ui.modal
        .as_ref()
        .map(|open| build(open, ui.modal_scroll, sim, text, fmt))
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
        body: ModalBody::CatchingUp(CatchingUpView { done, total, note }),
    }
}

/// A button labelled with key `key`'s text.
fn button(text: &Text<'_>, key: &str) -> ButtonView {
    ButtonView {
        label: text.get(key),
        enabled: true,
        focused: false,
    }
}

/// The view of `open`, its lists scrolled by `scroll` rows.
pub fn build(open: &ModalOpen, scroll: u16, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> ModalView {
    let close = Some(text.get("modal.close"));
    match open {
        ModalOpen::Away(report) => ModalView {
            title: text.get("away.title"),
            close,
            buttons: vec![button(text, "away.continue")],
            body: ModalBody::Away(AwayView {
                scroll,
                ..away_view(report, sim, text, fmt)
            }),
        },
        ModalOpen::Confirm(open) => ModalView {
            title: open.title.clone(),
            close,
            buttons: vec![button(text, "modal.yes"), button(text, "modal.no")],
            body: ModalBody::Confirm(ConfirmView {
                question: open.question.clone(),
            }),
        },
        ModalOpen::Quantity(open) => {
            let mut buttons: Vec<ButtonView> = [
                "quantity.less_10",
                "quantity.less_1",
                "quantity.more_1",
                "quantity.more_10",
                "quantity.max",
                "modal.ok",
                "modal.cancel",
            ]
            .iter()
            .map(|key| button(text, key))
            .collect();
            for (i, step) in QUANTITY_STEPS.iter().enumerate() {
                buttons[i].enabled = stepped(open.count, open.max, *step) != open.count;
            }
            buttons[QUANTITY_MAX].enabled = open.count != open.max;
            ModalView {
                title: open.title.clone(),
                close,
                buttons,
                body: ModalBody::Quantity(QuantityView {
                    count: open.count,
                    max: open.max,
                    count_text: fmt.count(i64::from(open.count)),
                }),
            }
        }
        ModalOpen::ItemMenu(holding) => {
            let item = match holding {
                rules::command::Holding::Stack(key) => Some(key.item),
                rules::command::Holding::Instance(id) => {
                    sim.world.bank.instances.get(id).map(|i| i.item)
                }
            };
            let title = item.map_or_else(String::new, |id| {
                text.get(&format!("item.{}", sim.content.items.get(id).id))
            });
            ModalView {
                title,
                close,
                buttons: vec![button(text, "modal.cancel")],
                body: ModalBody::ItemMenu,
            }
        }
        ModalOpen::StorageFull => ModalView {
            title: text.get("storage_full.title"),
            close,
            buttons: vec![
                button(text, "storage_full.open_bank"),
                button(text, "modal.cancel"),
            ],
            body: ModalBody::StorageFull(vec![text.get("storage_full.body")]),
        },
    }
}

/// `count` moved by `step`, kept in `1..=max`.
fn stepped(count: u32, max: u32, step: i64) -> u32 {
    let moved = i64::from(count).saturating_add(step);
    u32::try_from(moved.clamp(1, i64::from(max.max(1)))).unwrap_or(1)
}

/// What the report of an away run that closed shows: the report, or for a
/// short run a toast.
pub fn after_away(report: AwayReport) -> Result<ModalOpen, Part> {
    let steps = report.credited.0.saturating_add(report.beyond_cap.0);
    if steps >= AWAY_CARD_STEPS {
        Ok(ModalOpen::Away(Box::new(report)))
    } else {
        Err(Part::Away(steps))
    }
}

/// The view of `report`, named from `sim`'s content.
pub fn away_view(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> AwayView {
    AwayView {
        away_steps: report.credited.0.saturating_add(report.beyond_cap.0),
        simulated_steps: report.credited.0,
        rested_steps: report.rested_gained.0,
        summary: summary(report, sim, text, fmt),
        sections: sections(report, sim, text, fmt),
        scroll: 0,
    }
}

/// The report's lines above its lists.
fn summary(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    let content = &sim.content;
    let ctx = text.ctx();
    let away = report.credited.0.saturating_add(report.beyond_cap.0);
    let mut summary = vec![ctx.text_with(
        "away.time",
        &[
            ("away", &fmt.duration_steps(away)),
            ("simulated", &fmt.duration_steps(report.credited.0)),
        ],
    )];
    if report.beyond_cap.0 > 0 {
        let beyond = fmt.duration_steps(report.beyond_cap.0);
        summary.push(ctx.text_with("away.beyond", &[("beyond", &beyond)]));
    }
    if report.rested_gained.0 > 0 {
        let rested = fmt.duration_steps(report.rested_gained.0);
        summary.push(ctx.text_with("away.rested", &[("rested", &rested)]));
    }
    summary.push(match report.activity_at_start {
        Some(action) => {
            let name = text.get(&format!("action.{}", content.actions.get(action).id));
            ctx.text_with("away.ran", &[("action", &name)])
        }
        None => text.get("away.ran_nothing"),
    });
    match &report.stopped {
        Some((why, when)) => summary.push(ctx.text_with(
            "away.stopped",
            &[
                ("when", &fmt.duration_steps(when.0)),
                ("why", &toasts::stop_words(why, sim, text)),
            ],
        )),
        None if report.activity_at_start.is_some() => summary.push(text.get("away.kept_on")),
        None => {}
    }
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    if report.completions > 0 {
        summary.push(ctx.text_with(
            "away.attempts",
            &[
                ("attempts", &count(report.completions)),
                ("made", &count(report.made)),
            ],
        ));
    }
    if report.deaths > 0 {
        summary.push(ctx.text_with("away.deaths", &[("deaths", &report.deaths)]));
    }
    if report.coins != 0 {
        let coins = fmt.coins(report.coins.unsigned_abs());
        let key = if report.coins < 0 {
            "away.coins_spent"
        } else {
            "away.coins_got"
        };
        summary.push(ctx.text_with(key, &[("coins", &coins)]));
    }
    let [rare, supreme, fantastic] = report.rarities;
    if rare + supreme + fantastic > 0 {
        summary.push(ctx.text_with(
            "away.rares",
            &[
                ("rare", &rare),
                ("supreme", &supreme),
                ("fantastic", &fantastic),
            ],
        ));
    }

    summary
}

/// The report's lists, each only when it has a row.
fn sections(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwaySection> {
    let content = &sim.content;
    let ctx = text.ctx();
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let points = |id: &str, name, moved| points_row(text, fmt, id, name, moved);
    let counted = |id: &str, name, n| count_row(fmt, id, name, n);
    let item_name = |id: rules::ids::ItemId| {
        let def = content.items.get(id);
        (def.id.as_str(), text.get(&format!("item.{}", def.id)))
    };

    let skills = report.skills.iter().map(|(&id, &moved)| {
        let def = content.skills.get(id);
        points(&def.id, text.get(&format!("skill.{}", def.id)), moved)
    });
    let chars = report.chars.iter().map(|(&id, &moved)| {
        let def = content.chars.get(id);
        points(&def.id, text.get(&format!("char.{}", def.id)), moved)
    });
    let got = report.got.iter().map(|(key, &(n, ql_sum))| {
        let (id, name) = item_name(key.item);
        let ql = ql_sum / n.max(1);
        let ql_text = fmt.ql(u32::try_from(ql).unwrap_or(u32::MAX));
        AwayRow {
            id: id.to_owned(),
            name,
            value: ctx.text_with("away.count_ql", &[("count", &count(n)), ("ql", &ql_text)]),
            note: String::new(),
            raw: (
                i64::try_from(n).unwrap_or(i64::MAX),
                i64::try_from(ql).unwrap_or(i64::MAX),
            ),
        }
    });
    let used = report.used.iter().map(|(key, &n)| {
        let (id, name) = item_name(key.item);
        counted(id, name, n)
    });
    let eaten = report.eaten.iter().map(|(&item, &n)| {
        let (id, name) = item_name(item);
        counted(id, name, u64::from(n))
    });
    let kills = report.kills.iter().map(|(&creature, &n)| {
        let def = content.creatures.get(creature);
        counted(
            &def.id,
            text.get(&format!("creature.{}", def.id)),
            u64::from(n),
        )
    });
    let mut broke: Vec<(rules::ids::ItemId, u64)> = Vec::new();
    for &item in &report.broke {
        match broke.iter_mut().find(|(i, _)| *i == item) {
            Some((_, n)) => *n += 1,
            None => broke.push((item, 1)),
        }
    }
    let broke = broke.into_iter().map(|(item, n)| {
        let (id, name) = item_name(item);
        counted(id, name, n)
    });

    let lists: [Vec<AwayRow>; 7] = [
        skills.collect(),
        chars.collect(),
        got.collect(),
        used.collect(),
        eaten.collect(),
        kills.collect(),
        broke.collect(),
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

/// A row of a skill or characteristic that moved `before` to `after`.
fn points_row(
    text: &Text<'_>,
    fmt: &Fmt,
    id: &str,
    name: String,
    (before, after): (Pts, Pts),
) -> AwayRow {
    let ctx = text.ctx();
    let crossed = after.whole().saturating_sub(before.whole());
    AwayRow {
        id: id.to_owned(),
        name,
        value: ctx.text_with(
            "away.change",
            &[
                ("before", &fmt.skill(i64::from(before.0))),
                ("after", &fmt.skill(i64::from(after.0))),
            ],
        ),
        note: if crossed > 0 {
            ctx.text_with("away.crossed", &[("levels", &crossed)])
        } else {
            String::new()
        },
        raw: (i64::from(before.0), i64::from(after.0)),
    }
}

/// A row of `n` of something.
fn count_row(fmt: &Fmt, id: &str, name: String, n: u64) -> AwayRow {
    let n = i64::try_from(n).unwrap_or(i64::MAX);
    AwayRow {
        id: id.to_owned(),
        name,
        value: fmt.count(n),
        note: String::new(),
        raw: (n, 0),
    }
}

/// What the pointer asks of the modal `view` this frame, before the rest
/// of the shell sees it: the wheel over it scrolls it; a click on a
/// button does what it says; a click on its close mark, or outside it
/// (the dimmed page, the sidebar, the header), closes it if it closes. A
/// toast's click is the toast's.
pub fn pointer(view: &ModalView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let on_modal = |hit: &Hit| hit.widget == widget::MODAL && hit.item != hit::OUTSIDE;
    if pointer.wheel != 0 && pointer.over.as_ref().is_some_and(on_modal) {
        let rows = i16::try_from(-pointer.wheel).unwrap_or(0);
        ui.modal_scroll = ui.modal_scroll.saturating_add_signed(rows);
    }
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    if hit.widget == widget::TOAST {
        return Vec::new();
    }
    if hit.widget != widget::MODAL || hit.item == hit::OUTSIDE || hit.item == hit::CLOSE {
        return if view.closable() {
            vec![Intent::Close]
        } else {
            Vec::new()
        };
    }
    match usize::try_from(hit.item) {
        Ok(i) if view.buttons.get(i).is_some_and(|b| b.enabled) => pressed(&view.body, ui, i),
        _ => Vec::new(),
    }
}

/// What button `i` of a modal showing `body` does.
fn pressed(body: &ModalBody, ui: &mut UiState, i: usize) -> Vec<Intent> {
    match (body, ui.modal.as_mut()) {
        (ModalBody::Confirm(_), Some(ModalOpen::Confirm(open))) if i == 0 => {
            vec![Intent::Run(open.then.clone()), Intent::Close]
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
        (ModalBody::StorageFull(_), _) if i == 0 => {
            vec![Intent::Close, Intent::Open(PageRef::Bank)]
        }
        (ModalBody::CatchingUp(_), _) => Vec::new(),
        _ => vec![Intent::Close],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;
    use rules::state::StackKey;
    use rules::units::Steps;
    use std::collections::BTreeMap;

    /// No intent.
    const NONE: [Intent; 0] = [];

    /// A report of an hour's felling on the tiny content.
    fn report(sim: &Sim) -> AwayReport {
        let c = &sim.content;
        let (birch, _) = c.items.find("log_birch").unwrap();
        let (hatchet, _) = c.items.find("hatchet").unwrap();
        let (skill, _) = c.skills.find("woodcutting").unwrap();
        let (fell, _) = c.actions.find("fell_birch").unwrap();
        let (rat, _) = c.creatures.find("large_rat").unwrap();
        AwayReport {
            credited: Steps(216_000),
            beyond_cap: Steps(0),
            rested_gained: Steps(0),
            activity_at_start: Some(fell),
            stopped: Some((rules::event::StopReason::ToolBroke(hatchet), Steps(151_200))),
            completions: 400,
            skills: BTreeMap::from([(skill, (Pts(12_004_100), Pts(14_551_200)))]),
            got: BTreeMap::from([(StackKey::common(birch), (48, 48 * 234_100))]),
            broke: vec![hatchet],
            kills: BTreeMap::from([(rat, 3)]),
            from: Steps(600),
            at: Steps(216_600),
            ..AwayReport::default()
        }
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
        assert!(
            view.summary[0].contains(&fmt.duration_steps(216_000)),
            "{view:?}"
        );
        let ran = text.get("action.fell_birch");
        assert!(view.summary.iter().any(|l| l.contains(&ran)), "{view:?}");
        let ids: Vec<&str> = view.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["skills", "got", "kills", "broke"]);
        let skill = &view.sections[0].rows[0];
        assert_eq!(skill.raw, (12_004_100, 14_551_200));
        assert!(skill.value.contains("12.004100"), "{skill:?}");
        assert!(skill.value.contains("14.551200"), "{skill:?}");
        assert_eq!(
            skill.note,
            ctx.text_with("away.crossed", &[("levels", &2u8)])
        );
        let got = &view.sections[1].rows[0];
        assert_eq!(got.raw, (48, 234_100));
        assert!(got.value.contains("23.41"), "{got:?}");
        assert_eq!(view.sections[2].rows[0].raw, (3, 0));
        assert_eq!(view.sections[3].rows[0].name, text.get("item.hatchet"));
    }

    #[test]
    fn five_minutes_away_shows_the_report_and_less_a_toast() {
        let mut report = AwayReport {
            credited: Steps(AWAY_CARD_STEPS - 1),
            ..AwayReport::default()
        };
        assert_eq!(
            after_away(report.clone()),
            Err(Part::Away(AWAY_CARD_STEPS - 1))
        );
        report.beyond_cap = Steps(1);
        assert!(matches!(after_away(report), Ok(ModalOpen::Away(_))));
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
        assert_eq!(pressed(&body, &mut ui, 3), NONE);
        assert_eq!(pressed(&body, &mut ui, 2), NONE);
        let intents = pressed(&body, &mut ui, QUANTITY_OK);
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
        assert_eq!(pressed(&body, &mut ui, QUANTITY_MAX), NONE);
        let Some(ModalOpen::Quantity(open)) = &ui.modal else {
            panic!("{:?}", ui.modal)
        };
        assert_eq!(open.count, 30);
        assert_eq!(pressed(&body, &mut ui, QUANTITY_OK + 1), [Intent::Close]);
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
            buttons: vec![ButtonView::default(); 2],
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
    }
}
