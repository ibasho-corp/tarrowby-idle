//! The bank's hold on the page (`docs/design/economy.md` §3, ticket 0756): what a full
//! bank had no room for, to be taken or thrown away.
//!
//! While something is in it the bank has a button for it, beside its tabs. The grid
//! then shows the hold's kinds, the oldest first, and the sheet tells of the one picked,
//! or of them all. What goes where is the rules' to say (`rules::hold`).

use rules::bank_cmd::{self, BankCmd};
use rules::content::kinds::shop::Give;
use rules::state::{Pick, Stack, StackKey};
use rules::units::Worth;
use rules::{Command, Holding, Ql, Sim, hold};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::almanac::links;
use super::bank::{BankLayout, BankView, Fact, Held, LedgerView, SHOW, SlotMark, slot_view};
use super::{Place, bundles, shop};
use crate::fmt::Fmt;
use crate::shell::asks;
use crate::shell::intent::{Intent, ModalOpen};
use crate::shell::modal::ConfirmOpen;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::ButtonView;

/// The page's button that opens the hold, or closes it: a `BUTTON` item, as all here.
pub const HOLD: u32 = 90;
/// Takes the kind picked.
pub const TAKE: u32 = 91;
/// Throws it away.
pub const THROW: u32 = 92;
/// Takes all there is room for.
pub const TAKE_ALL: u32 = 93;
/// Throws all away.
pub const THROW_ALL: u32 = 94;
/// Leads to where bank slots are sold.
pub const SLOTS: u32 = 95;

/// The hold's own state in the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoldUi {
    /// Whether the page shows it.
    pub open: bool,
    /// The kind picked.
    pub picked: Option<StackKey>,
}

/// The sheet of the hold; the kind picked is the page's own (`BankView::picked`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HoldView {
    /// Its title.
    pub title: String,
    /// How much of the picked kind, or of all, there is and what it sells for.
    pub facts: Vec<Fact>,
    /// Why the picked kind, or anything, can't be taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The words that lead to where bank slots are sold.
    pub slots: String,
    /// Take, Throw Away, Take All and Throw All Away.
    pub does: [ButtonView; 4],
    /// What they ask for, and then where the slots are sold.
    #[serde(skip)]
    pub acts: [Option<Intent>; 5],
}

impl HoldView {
    /// Whether a click on the page's button `item` does nothing now.
    pub fn off(&self, item: u32) -> bool {
        let at = item.checked_sub(TAKE).and_then(|n| usize::try_from(n).ok());
        at.and_then(|at| self.does.get(at))
            .is_some_and(|does| !does.enabled)
    }
}

/// The button of the hold in the bank of `sim`, while something is in it.
pub(super) fn button(sim: &Sim, text: &Text<'_>) -> Option<ButtonView> {
    let kinds = sim.world.bank.hold.len();
    (kinds > 0).then(|| ButtonView {
        label: text
            .ctx()
            .text_with("bank.hold.button", &[("kinds", &kinds)]),
        enabled: true,
        lit: false,
    })
}

/// Before the page is built: an empty hold is closed, and what is gone from it isn't
/// picked.
pub(super) fn settle(sim: &Sim, ui: &mut HoldUi) {
    let kinds = &sim.world.bank.hold;
    ui.open &= !kinds.is_empty();
    let there = |key: &StackKey| ui.open && kinds.iter().any(|(held, _)| held == key);
    ui.picked = ui.picked.filter(there);
}

/// A kind in the hold as the bank's own slots are.
fn held((key, units): &(StackKey, Stack)) -> Held {
    Held {
        holding: Holding::Stack(*key),
        copies: None,
        apart: false,
        pick: Pick::Worst,
        cut: None,
        item: key.item,
        ql: units.ql(),
        best: units.best(),
        top: Ql::ZERO,
        rarity: key.rarity,
        count: units.count,
        locked: false,
        bundles: None,
    }
}

/// The question before `kinds` are thrown away: as many of each as it shows, whatever
/// comes while it is open.
fn ask(sim: &Sim, kinds: &[(StackKey, Stack)], text: &Text<'_>, fmt: &Fmt) -> Intent {
    let shown = kinds.iter().map(|(key, units)| (*key, units.count));
    let then = Command::Bank(BankCmd::Throw(shown.collect()));
    if asks::loss(sim, &then).is_none() {
        return Intent::Run(then);
    }
    let named = kinds.iter().map(|(key, units)| {
        let name = super::item_name(&sim.content, key.item, text);
        Fact::new(name, bundles::many(fmt, units.count))
    });
    let mut facts: Vec<Fact> = named.collect();
    facts.push(sells_for(sim, kinds, text, fmt));
    Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
        title: text.get("bank.hold.ask"),
        question: String::new(),
        facts,
        copper: None,
        yes: text.get("bank.hold.throw"),
        no: text.get("bank.select.keep"),
        then: Intent::Run(then),
    })))
}

