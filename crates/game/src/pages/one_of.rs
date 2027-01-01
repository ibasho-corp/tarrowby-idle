//! Which material the work of an entry is done on (ticket 0769): the window a click on
//! the material opens on the sheet of such work, as "Which log" of Planks. Every one of
//! the entry has a row, by level, with what is held of it, what it makes and the level it
//! needs. One is picked, also a closed one, to read its sheet: the work that runs goes on.
//!
//! Which work shares an entry is data (`ActionDef::one_of`); which of it the list shows
//! is [`super::bench_list::shown_of`].

use rules::content::Content;
use rules::content::kinds::action::{Input, Req};
use rules::state::Pick;
use rules::units::Pts;
use rules::{ActionId, ItemId, Sim};

use super::need::{self, Want};
use super::{action_name, item_name, level_text, needs_level, running};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::overlay::{AllowRow, AllowView, LevelView, ModalBody, ModalView};
use crate::view::{ButtonView, IconRef, ScrollView};

/// The material that says which of its entry `action` is; none for work of no entry.
pub fn material(content: &Content, action: ActionId) -> Option<ItemId> {
    let def = content.actions.get(action);
    match def.inputs.first() {
        Some(Input::Item { item, .. }) if def.one_of.is_some() => Some(*item),
        _ => None,
    }
}

/// All of the entry of `action`, by level.
pub fn all(content: &Content, action: ActionId) -> Vec<ActionId> {
    let ids = content.actions.iter().map(|(id, _)| id).collect::<Vec<_>>();
    let mut all = super::bench_list::members(content, &ids, action);
    all.sort_by_key(|&a| {
        let def = content.actions.get(a);
        (needs_level(def), def.difficulty, a)
    });
    all
}

/// The window of the entry of `shown`, the one on the sheet.
// check-text: not a data name, text keys
pub fn view(
    sim: &Sim,
    shown: ActionId,
    close: Option<String>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ModalView {
    let content = &sim.content;
    let all = all(content, shown);
    let run = running(sim).map(|(action, _)| action);
    let run = run.filter(|action| all.contains(action));
    let rows = all.iter().map(|&action| {
        let item = material(content, action).unwrap_or(ItemId(0));
        row(sim, (action, item), (shown, run), text, fmt)
    });
    let rows = rows.collect();
    let entry = content.actions.get(shown).one_of.as_deref();
    let entry = entry.unwrap_or_default();
    ModalView {
        title: text.get(&format!("entry.{entry}.pick")),
        close,
        buttons: vec![ButtonView {
            label: text.get("modal.cancel"),
            enabled: true,
            lit: true,
        }],
        scroll: ScrollView::default(),
        body: ModalBody::Allow(AllowView {
            book: Some(Entry::Recipe(shown)),
            about: match run {
                Some(action) => {
                    let name = action_name(content.actions.get(action), text);
                    text.ctx().text_with("one_of.runs", &[("name", &name)])
                }
                None => text.get("one_of.about"),
            },
            sheets: all
                .iter()
                .map(|&a| content.actions.get(a).id.clone())
                .collect(),
            presses: vec![vec![Intent::Close]],
            rows,
            ..AllowView::default()
        }),
    }
}

/// The row of `action`, made of `item`, with `shown` on the sheet and `run` in work.
// check-text: not a data name, text keys
fn row(
    sim: &Sim,
    (action, item): (ActionId, ItemId),
    (shown, run): (ActionId, Option<ActionId>),
    text: &Text<'_>,
    fmt: &Fmt,
) -> AllowRow {
    let content = &sim.content;
    let def = content.actions.get(action);
    let n = rules::allow::free(&sim.world.bank, item, Pick::Best);
    let held = if n == 0 {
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
    let made = action_name(def, text).to_lowercase();
    let words = [("held", &held as _), ("made", &made as _)];
    let words = text.ctx().text_with("one_of.makes", &words);
    let want = Want::Item(item);
    let want = if n == 0 { want.lacking(sim) } else { want };
    let mut need = need::plain(sim, want, false, text);
    if need.bundled() {
        need = need.said(words, text);
    } else {
        // Where it is had is in the hint: the row has no room for both.
        need.count.clone_from(&words);
        need.full = words;
    }
    let levels = def.requires.iter().filter_map(|req| match req {
        Req::Skill(skill, level) => {
            let level = (*level).max(Pts::points(1));
            Some(level_text(sim, (*skill, level), text))
        }
        _ => None,
    });
    let open = sim.unlocked(action);
    AllowRow {
        icon: IconRef::new(content.items.get(item).icon.clone()),
        name: item_name(content, item, text),
        need,
        ql: super::allow::quality(sim, item).map(|ql| (fmt.ql(ql.0), ql_band(ql.0))),
        level: Some(LevelView {
            words: levels.collect::<Vec<_>>().join(&text.get("open.and")),
            shut: !open,
        }),
        switch: super::tool_pick::switch(action == shown, text),
        used: run == Some(action),
        bright: open,
        ..AllowRow::default()
    }
}
