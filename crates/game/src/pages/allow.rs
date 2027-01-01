//! What may be used where any of a kind will do (ticket 0661): the list a click
//! on such a need opens, everything that fits with a switch each, and the words
//! for work that may use none of what there is. The rule is `rules::allow`.
//!
//! A row's click switches it, and "Only this" switches it on and all others off;
//! the line under its name leads to where the thing is had. What is still secret, a dish nobody has found, is left out.

use rules::allow::{self, Allow, Off, Taker};
use rules::content::Content;
use rules::content::givers::Giver;
use rules::refusal::Refusal;
use rules::settings::SettingCmd;
use rules::state::{Pick, Stack};
use rules::{Command, ItemId, Ql, Sim, TagId, improve, kitchen};

use super::need::{self, Want};
use super::{item_name, some_of};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::overlay::{AllowRow, AllowView, ModalBody, ModalView};
use crate::view::{ButtonView, IconRef, ScrollView};

/// Whether the player can know of `item`: it was had once, or something gives it
/// that is no secret.
fn known(sim: &Sim, item: ItemId) -> bool {
    let secret = |by: Giver| match by {
        Giver::Work { action, .. } => !kitchen::knows(&sim.content, &sim.world, action),
        _ => false,
    };
    let givers = sim.content.givers.get(&item);
    sim.world.records.things.contains_key(&item)
        || sim.world.bank.owns(item)
        || givers.is_none_or(|all| all.is_empty() || !all.iter().all(|gives| secret(gives.by)))
}

/// What fits `tag` and is no secret.
pub fn told(sim: &Sim, tag: TagId) -> Vec<ItemId> {
    let all = allow::fits(&sim.content, tag).iter().copied();
    all.filter(|&item| known(sim, item)).collect()
}

/// How many units of `tag` that `taker` may use the bank holds for `pick`.
pub fn held(sim: &Sim, (taker, tag): (Taker, TagId), pick: Pick) -> u64 {
    let rule = allow::rule(&sim.content, &sim.world, taker, tag);
    let on = allow::fits(&sim.content, tag).iter();
    let on = on.filter(|&&item| rule.may(item));
    on.map(|&item| allow::free(&sim.world.bank, item, pick))
        .sum()
}

/// Why nothing brings `item` back to its best, with `tag`.
pub fn none_to_restore(sim: &Sim, item: ItemId, tag: TagId) -> Refusal {
    let by = improve::action_for(&sim.content, item).map_or(Taker::Any, Taker::Action);
    let rule = allow::rule(&sim.content, &sim.world, by, tag);
    rule.lacking(&sim.world.bank, Pick::Best)
}

/// That what is `off` of `tag` is why there is none; nothing for some the bank
/// doesn't hold.
pub fn off_words(content: &Content, (tag, off): (TagId, Off), text: &Text<'_>) -> Option<String> {
    match off {
        Off::All => {
            let what = some_of(content, tag, text);
            Some(text.ctx().text_with("allow.none_on", &[("what", &what)]))
        }
        Off::Held(item) => {
            let item = item_name(content, item, text);
            Some(text.ctx().text_with("allow.is_off", &[("item", &item)]))
        }
        Off::Others => None,
    }
}

/// The words for work that is out of what it may use of `tag`: by the first of
/// `keys`, and by the second where nothing is on.
pub fn none_words(
    content: &Content,
    (tag, off): (TagId, Off),
    [out, none_on]: [&str; 2],
    text: &Text<'_>,
) -> String {
    let what = some_of(content, tag, text);
    let what = [("what", &what as _)];
    if off == Off::All {
        return text.ctx().text_with(none_on, &what);
    }
    let out = text.ctx().text_with(out, &what);
    match off_words(content, (tag, off), text) {
        Some(off) => format!("{out}. {off}"),
        None => out,
    }
}

/// What of the logs a fire burns is `off` by the choice of `tag`; nothing for some
/// the bank doesn't hold.
pub fn fuel_off(content: &Content, (tag, off): (TagId, Off), text: &Text<'_>) -> Option<String> {
    // Off as fuel, it is still the logs there are none of.
    let log = rules::fires::basic(content).filter(|_| off == Off::All);
    off_words(content, (log.unwrap_or(tag), off), text)
}

/// That a fire has no fuel, and what the player switched off, if that is why.
pub fn fuel_words(
    content: &Content,
    (tag, off): (TagId, Option<Off>),
    key: &str,
    text: &Text<'_>,
) -> String {
    let out = text.get(key);
    match off.and_then(|off| fuel_off(content, (tag, off), text)) {
        Some(off) => format!("{out}. {off}"),
        None => out,
    }
}

