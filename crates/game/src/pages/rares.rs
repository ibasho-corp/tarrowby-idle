//! What a rare thing does, in words (`docs/design/quality.md` §7): the same
//! line on the bank's sheet and on the card of a find. The numbers are the
//! rules' own (`rules::rarity`).

use std::rc::Rc;

use rules::content::Content;
use rules::content::kinds::action::{ActionKind, Input};
use rules::ids::ItemId;
use rules::rarity::gives::{self, TierGives};
use rules::rarity::{Picked, gives_rare, pass, sure};
use rules::refusal::Refusal;
use rules::state::{Activity, Rarity};
use rules::units::{Chance, Mult, Ql};
use rules::work::plan::Plan;
use rules::{ActionId, Holding, Sim};
use serde::Serialize;

use super::Place;
use super::food::share;
use super::kept::OfItems;
use crate::fmt::Fmt;
use crate::shell::state::UiState;
use crate::shell::toasts::{rarity_key, tier_of};
use crate::text::Text;
use crate::view::{IconRef, wheel};

/// The tag of what the character can sleep in.
// check-text: not player text, a tag
const BED: &str = "bed";

/// The recipes on the player's pages that rare `what` can go in, by the level
/// each needs.
pub fn recipes(sim: &Sim, what: Holding) -> Vec<ActionId> {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let pages = content.pages.iter();
    let listed = pages.flat_map(|(_, page)| super::tabs(sim, page));
    let mut takes: Vec<ActionId> = listed.flat_map(|(_, actions)| actions).collect();
    takes.retain(|&id| {
        pass::most(content, bank, content.actions.get(id), what) > 0
            && rules::kitchen::knows(content, &sim.world, id)
    });
    takes.sort_by_key(|&id| (super::needs_level(content.actions.get(id)), id));
    takes.dedup();
    takes
}

/// Whether there is any of [`recipes`] for `what`: the bank asks for each rare slot in
/// each frame, so the recipes that take the item at all are found first.
pub fn goes_in(sim: &Sim, what: Holding) -> bool {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let item = match what {
        Holding::Stack(key) => key.item,
        Holding::Instance(id) => match bank.instances.get(&id) {
            Some(held) => held.item,
            None => return false,
        },
    };
    let takes = TAKES.with(|known| known.get(sim, item, || takes(content, item).into()));
    takes.iter().any(|&id| {
        let mut pages = content.pages.iter();
        pass::most(content, bank, content.actions.get(id), what) > 0
            && pages.any(|(_, page)| super::listed(sim, page, id).is_some())
    })
}

thread_local! {
    /// The work that takes each item.
    static TAKES: OfItems<Rc<[ActionId]>> = const { OfItems::new() };
}

/// The work that takes `item`; of a sure material, that which takes what it stands for.
fn takes(content: &Content, item: ItemId) -> Vec<ActionId> {
    let tags = &content.items.get(item).tags;
    let of_it = |input: &Input| match input {
        _ if sure::is_sure(content, item) => sure::stands_for(content, item, input),
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => tags.contains(tag),
    };
    let takes = content.actions.iter();
    let takes = takes.filter(|(_, def)| def.inputs.iter().any(of_it));
    takes.map(|(id, _)| id).collect()
}

/// A kind of rare thing the recipe shown can take.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RareTray {
    /// What is chosen after a click on it.
    #[serde(skip)]
    pub next: Picked,
    /// Its icon.
    pub icon: IconRef,
    /// Its name with its tier.
    pub name: String,
    /// Its rarity: 1 rare, 2 masterwork, 3 fabled.
    pub rarity: u8,
    /// How many are chosen of how many the recipe can take (`1 / 3`).
    pub count: String,
    /// Whether any is chosen.
    pub chosen: bool,
    /// What a click on it does, in words.
    pub says: String,
}

/// The rare things held that go in the recipe shown, and what those chosen
/// do for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StrapView {
    /// The things, those chosen first, then the best.
    pub trays: Vec<RareTray>,
    /// How many more there are than the strap has room for, in words: a click
    /// shows the next ones. Empty when all show.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub more: String,
    /// The chance of each tier (`Rare 13%, Masterwork 7%`), or what a click
    /// does while nothing is chosen: it names the thing where there is one alone.
    pub odds: String,
    /// What they teach and the quality they add; empty while none is chosen.
    pub gains: String,
    /// Whether it runs with them: they can't be changed now.
    pub runs: bool,
    /// What is chosen, for the command.
    #[serde(skip)]
    pub picked: Picked,
}

/// The most trays the strap has room for.
const TRAYS: usize = 3;