/// What `kinds` sell for together; of one that is never sold, that.
fn sells_for(sim: &Sim, kinds: &[(StackKey, Stack)], text: &Text<'_>, fmt: &Fmt) -> Fact {
    let label = text.get("bank.select.sells");
    if let [(key, _)] = kinds
        && !bank_cmd::sold(&sim.content, key.item)
    {
        return Fact::new(label, text.get("bank.select.never"));
    }
    let sold = kinds.iter();
    let sold = sold.filter(|(key, _)| bank_cmd::sold(&sim.content, key.item));
    let worths = sold.map(|kind| hold::worth(&sim.content, &sim.world, kind).0);
    let copper = Worth(worths.fold(0, u64::saturating_add)).copper().0;
    Fact::price(label, fmt.coins(copper), copper)
}

/// Where bank slots are sold.
fn slots_at(sim: &Sim) -> Option<Intent> {
    let mut shops = sim.content.shops.iter();
    let (shop, _) = shops.find(|(_, def)| {
        let mut gives = def.offers.iter().map(|offer| &offer.give);
        gives.any(|give| matches!(give, Give::BankSlots(_)))
    })?;
    Some(Intent::Go(Place {
        // check-text: not player text, a page's id
        page: "shop".to_owned(),
        tab: shop::tab_of(sim, shop)?,
        action: String::new(),
    }))
}

/// The bank's page while it shows the hold.
pub(super) fn build(
    sim: &Sim,
    ui: &UiState,
    text: &Text<'_>,
    fmt: &Fmt,
    layout: &BankLayout,
) -> BankView {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let kinds = &bank.hold[..];
    let key = ui.bank.hold.picked;
    let slots = kinds.iter().map(|kind| {
        let mut slot = slot_view(sim, ui, &held(kind), text, fmt);
        slot.icon = links::item_icon(sim, kind.0.item);
        slot.marks.clear();
        slot.marks
            .extend((key == Some(kind.0)).then_some(SlotMark::Selected));
        slot
    });
    let slots: Vec<_> = slots.collect();
    let at = kinds.iter().position(|(held, _)| Some(*held) == key);
    let picked = at.map(|at| &kinds[at]);
    let told = picked.map_or(kinds, std::slice::from_ref);
    let units = told.iter().map(|(_, units)| units.count);
    let units = units.fold(0, u64::saturating_add);
    let count = Fact::new(text.get("bank.select.items"), bundles::many(fmt, units));
    let fits = |kind: &(StackKey, Stack)| hold::fits(content, bank, kind);
    let any = kinds.iter().any(fits);
    let takes = picked.map_or(any, fits);
    let button = |key: &str, enabled| ButtonView {
        label: text.get(key),
        enabled,
        lit: false,
    };
    let run = |cmd| Intent::Run(Command::Bank(cmd));
    let throws = |kinds| ask(sim, kinds, text, fmt);
    let of = content.tuning.start.hold_kinds;
    let used = u16::try_from(kinds.len()).unwrap_or(u16::MAX);
    let worth = sells_for(sim, kinds, text, fmt);
    BankView {
        show: ui.says.button(text),
        says: ui.says,
        first: 0,
        count: used,
        picked: at.map(|at| slots[at].clone()),
        slots,
        cols: layout.cols(),
        rows: layout.rows(),
        used: Some((used, of)),
        shut: of,
        used_text: text
            .ctx()
            .text_with("bank.hold.used", &[("used", &used), ("kinds", &of)]),
        value: worth.value.clone(),
        worth: worth.coins.unwrap_or(0),
        ledger: LedgerView {
            facts: vec![Fact {
                label: text.get("bank.fact.worth"),
                ..worth
            }],
            ..LedgerView::default()
        },
        hold_button: Some(ButtonView {
            lit: true,
            ..button("bank.select.done", true)
        }),
        hold: Some(HoldView {
            title: text.get("bank.hold"),
            facts: vec![count, sells_for(sim, told, text, fmt)],
            why: (!takes).then(|| text.get("bank.hold.no_room")),
            slots: text.get("bank.hold.slots"),
            does: [
                button("bank.hold.take", picked.is_some() && takes),
                button("bank.hold.throw", picked.is_some()),
                button("bank.hold.take_all", any),
                button("bank.hold.throw_all", true),
            ],
            acts: [
                key.map(|key| run(BankCmd::Take(key))),
                picked.map(|kind| throws(std::slice::from_ref(kind))),
                Some(run(BankCmd::TakeAll)),
                Some(throws(kinds)),
                slots_at(sim),
            ],
        }),
        ..BankView::default()
    }
}

/// What the pointer asks of the page this frame while it shows the hold.
pub(super) fn pointer(
    view: &BankView,
    hold: &HoldView,
    ui: &mut UiState,
    p: &PointerInput,
) -> Vec<Intent> {
    let Some(hit) = p.clicked else {
        return Vec::new();
    };
    if hit.widget == widget::SLOT {
        let slot = u16::try_from(hit.item).ok().and_then(|n| view.slot(n));
        if let Some(Holding::Stack(key)) = slot.map(|slot| slot.holding) {
            ui.bank.hold.picked = Some(key);
        }
    }
    if hit.widget != widget::BUTTON || hold.off(hit.item) {
        return Vec::new();
    }
    match hit.item {
        SHOW => ui.says = ui.says.other(),
        HOLD => ui.bank.hold = HoldUi::default(),
        TAKE..=SLOTS => {
            let act = usize::try_from(hit.item - TAKE).ok();
            let act = act.and_then(|at| hold.acts.get(at)).cloned();
            return act.flatten().into_iter().collect();
        }
        _ => {}
    }
    Vec::new()
}
