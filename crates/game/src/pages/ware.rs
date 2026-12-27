//! The ware of a recipe (ticket 0691): the bowl, jar, jug or crucible it is
//! better with, as its sheet shows it. What it does and which one is used is the
//! rules' ([`rules::work::ware`]). It is never a lack: with none held it stands
//! dim, and a click leads to where it is made, as for anything a recipe takes.

use rules::content::kinds::action::ActionDef;
use rules::ids::ItemId;
use rules::state::Rarity;
use rules::units::{Chance, Ql};
use rules::work::plan::Plan;
use rules::work::ware;
use rules::{Sim, content::Content};
use serde::Serialize;

use super::need::{self, NeedView, Want};
use super::workbench::BoundView;
use super::{item_in_line, item_name};
use crate::fmt::Fmt;
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::IconRef;

/// The ware of a recipe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WareView {
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// The quality of the one it uses; none where it uses none.
    pub ql: String,
    /// That quality's band.
    pub band: u8,
    /// Whether it uses one.
    pub used: bool,
    /// How many are held and how often one breaks, or why none is used.
    pub words: String,
    /// The same in a few words.
    pub short: String,
    /// What it is and where it is had: a click goes there.
    pub need: NeedView,
}

/// How many tries it is until a ware that `breaks` this often does, on average.
fn once_in(breaks: Chance) -> u32 {
    let half = breaks.0 / 2;
    Chance::ONE.0.saturating_add(half) / breaks.0.max(1)
}

/// How many of `item` work may use.
pub fn ready(sim: &Sim, item: ItemId) -> u64 {
    let stacks = sim.world.bank.stacks_of(item);
    let ready = stacks.filter(|(key, s)| key.rarity == Rarity::Common && !s.locked);
    ready.map(|(_, s)| s.count).sum()
}

/// The ware of `def`, which `plan` uses or not.
// check-text: not a data name, text keys
pub fn of(sim: &Sim, def: &ActionDef, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> Option<WareView> {
    let item = def.ware?;
    let content = &sim.content;
    let need = need::plain(sim, Want::Item(item), false, text);
    let ready = ready(sim, item);
    let count = fmt.count(i64::try_from(ready).unwrap_or(i64::MAX));
    let held = [("held", &count as _)];
    let (words, short) = if let Some(used) = plan.ware {
        let n = once_in(used.breaks);
        let words = [("held", &count as _), ("n", &n as _)];
        (
            text.ctx().text_with("ware.held", &words),
            text.ctx().text_with("ware.held_short", &held),
        )
    } else if ready > 0 {
        // Better ones would need a stack of their own.
        (text.get("ware.no_room"), text.get("ware.unused"))
    } else if sim.world.bank.owns(item) {
        (text.get("ware.kept"), text.get("ware.unused"))
    } else if need.from.is_empty() {
        (text.get("ware.none"), text.get("ware.none_short"))
    } else {
        let from = [("page", &need.from as _)];
        (
            text.ctx().text_with("ware.none_from", &from),
            text.get("ware.none_short"),
        )
    };
    Some(WareView {
        name: item_name(content, item, text),
        icon: IconRef::new(content.items.get(item).icon.clone()),
        ql: plan.ware.map_or_default(|used| fmt.ql(used.ql.0)),
        band: plan.ware.map_or(0, |used| ql_band(used.ql.0)),
        used: plan.ware.is_some(),
        words,
        short,
        need,
    })
}

/// What the ware `plan` uses adds to the quality, by its name.
pub fn bound(content: &Content, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> Option<BoundView> {
    let used = plan.ware?;
    Some(BoundView {
        label: item_name(content, used.key.item, text),
        ql: format!("+{}", fmt.ql(used.adds.0)),
    })
}

/// What the hint of a ware says before where it is had: what the best one held
/// does, or that work is better with one. None for what isn't one.
// check-text: not a data name, text keys
pub fn hint(sim: &Sim, item: ItemId, text: &Text<'_>) -> Option<String> {
    let content = &sim.content;
    if !content.wares.contains(&item) {
        return None;
    }
    let name = item_in_line(content, item, text);
    let Some((_, ql)) = ware::pick(&sim.world.bank, item) else {
        return Some(text.ctx().text_with("ware.hint_none", &[("item", &name)]));
    };
    let tuning = &content.tuning.core.ware;
    let adds: Ql = ware::adds(tuning, ql);
    let adds = Fmt::of(text.ctx()).ql(adds.0);
    let n = once_in(ware::breaks(tuning, ql));
    let words = [("adds", &adds as _), ("n", &n as _)];
    Some(text.ctx().text_with("ware.hint", &words))
}
