//! The free tools, of rough stone or wood (ticket 0709): they get no better than they
//! came, and their sheets lead to making a better one.

use rules::content::kinds::action::{ActionKind, Req};
use rules::content::kinds::item::ItemDef;
use rules::gear::{self, Work};
use rules::refusal::Refusal;
use rules::{ItemId, Pts, Ql, Sim, improve};
use serde::Serialize;

use super::kept::OfItems;
use super::need::{self, NeedView, Want};
use super::{gear_facts, item_in_line, refusal_text};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::text::Text;

/// What to make in place of a free tool.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BetterView {
    /// The words of the link (`Make an iron sickle`).
    pub label: String,
    /// What it is: a click goes to its recipe.
    pub need: NeedView,
    /// What opens it, while it isn't open.
    pub locked: Option<String>,
}

/// Whether `a` is used for what `b` is: tools of a kind, weapons of a skill, shields.
fn alike(a: &ItemDef, b: &ItemDef) -> bool {
    match (&a.tool, &b.tool) {
        (Some(a), Some(b)) => a.kind == b.kind,
        (None, None) => a.fights_with().is_some() && a.fights_with() == b.fights_with(),
        _ => false,
    }
}

/// The first thing of its kind that is made to take the place of the free `item`;
/// `None` for what isn't free.
pub fn better(sim: &Sim, item: ItemId) -> Option<ItemId> {
    let content = &sim.content;
    if !gear::rough(content, item) {
        return None;
    }
    let own = content.items.get(item);
    let made = content.actions.iter().filter_map(|(_, def)| {
        let made = def.outputs.first()?.item;
        let fits = def.kind == ActionKind::Make
            && alike(own, content.items.get(made))
            && !gear::rough(content, made);
        let levels = def.requires.iter().filter_map(|req| match req {
            Req::Skill(_, level) => Some(*level),
            _ => None,
        });
        fits.then(|| (levels.max().unwrap_or(Pts::ZERO), made))
    });
    made.min().map(|(_, made)| made)
}

/// What the sheet of a thing offers to have a better one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// To work on it.
    Upgrade,
    /// To make this one: the free one gets no better.
    Make(ItemId),
}

thread_local! {
    /// What is offered for each item.
    static OFFERS: OfItems<Option<Offer>> = const { OfItems::new() };
}

impl Offer {
    /// What the sheet of `item` offers, wherever it is told of.
    pub fn of(sim: &Sim, item: ItemId) -> Option<Offer> {
        // The bank asks for each slot in each frame.
        OFFERS.with(|known| {
            known.get(sim, item, || {
                let upgrades = || improve::action_for(&sim.content, item).map(|_| Offer::Upgrade);
                better(sim, item).map(Offer::Make).or_else(upgrades)
            })
        })
    }

    /// The label of its button.
    pub fn label(self, text: &Text<'_>) -> String {
        // check-text: not player text, text keys
        text.get(match self {
            Offer::Upgrade => "bank.upgrade",
            Offer::Make(_) => "bank.better",
        })
    }

    /// Where the better one is made; none for an upgrade, which goes by the thing.
    pub fn way(self, sim: &Sim) -> Option<Intent> {
        match self {
            Offer::Upgrade => None,
            Offer::Make(made) => need::way(sim, Want::Item(made)),
        }
    }
}

/// What the sheet of the free `item` says of it, a line each: of what it is and what
/// that does, and that it goes no further than `best`. Nothing for what isn't free.
pub fn says(sim: &Sim, item: ItemId, best: Ql, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    if !gear::rough(&sim.content, item) {
        return Vec::new();
    }
    let line = gear_facts::metal_named(&sim.content, item, Work::All, text, fmt);
    let words = [("ql", &fmt.ql(best.0) as _)];
    let most = text.ctx().text_with("bank.no_better", &words);
    line.into_iter().chain([most]).collect()
}

/// Where a better one than the free `item` is made, in words.
pub fn better_view(sim: &Sim, item: ItemId, text: &Text<'_>) -> Option<BetterView> {
    let made = better(sim, item)?;
    let need = need::plain(sim, Want::Item(made), false, text);
    let name = item_in_line(&sim.content, made, text);
    let action = need.source.as_ref().map(|place| &place.action);
    let action = action.and_then(|id| sim.content.actions.find(id));
    let unmet = action.and_then(|(_, def)| sim.first_unmet(&def.requires));
    // check-text: not player text, text keys
    let key = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "upgrade.make_an"
    } else {
        "upgrade.make_a"
    };
    Some(BetterView {
        label: text.ctx().text_with(key, &[("item", &name)]),
        need,
        locked: unmet.map(|req| refusal_text(sim, &Refusal::Locked(req.clone()), text)),
    })
}