/// The rare units chosen for `action`: those it runs with, else what the
/// player picked for it, as far as it is still held and fits.
pub fn picked(sim: &Sim, ui: &UiState, action: ActionId) -> Picked {
    if let Activity::Working(work) = &sim.world.activity
        && work.action == action
        && !work.rare.is_empty()
    {
        return work.rare.clone();
    }
    let def = sim.content.actions.get(action);
    let chosen = ui.bench.rare.as_ref().filter(|(id, _)| *id == def.id);
    let chosen = chosen.map_or_default(|(_, picked)| picked.clone());
    if fits(sim, action, &chosen) {
        chosen
    } else {
        Picked::new()
    }
}

/// Whether the character does `action` with just the rare units `picked`.
pub fn runs_with(sim: &Sim, action: ActionId, picked: &Picked) -> bool {
    matches!(&sim.world.activity, Activity::Working(work)
        if work.action == action && work.rare == *picked)
}

/// Whether the bank has all of `picked`, and `action` a place for it.
fn fits(sim: &Sim, action: ActionId, picked: &Picked) -> bool {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let def = content.actions.get(action);
    picked
        .iter()
        .all(|&(what, n)| free(sim, what) && n <= pass::most(content, bank, def, what))
        && pass::places(content, bank, def, picked).is_some()
}

/// Whether `what` may be used up: not locked, nor in use.
fn free(sim: &Sim, what: Holding) -> bool {
    let bank = &sim.world.bank;
    match what {
        Holding::Stack(key) => bank.stack(key).is_some_and(|s| !s.locked),
        Holding::Instance(id) => {
            let held = bank.instances.get(&id);
            held.is_some_and(|i| !i.locked) && !rules::bank_cmd::in_use(&sim.world, id)
        }
    }
}

