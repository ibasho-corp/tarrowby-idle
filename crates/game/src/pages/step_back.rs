//! At how many wounds the character steps back, on the fight page (tickets 0757, 0773): a
//! strap across the foot of its portrait, and the menu that opens under it, with three
//! suggestions and a number the player can type.

use rules::combat::{self, FightCmd, LINE as ALLOWED, LINES};
use rules::hunt::uniques;
use rules::ids::CreatureId;
use rules::units::Ql;
use rules::{Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bench_list::BenchMenu;
use crate::shell::amount::{self, Of};
use crate::shell::intent::Intent;
use crate::shell::modal::hit;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, NumberView};

/// The `BUTTON` item that opens the menu, beside the fight's own (`pages::combat`).
pub const LINE: u32 = 26;

/// The choice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StepBackView {
    /// What it is, with the wounds chosen.
    pub words: String,
    /// Whether it is the player's to pick: not against a great beast.
    pub open: bool,
    /// The menu, while it is open.
    pub menu: Option<RestMenu>,
}

/// The menu of the wounds to rest at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RestMenu {
    /// What its rows are.
    pub title: String,
    /// The wounds suggested, those chosen lit, and what each suits.
    pub rows: Vec<(ButtonView, String)>,
    /// What the number is, with the least and the most of it.
    pub own: String,
    /// The number chosen, which can be typed.
    pub number: NumberView,
}

/// The choice of `sim`'s fighter, who fights `foe` if there is one.
// check-text: not player text, text keys
pub fn build(sim: &Sim, ui: &UiState, foe: Option<CreatureId>, text: &Text<'_>) -> StepBackView {
    let ctx = text.ctx();
    let open = foe.is_none_or(|c| uniques::home(&sim.content, c).is_none());
    let now = combat::flees_from(&sim.content, &sim.world, foe).0 / Ql::SCALE;
    let words = if open {
        "combat.step_back"
    } else {
        "combat.steps_back"
    };
    let suits = ["combat.rest.easy", "combat.rest.hard", "combat.rest.most"];
    let row = |(at, suits): (u8, &str)| {
        let button = ButtonView {
            label: ctx.text_with("bag.wounds", &[("n", &at)]),
            enabled: true,
            lit: u32::from(at) == now,
        };
        (button, text.get(suits))
    };
    let (least, most) = (ALLOWED.start(), ALLOWED.end());
    StepBackView {
        words: ctx.text_with(words, &[("n", &now)]),
        open,
        menu: (open && ui.bench.menu == Some(BenchMenu::StepBack)).then(|| RestMenu {
            title: text.get("combat.rest.title"),
            rows: LINES.into_iter().zip(suits).map(row).collect(),
            own: ctx.text_with("combat.rest.own", &[("least", least), ("most", most)]),
            number: amount::shown(ui, Of::Rest, NumberView::new(now, u32::from(*most))),
        }),
    }
}

/// The command that puts the rest at `wounds`, or at the nearest there may be.
pub fn rest_at(wounds: u32) -> Intent {
    let at = u8::try_from(wounds).unwrap_or(u8::MAX);
    let at = at.clamp(*ALLOWED.start(), *ALLOWED.end());
    Intent::Run(Command::Fight(FightCmd::StepBack(at)))
}

/// What the pointer asks of the strap and its menu; `None` when it isn't theirs. The open
/// menu takes the page's click that closes it, but for one on its number, which
/// `shell/amount.rs` reads; it is shut where there is no strap.
pub fn input(
    view: Option<&StepBackView>,
    ui: &mut UiState,
    pointer: &PointerInput,
) -> Option<Vec<Intent>> {
    let there = view.is_some_and(|view| view.open);
    let on = |w| pointer.clicked.filter(|hit| hit.widget == w);
    if ui.bench.menu != Some(BenchMenu::StepBack) {
        on(widget::BUTTON).filter(|hit| there && hit.item == LINE)?;
        ui.bench.menu = Some(BenchMenu::StepBack);
        return Some(Vec::new());
    }
    if there && on(widget::MODAL).is_some_and(|on| on.item == hit::NUMBER) {
        return Some(Vec::new());
    }
    if !there || pointer.clicked.is_some() || pointer.released {
        ui.bench.menu = None;
    }
    let row = on(widget::MODAL).and_then(|hit| usize::try_from(hit.item).ok());
    let at = row.filter(|_| there).and_then(|n| LINES.get(n));
    there.then(|| at.map(|&at| rest_at(at.into())).into_iter().collect())
}
