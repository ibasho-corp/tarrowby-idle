//! At how many wounds the character steps back, on the fight page (ticket 0757): a strap
//! across the foot of its portrait, and the menu that opens under it.

use rules::combat::{self, FightCmd, LINES};
use rules::hunt::uniques;
use rules::ids::CreatureId;
use rules::units::Ql;
use rules::{Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bench_list::BenchMenu;
use super::workbench::MenuView;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::ButtonView;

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
    pub menu: Option<MenuView>,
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
    let row = |at: u8| ButtonView {
        label: ctx.text_with("bag.wounds", &[("n", &at)]),
        enabled: true,
        lit: u32::from(at) == now,
    };
    StepBackView {
        words: ctx.text_with(words, &[("n", &now)]),
        open,
        menu: (open && ui.bench.menu == Some(BenchMenu::StepBack)).then(|| MenuView {
            under: LINE,
            rows: LINES.map(row).into(),
            ..MenuView::default()
        }),
    }
}

/// What the pointer asks of the strap and its menu; `None` when it isn't theirs. The open
/// menu takes the page's click that closes it, and is shut where there is no strap.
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
    if !there || pointer.clicked.is_some() || pointer.released {
        ui.bench.menu = None;
    }
    let row = on(widget::MODAL).and_then(|hit| usize::try_from(hit.item).ok());
    let at = row.filter(|_| there).and_then(|n| LINES.get(n));
    let run = |&at| Intent::Run(Command::Fight(FightCmd::StepBack(at)));
    there.then(|| at.map(run).into_iter().collect())
}
