//! What a recipe sells as it is made (`docs/design/economy.md` §2, ticket 0733): the
//! button on its sheet, and the window that sets it. The rules judge and sell
//! (`rules::autosell`).

use rules::autosell::{self, AutoSell, Rule};
use rules::settings::SettingCmd;
use rules::state::{Pile, Rarity, StackKey};
use rules::{ActionId, Command, Ql, Sim};

use crate::fmt::Fmt;
use crate::shell::toasts::{rarity_key, tier_of};
use crate::text::Text;
use crate::view::overlay::{AutoSellRow, AutoSellView, ModalBody, ModalView};
use crate::view::{ButtonView, ScrollView};

/// The steps the mark moves by, in whole quality, and the words of each.
// check-text: not player text, text keys
const STEPS: [(i32, &str); 4] = [
    (-5, "autosell.less_5"),
    (-1, "quantity.less_1"),
    (1, "quantity.more_1"),
    (5, "autosell.more_5"),
];
/// The highest mark, in whole quality: all but the perfect.
const MOST: i32 = 100;

/// The button on the sheet of `action`, lit while it sells; none where nothing it makes
/// can be sold.
pub fn button(sim: &Sim, action: ActionId, text: &Text<'_>) -> Option<ButtonView> {
    let rule = sim.world.autosell.get(&action);
    autosell::can(&sim.content, action).then(|| ButtonView {
        label: text.get("autosell.title"),
        enabled: true,
        lit: rule.is_some_and(|rule| rule.below.is_some()),
    })
}

/// The mark of `rule` in whole quality, 0 while it is off.
fn mark(rule: &Rule) -> i32 {
    let whole = rule.below.map_or(0, |ql| ql.0 / Ql::SCALE);
    i32::try_from(whole).unwrap_or(MOST)
}

/// The mark a `step` from `mark`: never under 1, which is what Off is for.
fn stepped(mark: i32, step: i32) -> i32 {
    (mark + step).clamp(mark.min(1), MOST)
}

/// What is saved up in `pile` of how many a sale takes; what is rare says so.
fn saved(key: StackKey, pile: &Pile, text: &Text<'_>, fmt: &Fmt) -> String {
    let n = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let (count, of) = (n(pile.count()), n(pile.size));
    // check-text: not player text, the names of the text's parts
    let words = [("count", &count as _), ("of", &of as _)];
    let words = text.ctx().text_with("autosell.count_of", &words);
    if key.rarity == Rarity::Common {
        return words;
    }
    let rarity = text.get(rarity_key(tier_of(key.rarity)));
    format!("{rarity} {words}")
}

/// The window that sets what `action` sells.
pub fn view(
    sim: &Sim,
    action: ActionId,
    close: Option<String>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ModalView {
    let none = Rule::default();
    let rule = sim.world.autosell.get(&action).unwrap_or(&none);
    let mark = mark(rule);
    let press = |key: &str, enabled, lit| ButtonView {
        label: text.get(key),
        enabled,
        lit,
    };
    // Its mark: the way back to none, then the steps.
    let mut acts = vec![AutoSell::Below(None)];
    let mut buttons = vec![press("settings.off", mark > 0, false)];
    for (step, key) in STEPS {
        let to = stepped(mark, step);
        buttons.push(press(key, to != mark, false));
        let ql = u32::try_from(to).unwrap_or(0) * Ql::SCALE;
        acts.push(AutoSell::Below(Some(Ql(ql))));
    }
    let below = AutoSellRow {
        label: text.get("autosell.below"),
        value: if mark == 0 {
            text.get("settings.off")
        } else {
            fmt.count(mark.into())
        },
        buttons,
        ..AutoSellRow::default()
    };
    let keeps = !rule.sell_rare;
    acts.push(AutoSell::KeepRare(!keeps));
    // check-text: not player text, text keys
    let on = if keeps { "settings.on" } else { "settings.off" };
    let rare = AutoSellRow {
        label: text.get("autosell.keep_rare"),
        buttons: vec![press(on, true, keeps)],
        ..AutoSellRow::default()
    };
    acts.push(AutoSell::TakeBack);
    let room = autosell::room_back(&sim.content, &sim.world, action);
    let any = !rule.saved.is_empty();
    let mut piles = rule
        .saved
        .iter()
        .map(|(key, pile)| saved(*key, pile, text, fmt));
    // The line is there with nothing saved up too: the buttons keep their places.
    let waits = AutoSellRow {
        label: text.get("autosell.saved"),
        value: piles.next().unwrap_or_else(|| fmt.count(0)),
        why: (any && !room).then(|| text.get("pages.bank_full")),
        buttons: vec![press("autosell.take_back", any && room, false)],
    };
    // Rare ones, and another thing the same work makes, wait apart.
    let others = piles.map(|value| AutoSellRow {
        value,
        ..AutoSellRow::default()
    });
    let rows = [below, rare, waits].into_iter().chain(others).collect();
    let act = |what| Command::Setting(SettingCmd::AutoSell { action, what });
    ModalView {
        title: text.get("autosell.title"),
        close,
        buttons: vec![press("modal.cancel", true, false)],
        scroll: ScrollView::default(),
        body: ModalBody::AutoSell(AutoSellView {
            rows,
            acts: acts.into_iter().map(act).collect(),
        }),
    }
}