/// The strap of `action`, whose `plan` takes `picked`: none while no rare thing
/// that goes in it is held, or while something else than material is wanting.
pub fn strap(
    sim: &Sim,
    action: ActionId,
    (plan, picked, turned): (&Plan, &Picked, usize),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<StrapView> {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let def = content.actions.get(action);
    let short = |why: &Refusal| {
        matches!(
            why,
            Refusal::NoInputs(_)
                | Refusal::NoneOf(_)
                | Refusal::NoneAllowed(..)
                | Refusal::NoFuel(..)
        )
    };
    if !plan.missing.iter().all(short) {
        return None;
    }
    let stacks = bank.stacks.iter().filter(|(key, _)| !key.is_plain());
    let stacks = stacks.map(|(key, _)| Holding::Stack(*key));
    let singles = bank.instances.rows();
    let singles = singles.filter(|(_, i, _)| i.rarity != Rarity::Common);
    let singles = singles.map(|(id, ..)| Holding::Instance(id));
    let chosen = |what| {
        let mut all = picked.iter();
        all.find(|(own, _)| *own == what).map_or(0, |(_, n)| *n)
    };
    let mut held: Vec<(Holding, u32)> = stacks
        .chain(singles)
        .map(|what| (what, pass::most(content, bank, def, what)))
        .filter(|&(what, most)| most > 0 && free(sim, what))
        .collect();
    held.sort_by_key(|&(what, _)| std::cmp::Reverse((chosen(what) > 0, pass::tier_of(bank, what))));
    let kept = held.iter().filter(|(what, _)| chosen(*what) > 0).count();
    let (held, more) = wheel::shown(held, kept, TRAYS, turned);
    let trays: Vec<RareTray> = held
        .into_iter()
        .filter_map(|(what, most)| {
            let item = pass::item_of(bank, what)?;
            let tier = pass::tier_of(bank, what);
            let name = crate::shell::finds::name(sim, item, tier, text);
            let next = next(sim, action, picked, what);
            let uses = next.iter().any(|(own, _)| *own == what);
            let key = if uses { "rare.pick" } else { "rare.pick_none" };
            let within = name.to_lowercase();
            Some(RareTray {
                says: text.ctx().text_with(key, &[("name", &within)]),
                next,
                icon: IconRef::new(content.items.get(item).icon.clone()),
                name,
                rarity: tier_of(tier),
                count: format!("{} / {most}", chosen(what)),
                chosen: chosen(what) > 0,
            })
        })
        .collect();
    if trays.is_empty() {
        return None;
    }
    let (odds, gains) = if picked.is_empty() {
        let says = match trays.as_slice() {
            [only] if more == 0 => only.says.clone(),
            _ => text.get("rare.pick_any"),
        };
        (says, String::new())
    } else {
        (odds(plan, text, fmt), gains(plan, text, fmt))
    };
    Some(StrapView {
        trays,
        more: if more == 0 {
            String::new()
        } else {
            text.ctx().text_with("list.plus", &[("n", &more)])
        },
        odds,
        gains,
        runs: !picked.is_empty() && runs_with(sim, action, picked),
        picked: picked.clone(),
    })
}

/// The chance of each tier `plan` passes on, the plainest first.
pub fn odds(plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> String {
    let tiers = (1u8..).zip(plan.rare.passes).filter(|(_, c)| c.0 > 0);
    // With a sure material one of them always comes.
    let all: u64 = plan.rare.passes.iter().map(|c| u64::from(c.0)).sum();
    let sure = all == u64::from(Chance::ONE.0);
    let each = tiers.map(|(tier, chance)| {
        let n = if sure {
            fmt.chance_of_all(chance.0)
        } else {
            fmt.chance(chance.0)
        };
        let words = [("tier", &text.get(rarity_key(tier)) as _), ("n", &n as _)];
        text.ctx().text_with("rare.odds", &words)
    });
    each.collect::<Vec<_>>().join(", ")
}

/// What the rare units of `plan` give for sure.
fn gains(plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> String {
    let time = fmt.duration_steps(plan.rare.lesson.into());
    let ql = fmt.count(i64::from(plan.rare.ql.0 / Ql::SCALE));
    text.ctx()
        .text_with("rare.gains", &[("time", &time), ("ql", &ql)])
}

/// What a click on `what` leaves of `picked`: one more unit of it, past the
/// most none. Where the others leave no room it takes their place.
fn next(sim: &Sim, action: ActionId, picked: &Picked, what: Holding) -> Picked {
    let mut next = picked.clone();
    let Some(at) = next.iter().position(|(own, _)| *own == what) else {
        next.push((what, 1));
        if fits(sim, action, &next) {
            return next;
        }
        return vec![(what, 1)];
    };
    next[at].1 += 1;
    if !fits(sim, action, &next) {
        next.remove(at);
    }
    next
}

/// Where `action` is done: its page and its tab.
pub fn place_of(sim: &Sim, action: ActionId) -> Option<Place> {
    let mut pages = sim.content.pages.iter();
    pages.find_map(|(_, page)| {
        let mut tabs = (0u8..).zip(super::tabs(sim, page));
        let (tab, _) = tabs.find(|(_, (_, actions))| actions.contains(&action))?;
        Some(Place {
            page: page.id.clone(),
            tab,
            action: sim.content.actions.get(action).id.clone(),
        })
    })
}

/// Whether some recipe that can give something rare takes `item`, or cuts it up.
fn is_material(content: &Content, item: ItemId) -> bool {
    let mut all = content.actions.iter();
    all.any(|(_, def)| {
        let takes = matches!(def.kind, ActionKind::Make | ActionKind::Butcher);
        takes && gives_rare(def) && def.uses_up(content, item)
    })
}

/// What `item` does for being of `tier`: none for a common one.
// check-text: not player text, text keys
pub fn does(sim: &Sim, item: ItemId, tier: Rarity, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let content = &sim.content;
    let g: &TierGives = gives::of(content, tier)?;
    let def = content.items.get(item);
    if sure::is_sure(content, item) {
        return Some(text.get(&format!("item.{}.about", def.id)));
    }
    let ctx = text.ctx();
    let one = |key: &str, by: Mult| ctx.text_with(key, &[("n", &share(by, fmt))]);
    let whole = |ql: Ql| (ql.0 / Ql::SCALE).to_string();
    let equip = def.equip.as_ref();
    if def.tool.is_some() {
        let (n, ql) = (share(g.tool_speed.0, fmt), whole(g.tool_ql.0));
        return Some(ctx.text_with("rare.tool", &[("n", &n), ("ql", &ql)]));
    }
    if equip.is_some_and(|e| e.weapon.is_some()) {
        return Some(one("rare.weapon", g.damage.0));
    }
    if equip.is_some_and(|e| e.shield.is_some()) {
        return Some(ctx.text_with("rare.shield", &[("n", &fmt.chance(g.block.0.0))]));
    }
    if equip.is_some_and(|e| e.armour.is_some()) {
        return Some(one("rare.armour", g.armour.0));
    }
    if def.tags.iter().any(|&t| content.tags.name(t) == BED) {
        return Some(one("rare.bed", g.rested.0));
    }
    if def.food.is_some() {
        let times = g.meal.0;
        let (n, tenth) = (
            times.0 / Mult::SCALE,
            times.0 % Mult::SCALE / (Mult::SCALE / 10),
        );
        let times = match tenth {
            0 => n.to_string(),
            tenth => format!("{n}{}{tenth}", fmt.decimal()),
        };
        let time = super::food::lasts(sim, item, tier, text, fmt);
        return Some(ctx.text_with("rare.meal", &[("times", &times), ("time", &time)]));
    }
    if def.home.as_ref().is_some_and(|h| !h.mods.is_empty()) {
        // It counts by whole tens of quality.
        let more = (g.home * 10).to_string();
        return Some(ctx.text_with("rare.home", &[("n", &more)]));
    }
    if content.wares.contains(&item) {
        return Some(ctx.text_with("rare.ware", &[("ql", &whole(g.tool_ql.0))]));
    }
    if !is_material(content, item) {
        return Some(text.get("rare.keepsake"));
    }
    let name = text.get(rarity_key(tier_of(tier))).to_lowercase();
    Some(ctx.text_with("rare.material", &[("tier", &name)]))
}