/// The two choices of what the switches hold for, the one that holds lit, and what
/// each asks: `taker` alone, or all that takes `tag`. None for fuel, which is one
/// choice for the whole game.
// check-text: not a data name, text keys
fn scopes(
    sim: &Sim,
    (taker, tag): (Taker, TagId),
    text: &Text<'_>,
) -> (Vec<ButtonView>, Vec<Intent>) {
    let content = &sim.content;
    if allow::for_all(content, tag) {
        return (Vec::new(), Vec::new());
    }
    let all = allow::everywhere(content, &sim.world, tag);
    let (own, every) = match taker {
        Taker::Plot => ("allow.this.plot", "allow.all_uses"),
        Taker::Pen => ("allow.this.pen", "allow.all_uses"),
        Taker::Compost => ("allow.this.compost", "allow.all_uses"),
        Taker::Trough => ("allow.this.trough", "allow.all_uses"),
        Taker::Bow => ("allow.this.bow", "allow.all_uses"),
        Taker::Hearth => ("allow.this.hearth", "allow.all_uses"),
        Taker::Action(_) | Taker::Any => ("allow.this", "allow.all"),
    };
    let both = [(own, false), (every, true)].map(|(key, every)| {
        let button = ButtonView {
            label: text.get(key),
            enabled: true,
            lit: every == all,
        };
        let what = Allow::Everywhere(every);
        let asks = SettingCmd::Allow { taker, tag, what };
        (button, Intent::Run(Command::Setting(asks)))
    });
    both.into_iter().unzip()
}

/// The quality of all the unlocked plain units of `item`, if any is held.
pub(super) fn quality(sim: &Sim, item: ItemId) -> Option<Ql> {
    let mut all = Stack::default();
    let stacks = sim.world.bank.stacks_of(item);
    for (_, stack) in stacks.filter(|(key, s)| key.is_plain() && !s.locked) {
        all.join(stack);
    }
    (all.count > 0).then(|| all.ql())
}

/// The window that lists all of `tag` for `taker`.
pub fn view(
    sim: &Sim,
    (taker, tag): (Taker, TagId),
    close: Option<String>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ModalView {
    let content = &sim.content;
    let rule = allow::rule(content, &sim.world, taker, tag);
    let held = |item: ItemId| allow::free(&sim.world.bank, item, Pick::Best);
    let mut items = told(sim, tag);
    // What is held, then what is on by itself, the plainest first.
    items.sort_by_key(|&item| {
        let value = content.items.get(item).value;
        (held(item) == 0, !rule.at_first(item), value, item)
    });
    let asks = |what| Command::Setting(SettingCmd::Allow { taker, tag, what });
    let rows = items.iter().map(|&item| {
        let on = rule.may(item);
        let n = held(item);
        // check-text: not a data name, text keys
        let words = if n == 0 {
            text.get("allow.none_held")
        } else {
            let n = fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
            let room = text.get(if content.in_pantry(item) {
                "bench.room.pantry"
            } else {
                "bench.room.bank"
            });
            let words = [("held", &n as _), ("room", &room as _)];
            text.ctx().text_with("bench.held", &words)
        };
        AllowRow {
            icon: IconRef::new(content.items.get(item).icon.clone()),
            name: item_name(content, item, text),
            need: need::plain(sim, Want::Item(item), false, text).said(words, text),
            ql: quality(sim, item).map(|ql| (fmt.ql(ql.0), ql_band(ql.0))),
            switch: ButtonView {
                label: text.get(if on { "allow.on" } else { "allow.off" }),
                enabled: true,
                lit: on,
            },
            only: Some(ButtonView {
                label: text.get("allow.only"),
                enabled: !rule.only(item),
                lit: false,
            }),
            ..AllowRow::default()
        }
    });
    let rows = rows.collect();
    let button = |key: &str, enabled| ButtonView {
        label: text.get(key),
        enabled,
        lit: false,
    };
    let press = |what| vec![Intent::Run(asks(what))];
    let (mut buttons, mut presses) = (Vec::new(), Vec::new());
    buttons.push(button("allow.nothing", !rule.all_off()));
    presses.push(press(Allow::Nothing));
    buttons.push(button("allow.at_first", rule.chosen()));
    presses.push(press(Allow::AtFirst));
    buttons.push(ButtonView {
        lit: true,
        ..button("modal.cancel", true)
    });
    let warn = rule.all_off().then(|| {
        let what = some_of(content, tag, text);
        text.ctx().text_with("allow.none_on", &[("what", &what)])
    });
    let acts = items
        .iter()
        .map(|&item| asks(Allow::Item(item, !rule.may(item))));
    let onlys = items.iter().map(|&item| asks(Allow::Only(item)));
    let (scopes, scope_opens) = scopes(sim, (taker, tag), text);
    // check-text: not a data name, text keys
    let (before, about) = if scopes.is_empty() {
        (String::new(), text.get("allow.fuel"))
    } else {
        (text.get("allow.applies"), String::new())
    };
    ModalView {
        title: Want::Tag(tag, taker).name(content, text),
        close,
        buttons,
        scroll: ScrollView::default(),
        body: ModalBody::Allow(AllowView {
            book: Some(Entry::Kind(tag)),
            about,
            warn,
            head: before,
            scopes,
            scope_opens,
            acts: acts.collect(),
            onlys: onlys.collect(),
            rows,
            sheets: Vec::new(),
            presses,
        }),
    }
}
