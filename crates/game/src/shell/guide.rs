//! The guide: one small goal at a time for a player who has just begun
//! (`docs/design/progression.md` §1): "a one-line guide suggests the next
//! step until the player dismisses it. It never blocks anything."
//!
//! What has been done is read from the world, never kept beside it: a goal
//! is an amount of something made, held or won ([`Mark`]). Goals come in
//! chains; inside one the guide stands after the last goal met, so a
//! player who ran out of ore is sent for more, and one who went ahead is
//! never sent back but for what the next goal's recipe is short of. A
//! chain done is left behind for good: what is used up later is not asked
//! for again.
//!
//! A goal to make something also counts what was made since it was shown, for Auto-Sell
//! may sell it at once. One the player is sent back to, for the next recipe takes it,
//! counts only what is held, and says so when Auto-Sell sells it.
//!
//! Between two chains it tells once of the Almanac ([`BOOK`]), unless it was opened
//! before. That isn't in the world, so it is kept beside it ([`Told`]).
//!
//! A click on the note goes to the goal's page, its tab and its recipe;
//! its close mark puts the guide away for this world. That, and the chain
//! reached, are kept beside the save and not in it ([`Kept`]): they change
//! nothing in the world.

use rules::allow::Taker;
use rules::bots::Lesson;
use rules::content::Content;
use rules::content::kinds::action::{ActionKind, Input, Req};
use rules::content::kinds::shop::Give;
use rules::event::Event;
use rules::ids::{ActionId, ItemId, SkillId, TagId};
use rules::ranch::breed;
use rules::refusal::Refusal;
use rules::state::{Lot, Pick, Rarity};
use rules::trade::Goods;
use rules::units::{Mult, Pts, Ql};
use rules::work::familiarity::completions;
use rules::{Holding, Sim, bundle};
use shuyi::prelude::Ctx;
use shuyi::ui::frame::WidgetKey;
use shuyi::ui::storage::Storage;

use crate::Data;
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::pages::kitchen::{lists_recipes, shows_recipes};
use crate::pages::workbench::takes;
use crate::pages::{Place, bench_list, combat, hunt, tabs};
use crate::session::FrameOut;
use crate::skin::widget;
use crate::text::Text;
use crate::view::overlay::GuideView;
use crate::view::sidebar::RowKind;
use crate::view::{HoverRef, IconRef, Level, PageView, ShellView};

use super::intent::PageRef;
use super::state::UiState;

/// The items of the note's hits (`widget::GUIDE`).
pub mod item {
    /// The note: go to the goal's page.
    pub const GO: u32 = 0;
    /// Its close mark.
    pub const CLOSE: u32 = 1;
}

/// The ticks a goal met stays on the note before the next one: a second
/// and three quarters.
pub const DONE_TICKS: u32 = 105;

/// The ticks the note stays once it was closed, to say where it is had again:
/// ten seconds.
pub const GONE_TICKS: u32 = 600;
/// The id of the note that says so.
// check-text: not player text, an id
pub const GONE: &str = "away";

/// What a goal asks of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A vein of what the action mines was found, or its ore had before.
    Vein(&'static str, &'static str),
    /// This work begun, or done before.
    Begun(&'static str),
    /// This many attempts at an action, by its id.
    Did(&'static str, u32),
    /// This many of an item held, by its id; and the fewest the next goal
    /// can go on with, once it is reached.
    Have(&'static str, u32, u32),
    /// Enough of this item, which sells only in bundles, for one of them.
    Bundle(&'static str),
    /// Things made by this action, and at least two of the item gone again with no
    /// bundle of it left: they are sold.
    Sold(&'static str, &'static str),
    /// More bank slots than a new world's, or some bought.
    Slots,
    /// This many foes killed.
    Kills(u32),
    /// This work running now, at one of its veins too.
    Running(&'static str),
    /// A tool of this quality held.
    Tool(u32),
    /// A station of this kind stands.
    Stands(&'static str),
    /// This went in its station, now or before.
    Fired(&'static str),
    /// A pen stands on the ranch.
    Pen,
    /// A female and a male of this kind of animal, or young of any.
    Couple(&'static str),
    /// Two animals were paired.
    Paired,
    /// A page of the Almanac opened: the world doesn't know of it ([`Told`]).
    Almanac,
}

/// A goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Goal {
    /// Its id: its words are `guide.<id>` and `guide.<id>.how`.
    pub id: &'static str,
    /// The page it is done on, by its id.
    pub page: &'static str,
    /// The recipe to have picked on a workbench, by its action's id.
    pub recipe: Option<&'static str>,
    /// Its icon.
    pub icon: &'static str,
    /// What it asks.
    pub mark: Mark,
}

impl Goal {
    /// What is to be made for it, if it is a goal to make something.
    fn makes(&self, sim: &Sim) -> Option<ItemId> {
        let (Mark::Have(id, ..) | Mark::Bundle(id)) = self.mark else {
            return None;
        };
        self.recipe?;
        sim.content.items.find(id).map(|(item, _)| item)
    }

    /// Whether Auto-Sell sells some of what its recipe makes.
    fn is_sold(&self, sim: &Sim) -> bool {
        let recipe = self.recipe.and_then(|id| sim.content.actions.find(id));
        let rule = recipe.and_then(|(action, _)| sim.world.autosell.get(&action));
        rule.is_some_and(|rule| rule.below.is_some())
    }
}

/// A goal on a page of cards or a fixed page.
const fn goal(id: &'static str, page: &'static str, icon: &'static str, mark: Mark) -> Goal {
    Goal {
        id,
        page,
        recipe: None,
        icon,
        mark,
    }
}

/// A goal made on a workbench: `recipe` on `page`.
const fn craft(
    id: &'static str,
    (page, recipe): (&'static str, &'static str),
    icon: &'static str,
    mark: Mark,
) -> Goal {
    Goal {
        id,
        page,
        recipe: Some(recipe),
        icon,
        mark,
    }
}

/// The chains, in order: a first crate from the tree on; more
/// room in the bank; a first fight; the wood, the vein and the blade the
/// first levels opened; a first pass of upgrading; that work goes on while the
/// game is closed; a tool worth keeping; a first station, with what burns in it by
/// itself; a first pen, with a pair in it; and a first bundle to sell. A new one
/// goes last: worlds keep the place of the chain they are at.
// check-text: not player text, ids of goals, pages, actions and items
pub const CHAINS: [&[Goal]; 12] = [
    &[
        goal(
            "lamp",
            "woodcutting",
            "item.hatchet",
            Mark::Begun("fell_birch"),
        ),
        goal(
            "wood",
            "woodcutting",
            "item.log_birch",
            Mark::Did("fell_birch", 6),
        ),
        goal(
            "vein",
            "mining",
            "item.pickaxe",
            Mark::Vein("mine_iron", "ore_iron"),
        ),
        goal(
            "ore",
            "mining",
            "item.ore_iron",
            Mark::Have("ore_iron", 4, 1),
        ),
        craft(
            "lump",
            ("smithing", "smelt_iron"),
            "item.lump_iron",
            Mark::Have("lump_iron", 1, 1),
        ),
        craft(
            "nails",
            ("smithing", "smith_nails"),
            "item.nails",
            Mark::Have("nails", 4, 4),
        ),
        craft(
            "planks",
            ("carpentry", "saw_plank_birch"),
            "item.plank_birch",
            Mark::Have("plank_birch", 6, 6),
        ),
        craft(
            "crate",
            ("carpentry", "make_small_crate"),
            "item.small_crate",
            Mark::Have("small_crate", 1, 1),
        ),
    ],
    &[goal("slots", "shop", "page.bank", Mark::Slots)],
    &[goal("fight", "combat", "group.combat", Mark::Kills(1))],
    &[goal(
        "pine",
        "woodcutting",
        "item.log_pine",
        Mark::Have("log_pine", 6, 1),
    )],
    &[
        goal("tin", "mining", "item.ore_tin", Mark::Have("ore_tin", 4, 1)),
        craft(
            "tin_lump",
            ("smithing", "smelt_tin"),
            "item.lump_tin",
            Mark::Have("lump_tin", 1, 1),
        ),
    ],
    &[
        goal(
            "again",
            "mining",
            "item.pickaxe",
            Mark::Have("ore_iron", 5, 1),
        ),
        craft(
            "again_lump",
            ("smithing", "smelt_iron"),
            "item.lump_iron",
            Mark::Have("lump_iron", 1, 1),
        ),
        craft(
            "blade",
            ("smithing", "smith_carving_knife_blade"),
            "item.carving_knife_blade",
            Mark::Have("carving_knife_blade", 1, 1),
        ),
        craft(
            "handle",
            ("carpentry", "carve_handle"),
            "item.handle",
            Mark::Have("handle", 1, 1),
        ),
        craft(
            "knife",
            ("smithing", "assemble_carving_knife"),
            "item.carving_knife",
            Mark::Did("assemble_carving_knife", 1),
        ),
    ],
    &[craft(
        "upgrade",
        ("smithing", "improve_metal"),
        "item.file",
        Mark::Did("improve_metal", 5),
    )],
    // What can't run out: a night at the forge ends with the last lump.
    &[goal(
        "leave",
        "mining",
        "item.pickaxe",
        Mark::Running("mine_rock"),
    )],
    &[craft(
        "better",
        ("smithing", "improve_metal"),
        "item.file",
        Mark::Tool(20),
    )],
    &[
        // First, though the kiln takes them last: a chain goes on after the last
        // of its goals met, and who has mined holds plenty.
        goal(
            "shards",
            "mining",
            "item.rock_shard",
            Mark::Have("rock_shard", 24, 3),
        ),
        goal("clay", "digging", "item.clay", Mark::Have("clay", 10, 1)),
        goal("sand", "digging", "item.sand", Mark::Have("sand", 4, 1)),
        craft(
            "daub",
            ("masonry", "mix_daub"),
            "item.daub",
            Mark::Have("daub", 8, 1),
        ),
        craft(
            "kiln",
            ("masonry", "raise_kiln_1"),
            "station.kiln_1",
            Mark::Stands("kiln"),
        ),
        craft(
            "bricks",
            ("pottery", "shape_brick"),
            "item.raw_brick",
            Mark::Have("raw_brick", 8, 4),
        ),
        craft(
            "fire",
            ("pottery", "kiln_brick"),
            "item.brick",
            Mark::Fired("kiln_brick"),
        ),
    ],
    &[
        goal("pen", "ranch", "page.ranch", Mark::Pen),
        goal("couple", "ranch", "animal.hen", Mark::Couple("hen")),
        goal("pair", "ranch", "ranch.carrying", Mark::Paired),
    ],
    // One crate sells for less than a copper.
    &[
        craft(
            "crates",
            ("carpentry", "make_small_crate"),
            "item.small_crate",
            Mark::Bundle("small_crate"),
        ),
        goal(
            "sell",
            "bank",
            "coins",
            Mark::Sold("make_small_crate", "small_crate"),
        ),
    ],
];

/// The goal outside the chains, shown once between two of them: to open the Almanac.
/// Its page is one whose cards have books.
// check-text: not player text, ids of a goal, a page and an icon
pub const BOOK: Goal = goal("almanac", "woodcutting", "page.almanac", Mark::Almanac);

/// Every goal: those of the chains in order, then [`BOOK`].
pub fn goals() -> impl Iterator<Item = &'static Goal> {
    let chains = CHAINS.iter().flat_map(|chain| chain.iter());
    chains.chain(std::iter::once(&BOOK))
}

/// The place of [`BOOK`] in [`goals`].
fn book_at() -> usize {
    CHAINS.iter().map(|chain| chain.len()).sum()
}

/// The goals as the pacing bots go about them (`rules::bots`): those the content
/// has. A vein to find is part of the ore after it, and work left running at the
/// end is what a bot does anyway.
pub fn lessons(content: &Content) -> Vec<Lesson> {
    let action = |id: &str| content.actions.find(id).map(|(action, _)| action);
    let item = |id: &str| content.items.find(id).map(|(item, _)| item);
    let of = |goal: &Goal| {
        Some(match goal.mark {
            Mark::Begun(id) => Lesson::Do(action(id)?, 1),
            Mark::Did(id, n) => {
                let (action, def) = content.actions.find(id)?;
                match def.kind {
                    ActionKind::Improve => Lesson::Upgrade(action, n),
                    _ => Lesson::Do(action, n),
                }
            }
            Mark::Have(id, n, _) => Lesson::Hold(item(id)?, n.into()),
            Mark::Slots => Lesson::Slots,
            Mark::Kills(n) => Lesson::Win(n.into()),
            Mark::Tool(ql) => Lesson::Tool(Ql(ql * Ql::SCALE)),
            Mark::Stands(id) => Lesson::Build(content.projects.find(id)?.0),
            Mark::Fired(id) => Lesson::Burn(action(id)?),
            // The bots sell in bundles by themselves.
            Mark::Vein(..)
            | Mark::Running(_)
            | Mark::Pen
            | Mark::Couple(_)
            | Mark::Paired
            | Mark::Bundle(_)
            | Mark::Sold(..)
            | Mark::Almanac => return None,
        })
    };
    goals().filter_map(of).collect()
}

/// How many of `id` the world holds, stacked or not.
fn held(sim: &Sim, id: &str) -> Option<u64> {
    let (item, _) = sim.content.items.find(id)?;
    let bank = &sim.world.bank;
    let stacked: u64 = bank
        .stacks
        .iter()
        .filter(|(key, _)| key.item == item)
        .map(|(_, stack)| stack.count)
        .sum();
    let single: u64 = bank.instances.of_with(item).map(|(.., n)| n).sum();
    Some(stacked.saturating_add(single))
}

/// How many of `id` are in bundles.
fn bundled(sim: &Sim, id: &str) -> Option<u64> {
    let (item, _) = sim.content.items.find(id)?;
    let bundles = sim.world.bank.bundles.keys();
    let own = bundles.filter(|key| key.item == item);
    Some(own.map(|key| sim.world.bank.bundled(*key).1).sum())
}

/// How many of `id` are saved up by Auto-Sell, not sold yet.
fn saved_up(sim: &Sim, id: &str) -> Option<u64> {
    let (item, _) = sim.content.items.find(id)?;
    let saved = sim.world.autosell.values().flat_map(|rule| &rule.saved);
    let own = saved.filter(|(key, _)| key.item == item);
    Some(own.map(|(_, pile)| pile.count()).sum())
}

/// How many of `id` there are towards a bundle of it, and how many one takes.
fn to_bundle(sim: &Sim, id: &str) -> Option<(u64, u64)> {
    /// The quality one is thought to have where there is none yet.
    const FIRST: Ql = Ql(20 * Ql::SCALE);
    let (item, _) = sim.content.items.find(id)?;
    let bank = &sim.world.bank;
    let stacks = bank.stacks_of(item).map(|(key, _)| Holding::Stack(key));
    let singles = bank.instances.rows().filter(|(_, i, _)| i.item == item);
    let singles = singles.map(|(id, ..)| Holding::Instance(id));
    let offers = stacks
        .chain(singles)
        .filter_map(|it| bundle::offer(sim, it));
    // With enough of none, those that are nearest.
    let near = |offer: &bundle::Offer| (offer.most(), offer.loose);
    if let Some(best) = offers.max_by_key(near) {
        return Some((best.loose, best.size));
    }
    let one = Lot {
        count: 1,
        ql_sum: FIRST.0.into(),
    };
    let kind = (item, Rarity::Common);
    let size = Goods::new(&sim.content, kind, Mult::ONE, [one]).bundle();
    Some((0, size.unwrap_or(1)))
}

/// Whether bank slots were ever bought.
fn slots_bought(sim: &Sim) -> bool {
    sim.content.shops.iter().any(|(shop, def)| {
        let offers = (0u16..).zip(&def.offers);
        let mut slots = offers.filter(|(_, o)| matches!(o.give, Give::BankSlots(_)));
        slots.any(|(n, _)| sim.world.shops.count(shop, n) > 0)
    })
}

/// How much of `mark` the world has now, and how much it asks; `None` when the
/// content doesn't have what it names (a goal that can't be done).
pub fn progress(sim: &Sim, mark: Mark) -> Option<(u64, u64)> {
    let world = &sim.world;
    let did = |id: &str| {
        let (action, _) = sim.content.actions.find(id)?;
        Some(u64::from(completions(world, action)))
    };
    Some(match mark {
        Mark::Begun(action) => (u64::from(runs(sim, action) || did(action)? > 0), 1),
        Mark::Did(action, n) => (did(action)?, u64::from(n)),
        Mark::Vein(action, ore) => {
            let (id, _) = sim.content.actions.find(action)?;
            let found = world.veins.found.contains_key(&id) || did(action)? > 0;
            (u64::from(found || held(sim, ore)? > 0), 1)
        }
        Mark::Have(item, n, _) => (held(sim, item)?, u64::from(n)),
        Mark::Sold(action, item) => {
            let bundled = bundled(sim, item)?;
            let there = held(sim, item)?.saturating_add(bundled);
            let there = there.saturating_add(saved_up(sim, item)?);
            let gone = did(action)?.saturating_sub(there);
            (u64::from(gone >= 2 && bundled == 0), 1)
        }
        Mark::Bundle(item) => match to_bundle(sim, item)? {
            (_, size) if bundled(sim, item)? > 0 => (size, size),
            enough => enough,
        },
        Mark::Slots => {
            // A world from when the bank opened smaller may have bought some
            // and still have fewer than a new one.
            let more = world.bank.slots > sim.content.tuning.start.bank_slots;
            (u64::from(more || slots_bought(sim)), 1)
        }
        Mark::Kills(n) => (world.stats.kills, u64::from(n)),
        Mark::Running(action) => {
            let (face, _) = sim.content.actions.find(action)?;
            let now = crate::pages::running(sim).map(|(action, _)| action);
            let at = now.is_some_and(|now| {
                let vein = sim.content.actions.get(now).vein.as_ref();
                now == face || vein.is_some_and(|v| v.of == face)
            });
            (u64::from(at), 1)
        }
        Mark::Tool(ql) => {
            let held = world.bank.instances.rows().map(|(_, i, _)| i);
            let tools = held.filter(|i| sim.content.items.get(i.item).tool.is_some());
            let best = tools.map(|i| i.best.0 / Ql::SCALE).max();
            (best.unwrap_or(0).into(), ql.into())
        }
        Mark::Stands(station) => {
            let (station, _) = sim.content.projects.find(station)?;
            (u64::from(sim.has_station(station)), 1)
        }
        Mark::Fired(action) => {
            let (id, _) = sim.content.actions.find(action)?;
            let rooms = world.projects.rooms.values();
            let mut loads = rooms.flat_map(|r| r.loads.iter().flatten());
            let burns = loads.any(|load| load.action == id);
            (u64::from(burns || did(action)? > 0), 1)
        }
        Mark::Pen if sim.content.tuning.ranch.pens.is_empty() => return None,
        Mark::Pen => (u64::from(!world.ranch.pens.is_empty()), 1),
        Mark::Couple(kind) => {
            let (kind, _) = sim.content.species.find(kind)?;
            let animals = world.ranch.animals.values();
            let own: Vec<_> = animals.filter(|a| a.species == kind).collect();
            let of = |female: bool| u64::from(own.iter().any(|a| a.female == female));
            let bred = breed::has_paired(&sim.content, world);
            (if bred { 2 } else { of(true) + of(false) }, 2)
        }
        Mark::Paired if sim.content.species.is_empty() => return None,
        Mark::Paired => (u64::from(breed::has_paired(&sim.content, world)), 1),
        Mark::Almanac => (0, 1),
    })
}

/// The action that does `goal`, by its id: named, or the first that gives
/// what it wants.
fn work_of<'a>(sim: &'a Sim, goal: &Goal) -> Option<&'a str> {
    let named = |id: &str| sim.content.actions.find(id).map(|(_, def)| def.id.as_str());
    let gives = |item: &str| {
        let (item, _) = sim.content.items.find(item)?;
        let mut all = sim.content.actions.iter();
        let (_, def) = all.find(|(_, def)| def.gives(&sim.content).any(|i| i == item))?;
        Some(def.id.as_str())
    };
    match (goal.recipe, goal.mark) {
        (Some(recipe), _) => named(recipe),
        (None, Mark::Did(action, _) | Mark::Vein(action, _) | Mark::Running(action)) => {
            named(action)
        }
        (None, Mark::Have(item, ..)) => gives(item),
        _ => None,
    }
}

/// Whether `goal` is met, or can't be done with this content; `past` it,
/// whether there is still enough of it to go on.
fn met(sim: &Sim, goal: &Goal, past: bool) -> bool {
    match (goal.mark, progress(sim, goal.mark)) {
        (Mark::Have(_, _, least), Some((n, _))) if past => n >= u64::from(least),
        (_, Some((n, of))) => n >= of,
        (_, None) => true,
    }
}

/// Whether the content has the page and everything `goal` names.
fn doable(sim: &Sim, goal: &Goal) -> bool {
    let page = match PageRef::from_id(goal.page) {
        PageRef::Page(id) => sim.content.pages.find(&id).is_some(),
        _ => true,
    };
    page && progress(sim, goal.mark).is_some()
}

/// Where the guide stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stand {
    /// The chain.
    chain: usize,
    /// The goal, by its place in [`goals`].
    at: usize,
    /// Whether the player is sent back to it for what the next one's recipe takes.
    back: bool,
}

/// Where the guide stands in `sim`'s world as it was `kept`, `at` the goal shown before.
fn current(sim: &Sim, kept: &Kept, at: Option<usize>) -> Option<Stand> {
    let first = kept.chain;
    // cut: a count, no list.
    let mut before: usize = CHAINS.iter().take(first).map(|chain| chain.len()).sum();
    for (n, chain) in CHAINS.iter().enumerate().skip(first) {
        // Past the last one met: what a later one took is not asked again.
        let from = chain
            .iter()
            .enumerate()
            .rposition(|(i, goal)| {
                let past = at.is_some_and(|at| before + i < at);
                kept.past == Some(goal.id)
                    || doable(sim, goal) && (met(sim, goal, past) || kept.made_all(sim, goal))
            })
            .map_or(0, |i| i + 1);
        let next = chain[from..].iter().position(|goal| doable(sim, goal));
        if let Some(i) = next {
            let shown = at.and_then(|at| at.checked_sub(before));
            let to = supplied(sim, chain, from + i, shown);
            return Some(Stand {
                chain: n,
                at: before + to,
                back: to < from + i,
            });
        }
        before += chain.len();
    }
    None
}

/// The goal of `chain` to do before the one at `at`: itself, or, for a
/// player who went ahead of the guide, the one that makes what its recipe
/// is short of. Sent back to one (`shown`), the player makes all it asks for
/// before going on, and not one piece at a time.
fn supplied(sim: &Sim, chain: &[Goal], at: usize, shown: Option<usize>) -> usize {
    let recipe = chain[at].recipe.and_then(|id| sim.content.actions.find(id));
    let Some((_, recipe)) = recipe else {
        return at;
    };
    let short = |(n, goal): (usize, &Goal)| {
        let Mark::Have(id, ..) = goal.mark else {
            return false;
        };
        let begun = shown == Some(n) && !met(sim, goal, false);
        let item = sim.content.items.find(id).map(|(item, _)| item);
        let inputs = rules::projects::inputs(&sim.content, &sim.world, recipe);
        inputs.iter().any(|input| match input {
            Input::Item { item: i, count, .. } => {
                let few = held(sim, id).is_some_and(|n| n < u64::from(*count));
                Some(*i) == item && (begun || few)
            }
            Input::Tag { .. } => false,
        })
    };
    // Each step goes back in the chain, so it ends.
    match chain[..at].iter().enumerate().rposition(short) {
        Some(before) => supplied(sim, chain, before, shown),
        None => at,
    }
}

/// What the shell keeps of the guide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideUi {
    /// What outlives the screen.
    pub kept: Kept,
    /// The goal shown, by its place in [`goals`].
    pub at: Option<usize>,
    /// The ticks it has been shown for.
    pub age: u32,
    /// The goal just met, shown a moment longer.
    pub done: Option<usize>,
    /// The ticks left of the line that says where the guide went.
    pub gone: u32,
    /// Whether the player was sent back to the goal shown.
    pub back: bool,
}

impl GuideUi {
    /// Counts what `out` brought for the goal shown, sold or not.
    pub fn count(&mut self, sim: &Sim, out: &FrameOut) {
        let goal = self.at.and_then(|at| goals().nth(at));
        let Some(goal) = goal.filter(|_| !self.back) else {
            return;
        };
        let Some(item) = goal.makes(sim) else {
            return;
        };
        let live = out.events.iter().map(|event| match event {
            Event::Got { key, count, .. } if key.item == item => *count,
            Event::Made { item: own, .. } if *own == item => 1,
            _ => 0,
        });
        let away = out.away_over.iter().flat_map(|report| &report.got);
        let away = away.filter(|(key, _)| key.item == item);
        let came = live.chain(away.map(|(_, (n, _))| *n)).sum();
        if came == 0 {
            return;
        }
        // No more than it asks for, so that it isn't written for each one made.
        let of = progress(sim, goal.mark).map_or(0, |(_, of)| of);
        let made = self.kept.made_of(goal).saturating_add(came).min(of);
        self.kept.made = Some((goal.id, made));
    }

    /// The player is on `page`: any of the Almanac's meets [`BOOK`], shown or not.
    pub fn look(&mut self, page: &PageRef) {
        if *page == PageRef::Almanac {
            self.kept.book = Told::Opened;
        }
    }

    /// `ticks` pass over `sim`'s world: a goal met is shown as done, then
    /// the next one comes in.
    pub fn tick(&mut self, sim: &Sim, ticks: u32) {
        self.age = self.age.saturating_add(ticks);
        self.gone = self.gone.saturating_sub(ticks);
        if self.done.is_some() {
            if self.age < DONE_TICKS {
                return;
            }
            self.done = None;
            self.age = 0;
        }
        let book = book_at();
        let stand = current(sim, &self.kept, self.at.filter(|at| *at != book));
        // Between two chains, or past them all, the Almanac comes first.
        let chain = stand.map_or(CHAINS.len(), |stand| stand.chain);
        let over = chain != self.kept.chain;
        if self.kept.book == Told::Not && chain > 0 && (over || stand.is_none()) {
            self.kept.book = Told::Asked;
        }
        let asked = self.kept.book == Told::Asked;
        self.back = !asked && stand.is_some_and(|stand| stand.back);
        let goal = |at: Option<usize>| at.and_then(|at| goals().nth(at));
        // Met by what was made, some of which is gone: it isn't asked for again, unless the
        // next recipe takes it.
        if let Some(was) = goal(self.at)
            && self.kept.made_all(sim, was)
            && !met(sim, was, false)
        {
            self.kept.past = Some(was.id);
        }
        let now = stand.map(|stand| {
            if self.kept.chain != stand.chain {
                self.kept.past = None;
            }
            self.kept.chain = stand.chain;
            stand.at
        });
        let now = if asked { Some(book) } else { now };
        let shown = goal(now.filter(|_| !self.back)).map(|goal| goal.id);
        self.kept.made = self.kept.made.filter(|(id, _)| Some(*id) == shown);
        if stand.is_none() {
            // All done: work stopped later is not asked for again.
            self.kept.chain = CHAINS.len();
        }
        if now == self.at {
            return;
        }
        // Only the first look, or going forward from a goal still met, is
        // news; being sent back for more is not, nor the Almanac inside a chain.
        let forward = self.at.zip(now).filter(|(was, now)| {
            let met = if *now == book { over } else { now > was };
            met || *was == book
        });
        self.done = forward.map(|(was, _)| was);
        self.at = now;
        self.age = 0;
    }

    /// Closes the note: it says for a moment where the guide is had again, and
    /// a second click takes that away too.
    pub fn close(&mut self) {
        self.gone = if self.kept.away { 0 } else { GONE_TICKS };
        self.kept.away = true;
        self.age = 0;
    }

    /// Shows the guide from here on, at the goal the player has reached, or
    /// puts it away. Turned on past the first chain, it tells of the Almanac if
    /// it didn't yet.
    pub fn show(&mut self, on: bool) {
        if on && self.kept.chain > 0 && self.kept.book == Told::Not {
            self.kept.book = Told::Asked;
        }
        self.kept.away = !on;
        self.gone = 0;
        self.age = 0;
    }

    /// Whether nothing is left for it to say.
    pub fn finished(&self) -> bool {
        self.at.is_none() && self.done.is_none()
    }

    /// The line in the note's place once it was closed.
    fn away_view(&self, text: &Text<'_>) -> GuideView {
        GuideView {
            id: GONE.to_owned(),
            title: text.get("guide.away"),
            how: text.get("guide.away.how"),
            // check-text: not player text, an icon id
            icon: IconRef::new("page.settings"),
            age: self.age,
            close: text.get("modal.close"),
            ..GuideView::default()
        }
    }

    /// The page the goal shown is done on; none once it is put away.
    pub fn page(&self) -> Option<&'static str> {
        let at = self.done.or(self.at).filter(|_| !self.kept.away)?;
        Some(goals().nth(at)?.page)
    }

    /// The note, unless it was put away or there is nothing left to say.
    pub fn view(&self, sim: &Sim, text: &Text<'_>) -> Option<GuideView> {
        if self.kept.away {
            return (self.gone > 0).then(|| self.away_view(text));
        }
        let at = self.done.or(self.at)?;
        let goal = goals().nth(at)?;
        let done = self.done.is_some();
        let (n, of) = self.kept.progress(sim, goal)?;
        let n = if done { of } else { n.min(of) };
        let ctx = text.ctx();
        let short = short_of(sim, goal).filter(|_| !done);
        if let Some(short) = &short {
            return Some(self.until(sim, goal, short, text));
        }
        let counted = of > 1;
        let work = match goal.mark {
            Mark::Did(action, _) => Some(action),
            Mark::Tool(_) => goal.recipe,
            _ => None,
        };
        let elsewhere = work.is_some_and(|action| !runs(sim, action));
        // check-text: not player text, text keys
        let key = match (done, elsewhere) {
            (true, _) => "guide.done".to_owned(),
            (false, _) if self.back && goal.is_sold(sim) => "guide.sold".to_owned(),
            (false, true) if lacks(sim, goal) => "guide.lacks".to_owned(),
            (false, true) => format!("guide.{}.again", goal.id),
            (false, false) => format!("guide.{}.how", goal.id),
        };
        Some(GuideView {
            id: goal.id.to_owned(),
            title: text.get(&format!("guide.{}", goal.id)),
            how: text.get(&key),
            icon: IconRef::new(goal.icon.to_owned()),
            progress: (n, of),
            count: if counted {
                ctx.text_with("guide.count", &[("n", &n), ("of", &of)])
            } else {
                String::new()
            },
            done,
            age: self.age,
            close: text.get("modal.close"),
            target: None,
        })
    }

    /// The note of `goal`, whose recipe waits for a level: what to make
    /// until then, and how far the skill is.
    fn until(&self, sim: &Sim, goal: &Goal, short: &Short, text: &Text<'_>) -> GuideView {
        let ctx = text.ctx();
        let skill = text.get(&format!("skill.{}", sim.content.skills.get(short.skill).id));
        let have = sim.world.skill(short.skill);
        let made = &sim.content.actions.get(short.make).id;
        let words = Level::of(have).two_decimals(Fmt::of(ctx).decimal());
        let (level, action) = (short.level.whole(), text.get(&format!("action.{made}")));
        GuideView {
            id: goal.id.to_owned(),
            title: text.get(&format!("guide.{}", goal.id)),
            how: ctx.text_with(
                "guide.until",
                &[("action", &action), ("skill", &skill), ("level", &level)],
            ),
            icon: IconRef::new(goal.icon.to_owned()),
            progress: (have.0.into(), short.level.0.into()),
            count: ctx.text_with("guide.until_count", &[("have", &words), ("level", &level)]),
            done: false,
            age: self.age,
            close: text.get("modal.close"),
            target: None,
        }
    }
}

/// A goal's work that waits for a level.
struct Short {
    /// The skill, and the level it waits for.
    skill: SkillId,
    /// The level.
    level: Pts,
    /// What raises the skill meanwhile: a recipe of its tab that isn't
    /// locked. One that can start comes first, then one that makes what the
    /// goal's takes, then the one that gains the most.
    make: ActionId,
}

/// The tab of its page `goal` is done on: the one with its recipe, wherever
/// the content puts it.
fn tab_of(sim: &Sim, goal: &Goal) -> u8 {
    let recipe = goal.recipe.and_then(|id| sim.content.actions.find(id));
    let page = sim.content.pages.find(goal.page);
    let (Some((recipe, _)), Some((_, page))) = (recipe, page) else {
        return 0;
    };
    let tabs = tabs(sim, page);
    let at = tabs.iter().position(|(_, all)| all.contains(&recipe));
    at.and_then(|at| u8::try_from(at).ok()).unwrap_or(0)
}

/// What `goal`'s work waits for, when it is a level and there is
/// something to make until then.
fn short_of(sim: &Sim, goal: &Goal) -> Option<Short> {
    let missing = |id: ActionId| sim.plan(id, None).ok().map(|plan| plan.missing);
    let (recipe, wanted) = sim.content.actions.find(work_of(sim, goal)?)?;
    let needs = |why: &Refusal| match why {
        Refusal::Locked(Req::Skill(skill, level)) => Some((*skill, *level)),
        _ => None,
    };
    let (skill, level) = missing(recipe)?.iter().find_map(needs)?;
    let (_, page) = sim.content.pages.find(goal.page)?;
    let tabs = tabs(sim, page);
    let (_, all) = tabs.get(usize::from(tab_of(sim, goal)))?;
    let open = all.iter().copied().filter(|&id| {
        let own = sim.content.actions.get(id).skill == skill;
        own && missing(id).is_some_and(|m| !m.iter().any(|why| needs(why).is_some()))
    });
    let make = open.max_by_key(|&id| {
        let plan = sim.plan(id, None).ok();
        let ready = plan.as_ref().is_some_and(|p| p.missing.is_empty());
        let mut made = sim.content.actions.get(id).gives(&sim.content);
        let feeds = made.any(|item| takes(sim, wanted, item));
        let gain = plan.map(|p| p.gain_per_hour);
        (ready, feeds, gain, std::cmp::Reverse(id))
    })?;
    Some(Short { skill, level, make })
}

/// Whether a step of `goal`'s upgrading uses something of which there is none.
fn lacks(sim: &Sim, goal: &Goal) -> bool {
    let content = &sim.content;
    let action = work_of(sim, goal).and_then(|id| content.actions.find(id));
    let Some((action, _)) = action.filter(|(_, def)| def.kind == ActionKind::Improve) else {
        return false;
    };
    let by = Taker::Action(action);
    let none = |tag: &TagId| crate::pages::allow::held(sim, (by, *tag), Pick::Best) == 0;
    rules::improve::materials(content, action).iter().any(none)
}

/// Whether the action `id` is what runs.
fn runs(sim: &Sim, id: &str) -> bool {
    let now = crate::pages::running(sim).map(|(action, _)| action);
    now.is_some_and(|action| sim.content.actions.get(action).id == id)
}

/// Goes to where the goal shown is done: its page, its tab, and its recipe
/// picked, or while that is locked the one that raises its skill.
pub fn go(ui: &mut UiState, sim: &Sim) {
    if ui.guide.kept.away {
        ui.page = PageRef::Settings;
        ui.guide.gone = 0;
        return;
    }
    let Some(goal) = ui.guide.at.and_then(|at| goals().nth(at)) else {
        return;
    };
    let place = Place {
        page: goal.page.to_owned(),
        tab: tab_of(sim, goal),
        action: short_of(sim, goal).map_or_else(
            || goal.recipe.unwrap_or_default().to_owned(),
            |short| sim.content.actions.get(short.make).id.clone(),
        ),
    };
    go_to(ui, sim, &place);
}

/// Shows `place`: its page, its tab, and on a workbench its recipe picked,
/// in a list that leaves nothing out and is scrolled to it.
pub fn go_to(ui: &mut UiState, sim: &Sim, place: &Place) {
    let page = PageRef::from_id(&place.page);
    ui.page = page.clone();
    if !place.action.is_empty() || place.tab > 0 {
        ui.tabs.insert(page.clone(), place.tab);
    }
    if shows_recipes(sim, ui) {
        // The metal the player lists stays; here it is that of the recipe.
        let metal = ui.bench.metal;
        ui.bench.clear();
        ui.bench.metal = metal;
        let action = sim.content.actions.find(&place.action);
        let of = action.and_then(|(id, _)| bench_list::metal_of(&sim.content, id));
        ui.bench.listed = of.map(Some);
    } else {
        ui.bench.leave();
    }
    if place.action.is_empty() {
        return;
    }
    let action = sim.content.actions.find(&place.action);
    if let Some((id, _)) = action.filter(|(_, def)| def.upgrades.is_some()) {
        ui.upgrade.station = Some(id);
    }
    ui.aim = Some((place.action.clone(), false));
    let area = |id: &str| {
        let mut path = hunt::path(sim).into_iter();
        path.position(|area| sim.content.areas.get(area).id == id)
    };
    if page == PageRef::Homestead {
        ui.homestead.pick(&place.action);
        ui.homestead.reveal = true;
    } else if let Some(row) = area(&place.action) {
        ui.place = u16::try_from(row).ok();
    }
    let picked = &mut ui.bench.picked;
    picked.insert((page, place.tab), place.action.clone());
}

/// The first book of the page `view` shows: that of a card's picture, else the
/// title's. A page without a skill has neither.
fn first_book(view: &ShellView) -> Option<Entry> {
    let title = view.header.skill.as_ref()?.book;
    let card = match &view.page {
        PageView::Cards(cards) => cards.cards.iter().find_map(|card| card.icon.book),
        _ => None,
    };
    card.or(title)
}

/// What to click next for the goal shown, on the page `page` that `view` shows:
/// the goal's page, then its tab, then its card, its recipe or its creature;
/// none once it is under way. For the Almanac, a book, on any page with one.
pub fn target(guide: &GuideUi, sim: &Sim, page: &str, view: &ShellView) -> Option<HoverRef> {
    let (rows, body) = (&view.sidebar.rows, &view.page);
    let goal = guide
        .at
        .filter(|_| guide.done.is_none() && !guide.kept.away);
    let goal = goals().nth(goal?)?;
    let on = |widget: WidgetKey, n: usize| {
        let item = u32::try_from(n).ok()?;
        Some(HoverRef {
            widget: widget.0,
            item,
        })
    };
    if goal.mark == Mark::Almanac
        && let Some(book) = first_book(view)
    {
        return Some(HoverRef {
            widget: widget::ALMANAC.0,
            item: book.hit(0),
        });
    }
    if goal.page != page {
        let row = rows
            .iter()
            .position(|r| r.id == goal.page && r.kind != RowKind::Group);
        return on(widget::SIDEBAR, row?);
    }
    let until = short_of(sim, goal).map(|s| sim.content.actions.get(s.make).id.as_str());
    let action = until.or_else(|| work_of(sim, goal));
    let tab = tab_of(sim, goal);
    match body {
        PageView::Cards(view) => {
            let card = match action {
                Some(action) => {
                    // Ore with no open vein starts at the rock.
                    let (id, _) = sim.content.actions.find(action)?;
                    let id = crate::pages::veins::starts_at(sim, id);
                    view.cards.iter().position(|c| c.id == id.0)?
                }
                None => 0,
            };
            let idle = view.cards.get(card).is_some_and(|c| !c.active);
            idle.then(|| on(widget::CARD, card)).flatten()
        }
        PageView::Workbench(view) if view.tab != tab => on(widget::TAB, usize::from(tab)),
        PageView::Workbench(view) => {
            let action = action?;
            if let Some(d) = view.detail.as_ref().filter(|d| d.action == action) {
                // Picked, whether or not the list shows it. What it is made
                // of comes first.
                let ready = !d.active && d.button.enabled;
                return ready.then(|| on(widget::BUTTON, 0)).flatten();
            }
            let entry = |id: &str| sim.content.actions.find(id)?.1.one_of.as_ref();
            let alike = |id: &str| entry(id).is_some() && entry(id) == entry(action);
            if let Some(d) = view.detail.as_ref().filter(|d| alike(&d.action)) {
                // Another of its entry is: the way to the list of them.
                let line = d.inputs.first()?;
                return Some(HoverRef {
                    widget: widget::NEED.0,
                    item: line.need.hit,
                });
            }
            // Not picked and out of sight in a long list, there is nothing
            // to point at.
            let own = || view.recipes.iter().find(|row| alike(&row.action));
            let row = view.place(action);
            let row = usize::from(row.or_else(|| view.place(&own()?.action))?);
            let idle = !view.recipe(row)?.active;
            idle.then(|| on(widget::RECIPE, row)).flatten()
        }
        PageView::Upgrade(view) if view.tab != tab => on(widget::TAB, usize::from(tab)),
        PageView::Upgrade(view) => {
            // What a step lacks first, then Start.
            let detail = view.detail.as_ref()?;
            let steps = detail.steps.iter().filter(|s| s.missing).map(|s| &s.need);
            let mut lacks = steps.chain(&detail.foot.lack);
            if let Some(need) = lacks.find(|need| need.leads()) {
                return on(widget::NEED, usize::try_from(need.hit).ok()?);
            }
            let ready = detail.foot.button.enabled && detail.foot.progress.is_none();
            ready.then(|| on(widget::BUTTON, 0)).flatten()
        }
        PageView::Combat(view) if view.fight.is_none() && view.elsewhere.is_none() && view.able => {
            on(
                widget::CREATURE,
                usize::try_from(combat::target(0, 1)).ok()?,
            )
        }
        _ => None,
    }
}

/// Whether the guide told of the Almanac.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Told {
    /// Not yet, nor was it opened.
    #[default]
    Not,
    /// It does now: [`BOOK`] is the goal shown.
    Asked,
    /// The Almanac was opened: nothing is left to tell.
    Opened,
}

/// What the storage keeps of the guide for the world saved there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// Whether the player put it away.
    pub away: bool,
    /// The chain it reached, by its place in [`CHAINS`].
    pub chain: usize,
    /// How many were made for the goal shown, by its id, since it was.
    pub made: Option<(&'static str, u64)>,
    /// The last goal of the chain, by its id, met by what was made and is gone.
    pub past: Option<&'static str>,
    /// Whether it told of the Almanac.
    pub book: Told,
}

impl Kept {
    /// Where the storage keeps it.
    // check-text: not player text, a storage key
    const KEY: &str = "guide";
    /// What is written after the chain when it is put away.
    // check-text: not player text, a stored word
    const AWAY: &str = "away";
    /// What is written while [`BOOK`] is shown.
    // check-text: not player text, a stored word
    const ASKED: &str = "book";
    /// What is written once the Almanac was opened.
    // check-text: not player text, a stored word
    const OPENED: &str = "opened";
    /// What is written before the id of [`Kept::past`].
    // check-text: not player text, a stored mark
    const PAST: char = '>';

    /// How many were made for `goal` since it is shown.
    fn made_of(&self, goal: &Goal) -> u64 {
        let own = self.made.filter(|(id, _)| *id == goal.id);
        own.map_or(0, |(_, n)| n)
    }

    /// How much of `goal` is there or was made for it, and how much it asks.
    fn progress(&self, sim: &Sim, goal: &Goal) -> Option<(u64, u64)> {
        let (n, of) = progress(sim, goal.mark)?;
        Some((n.max(self.made_of(goal)), of))
    }

    /// Whether as many were made for `goal` as it asks for.
    fn made_all(&self, sim: &Sim, goal: &Goal) -> bool {
        let made = self.made_of(goal);
        made > 0 && progress(sim, goal.mark).is_some_and(|(_, of)| made >= of)
    }

    /// What `ctx`'s storage keeps; the start, for nothing or for what
    /// doesn't read.
    pub fn read(ctx: &Ctx<Data>) -> Kept {
        let text = ctx.storage.read(Self::KEY).ok().flatten();
        Kept::parse(&text.unwrap_or_default())
    }

    /// Where the guide of an imported world stands: as its file has it, or
    /// for a file with none put away, unless its world has done nothing yet.
    pub fn imported(session: &crate::session::Session) -> Kept {
        match session.guide() {
            "" => Kept {
                away: session.sim.world.stats.completions > 0,
                ..Kept::default()
            },
            text => Kept::parse(text),
        }
    }

    /// What `text` says; the start, for what doesn't read.
    fn parse(text: &str) -> Kept {
        let goal = |id: &str| goals().map(|goal| goal.id).find(|own| *own == id);
        let mut parts = text.split(' ');
        let chain = parts.next().and_then(|chain| chain.parse().ok());
        let mut kept = Kept {
            chain: chain.unwrap_or(0),
            ..Kept::default()
        };
        for part in parts {
            if part == Self::AWAY {
                kept.away = true;
            } else if part == Self::ASKED {
                kept.book = Told::Asked;
            } else if part == Self::OPENED {
                kept.book = Told::Opened;
            } else if let Some(id) = part.strip_prefix(Self::PAST) {
                kept.past = goal(id);
            } else if let Some((id, n)) = part.split_once(':') {
                kept.made = goal(id).zip(n.parse().ok());
            }
        }
        kept
    }

    /// Keeps it in `ctx`'s storage. A write that fails costs a goal shown
    /// again the next time, no more.
    pub fn write(self, ctx: &mut Ctx<Data>) {
        let _ = ctx.storage.write(Self::KEY, &self.text());
    }

    /// The same as text.
    pub fn text(self) -> String {
        let mut parts = vec![self.chain.to_string()];
        parts.extend(self.made.map(|(id, n)| format!("{id}:{n}")));
        parts.extend(self.past.map(|id| format!("{}{id}", Self::PAST)));
        let book = match self.book {
            Told::Not => None,
            Told::Asked => Some(Self::ASKED),
            Told::Opened => Some(Self::OPENED),
        };
        parts.extend(book.map(str::to_owned));
        parts.extend(self.away.then(|| Self::AWAY.to_owned()));
        parts.join(" ")
    }
}

/// Whether the content's pages a goal names are laid out as it says (a
/// workbench for a recipe): the game's files are checked by it.
pub fn fits(sim: &Sim, goal: &Goal) -> bool {
    let bench = match PageRef::from_id(goal.page) {
        PageRef::Page(id) => sim
            .content
            .pages
            .find(&id)
            .is_some_and(|(_, p)| lists_recipes(p)),
        _ => false,
    };
    doable(sim, goal) && goal.recipe.is_some() == bench
}

#[cfg(test)]
mod tests {
    /// One crate is not enough to sell; a bundle is, and once it is sold the guide is
    /// past it, whatever is left over.
    #[test]
    fn a_bundle_of_crates_is_made_and_sold() {
        use super::*;
        use rules::bank_cmd::BankCmd;
        use shuyi::core::TurnRules;
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let content = ctx.game.own.clone();
        let mut sim = Sim::new(content.clone(), 5);
        let (crates, sold) = (
            Mark::Bundle("small_crate"),
            Mark::Sold("make_small_crate", "small_crate"),
        );
        let met = |sim: &Sim, mark| progress(sim, mark).is_none_or(|(n, of)| n >= of);
        let Some(((item, _), (made, _))) =
            (content.items.find("small_crate")).zip(content.actions.find("make_small_crate"))
        else {
            panic!("no crate");
        };
        assert_eq!(progress(&sim, crates).map(|(n, _)| n), Some(0));
        let mut n = 0;
        while !met(&sim, crates) {
            sim.world.grant(&content, item, 1, Ql(20 * Ql::SCALE));
            n += 1;
            sim.world.familiarity.insert(made, n);
            assert!(!met(&sim, sold), "{n}");
        }
        assert!((2..20).contains(&n), "{n}");
        let one = sim.world.bank.instances.of(item).next().map(|(id, _)| id);
        let what = Holding::Instance(one.unwrap_or_else(|| panic!("none")));
        let key = bundle::key_of(&sim, what).unwrap_or_else(|| panic!("no key"));
        for (cmd, is_sold) in [
            (BankCmd::Bundle { what, count: 1 }, false),
            (BankCmd::SellBundles { key, count: 1 }, true),
        ] {
            TurnRules::apply(&mut sim, &rules::Command::Bank(cmd))
                .unwrap_or_else(|e| panic!("{e:?}"));
            assert_eq!(met(&sim, sold), is_sold);
        }
    }

    /// The kind nearest a bundle counts: a rare crate beside a dozen common ones does
    /// not make it look as if there were one (ticket 0742).
    #[test]
    fn the_crates_nearest_a_bundle_are_counted() {
        let (_, mut sim) = game();
        let Some((item, _)) = sim.content.items.find("small_crate") else {
            panic!("no crate");
        };
        let mark = Mark::Bundle("small_crate");
        let new = |rarity, ql| Instance {
            rarity,
            ..Instance::new(item, Ql(ql * Ql::SCALE))
        };
        let singles = &mut sim.world.bank.instances;
        singles.add(&new(Rarity::Common, 20), 2);
        let Some((2, size)) = progress(&sim, mark) else {
            panic!("{:?}", progress(&sim, mark));
        };
        assert!(size > 2);
        let singles = &mut sim.world.bank.instances;
        singles.add(&new(Rarity::Rare, 1), 1);
        assert_eq!(progress(&sim, mark), Some((2, size)));
    }

    use super::*;
    use crate::shell::intent;
    use rules::content::fixtures;
    use rules::state::{Instance, StackKey};
    use rules::units::Ql;

    /// The game, and a new world on its content.
    fn game() -> (Ctx<Data>, Sim) {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(ctx.game.own.clone(), 1);
        (ctx, sim)
    }

    /// Puts `n` of `id` in the bank.
    fn give(sim: &mut Sim, id: &str, n: u32) {
        let content = sim.content.clone();
        let (item, _) = content.items.find(id).unwrap_or_else(|| panic!("{id}"));
        let ql = content.tuning.combat.drop_ql.max(Ql::MIN_MADE);
        sim.world.grant(&content, item, n, ql);
    }

    /// The place of the chain that begins with `goal`.
    fn chain_of(goal: &str) -> usize {
        let at = CHAINS.iter().position(|chain| chain[0].id == goal);
        at.unwrap_or_else(|| panic!("no {goal}"))
    }

    /// The id of the goal `guide` shows in `sim`'s world.
    fn shown(guide: &mut GuideUi, sim: &Sim) -> &'static str {
        guide.done = None;
        guide.tick(sim, 1);
        guide.at.and_then(|at| goals().nth(at)).map_or("", |g| g.id)
    }

    #[test]
    fn every_goal_can_be_done_in_the_game_and_has_its_words() {
        let (ctx, sim) = game();
        let text = Text::over(&ctx, &sim.content.text);
        for goal in goals() {
            // Some goals' work is in the private files.
            if !crate::has_private_files() && !fits(&sim, goal) {
                continue;
            }
            assert!(fits(&sim, goal), "{goal:?}");
            for key in [
                format!("guide.{}", goal.id),
                format!("guide.{}.how", goal.id),
            ] {
                assert!(!text.get(&key).is_empty(), "{key}");
            }
        }
    }

    #[test]
    fn a_goal_asks_again_only_for_what_ran_out() {
        let (_, mut sim) = game();
        let mut guide = GuideUi::default();
        assert_eq!(shown(&mut guide, &sim), "lamp");
        sim.world.stats.completions = 6;
        let (fell, _) = sim.content.actions.find("fell_birch").unwrap();
        sim.world.familiarity.insert(fell, 6);
        assert_eq!(shown(&mut guide, &sim), "vein");
        let (mine, _) = sim.content.actions.find("mine_iron").unwrap();
        sim.world.veins.found.insert(mine, 1);
        assert_eq!(shown(&mut guide, &sim), "ore");
        give(&mut sim, "ore_iron", 4);
        assert_eq!(shown(&mut guide, &sim), "lump");
        // Some of it used: enough to go on with. All of it: back for more.
        let (ore, _) = sim.content.items.find("ore_iron").unwrap();
        let key = rules::state::StackKey::common(ore);
        sim.world.bank.take(key, 3);
        assert_eq!(shown(&mut guide, &sim), "lump");
        sim.world.bank.take(key, 1);
        assert_eq!(shown(&mut guide, &sim), "ore");
        // Ahead of the guide: it follows.
        give(&mut sim, "nails", 8);
        assert_eq!(shown(&mut guide, &sim), "planks");
    }

    #[test]
    fn a_player_who_saws_first_is_sent_for_the_nails() {
        let (_, mut sim) = game();
        let mut guide = GuideUi::default();
        give(&mut sim, "plank_birch", 12);
        // No nails, no lump, no ore: from the ore up.
        assert_eq!(shown(&mut guide, &sim), "ore");
        give(&mut sim, "ore_iron", 4);
        assert_eq!(shown(&mut guide, &sim), "lump");
        give(&mut sim, "lump_iron", 1);
        assert_eq!(shown(&mut guide, &sim), "nails");
        give(&mut sim, "nails", 4);
        assert_eq!(shown(&mut guide, &sim), "crate");
    }

    #[test]
    fn a_goal_whose_recipe_is_locked_says_what_to_make_until_it_opens() {
        let (ctx, mut sim) = game();
        let text = Text::of(&ctx);
        let place = |id: &str| goals().position(|g| g.id == id);
        let mut ui = UiState::on(PageRef::from_id("carpentry"));
        ui.guide.at = place("crate");
        give(&mut sim, "log_birch", 9);
        let note = ui.guide.view(&sim, &text).unwrap();
        assert!(note.how.contains("Birch planks"), "{note:?}");
        assert!(note.how.contains("Carpentry 5"), "{note:?}");
        assert!(note.progress.0 < note.progress.1);
        // Its light is on what raises the skill, then on its button.
        let aim = |ui: &UiState, sim: &Sim| {
            let page = intent::page_view(&ui.page, &text, sim, ui);
            let view = ShellView {
                page,
                ..ShellView::default()
            };
            target(&ui.guide, sim, "carpentry", &view)
        };
        go(&mut ui, &sim);
        let on = aim(&ui, &sim).unwrap();
        assert_eq!((on.widget, on.item), (widget::BUTTON.0, 0));
        // The level reached, it asks for the crate itself.
        let (skill, _) = sim.content.skills.find("carpentry").unwrap();
        sim.world.skills[usize::from(skill.0)] = Pts::points(5);
        let note = ui.guide.view(&sim, &text).unwrap();
        assert!(note.how.contains("crate"), "{note:?}");
    }

    #[test]
    fn a_card_that_is_locked_says_what_to_do_until_it_opens() {
        let (ctx, mut sim) = game();
        let text = Text::of(&ctx);
        let guide = GuideUi {
            at: goals().position(|g| g.id == "pine"),
            ..GuideUi::default()
        };
        let note = guide.view(&sim, &text).unwrap();
        assert_eq!(note.how, "Reach Woodcutting 5 first. Try: Birch tree.");
        let (skill, _) = sim.content.skills.find("woodcutting").unwrap();
        sim.world.skills[usize::from(skill.0)] = Pts::points(5);
        let note = guide.view(&sim, &text).unwrap();
        assert_eq!(note.how, "Go to Woodcutting and click the pine.");
    }

    /// Starts `id`, to go on for ever.
    fn start(sim: &mut Sim, id: &str) {
        let (action, _) = sim.content.actions.find(id).unwrap();
        let start = rules::Command::Start {
            action,
            target: None,
            until: rules::state::Until::Forever,
        };
        sim.apply_to(&start, &mut rules::event::Discard).unwrap();
    }

    #[test]
    fn work_at_the_rock_meets_its_goal_once_for_all() {
        let (_, mut sim) = game();
        let mut guide = GuideUi::default();
        guide.kept.chain = chain_of("leave");
        assert_eq!(shown(&mut guide, &sim), "leave");
        start(&mut sim, "fell_birch");
        assert_eq!(shown(&mut guide, &sim), "leave");
        start(&mut sim, "mine_rock");
        let next = shown(&mut guide, &sim);
        assert_ne!(next, "leave");
        sim.apply_to(&rules::Command::Stop, &mut rules::event::Discard)
            .unwrap();
        assert_eq!(shown(&mut guide, &sim), next, "not asked for again");
        assert_eq!(Kept::parse(&guide.kept.text()), guide.kept);
    }

    #[test]
    fn work_elsewhere_is_never_said_to_be_the_goals() {
        let (ctx, mut sim) = game();
        let text = Text::of(&ctx);
        let guide = GuideUi {
            at: goals().position(|g| g.id == "wood"),
            ..GuideUi::default()
        };
        let said = |sim: &mut Sim, id: &str| {
            start(sim, id);
            guide.view(sim, &text).unwrap().how
        };
        assert_eq!(said(&mut sim, "mine_rock"), text.get("guide.wood.again"));
        assert_eq!(said(&mut sim, "fell_birch"), text.get("guide.wood.how"));
    }

    #[test]
    fn a_chain_done_is_never_asked_for_again() {
        let (ctx, mut sim) = game();
        let mut guide = GuideUi::default();
        guide.kept.chain = chain_of("leave");
        assert_eq!(shown(&mut guide, &sim), "leave");
        give(&mut sim, "small_crate", 1);
        assert_eq!(shown(&mut guide, &sim), "leave");
        let text = Text::over(&ctx, &sim.content.text);
        assert!(guide.view(&sim, &text).is_some());
        guide.kept.away = true;
        assert!(guide.view(&sim, &text).is_none(), "put away");
    }

    #[test]
    fn a_goal_met_is_shown_done_and_then_the_next() {
        let (ctx, mut sim) = game();
        let text = Text::over(&ctx, &sim.content.text);
        let mut guide = GuideUi::default();
        guide.tick(&sim, 1);
        // Other work is not what it asks for.
        sim.world.stats.completions = 1;
        guide.tick(&sim, 1);
        assert!(!guide.view(&sim, &text).unwrap().done);
        let (fell, _) = sim.content.actions.find("fell_birch").unwrap();
        sim.world.familiarity.insert(fell, 1);
        guide.tick(&sim, 1);
        let view = guide.view(&sim, &text).unwrap();
        assert!(view.done && view.id == "lamp", "{view:?}");
        guide.tick(&sim, DONE_TICKS);
        let view = guide.view(&sim, &text).unwrap();
        assert!(!view.done && view.id == "wood", "{view:?}");
        assert_eq!(view.progress, (1, 6));
        assert!(view.count.contains('6'), "{view:?}");
    }

    #[test]
    fn what_is_kept_reads_back() {
        let (mut ctx, _) = game();
        assert_eq!(Kept::read(&ctx), Kept::default());
        for kept in [(false, 0), (true, 3), (false, 5)] {
            let kept = Kept {
                away: kept.0,
                chain: kept.1,
                ..Kept::default()
            };
            kept.write(&mut ctx);
            assert_eq!(Kept::read(&ctx), kept);
        }
        ctx.storage.write(Kept::KEY, "nonsense").unwrap();
        assert_eq!(Kept::read(&ctx), Kept::default());
        // As it was written before what is made was counted.
        assert_eq!(Kept::parse("3 away").text(), "3 away");
        let kept = Kept {
            away: true,
            chain: 0,
            made: Some(("planks", 2)),
            past: Some("nails"),
            book: Told::Not,
        };
        assert_eq!(kept.text(), "0 planks:2 >nails away");
        assert_eq!(Kept::parse(&kept.text()), kept);
        assert_eq!(Kept::parse("0 gone:2 >gone"), Kept::default());
    }

    #[test]
    fn the_almanac_is_told_of_once_between_two_chains() {
        let (ctx, mut sim) = game();
        let content = sim.content.clone();
        let text = Text::over(&ctx, &content.text);
        let mut guide = GuideUi::default();
        assert_eq!(shown(&mut guide, &sim), "lamp");
        give(&mut sim, "small_crate", 1);
        guide.tick(&sim, 1);
        let view = guide.view(&sim, &text).unwrap();
        assert!(view.done && view.id == "lamp", "{view:?}");
        guide.tick(&sim, DONE_TICKS);
        let view = guide.view(&sim, &text).unwrap();
        assert!(!view.done && view.id == "almanac", "{view:?}");
        assert!(view.count.is_empty(), "{view:?}");
        // It waits, also over a start of the game.
        assert_eq!(Kept::parse(&guide.kept.text()), guide.kept);
        let kept = guide.kept;
        guide = GuideUi::default();
        guide.kept = kept;
        assert_eq!(shown(&mut guide, &sim), "almanac");
        // Another page is not the Almanac.
        guide.look(&PageRef::Settings);
        assert_eq!(shown(&mut guide, &sim), "almanac");
        guide.look(&PageRef::Almanac);
        guide.tick(&sim, 1);
        let view = guide.view(&sim, &text).unwrap();
        assert!(view.done && view.id == "almanac", "{view:?}");
        assert_eq!(shown(&mut guide, &sim), "slots");
        // Never again: not read back, turned on again or at the next chain.
        let kept = Kept::parse(&guide.kept.text());
        assert_eq!(kept.book, Told::Opened);
        guide = GuideUi::default();
        guide.kept = kept;
        guide.show(true);
        assert_eq!(shown(&mut guide, &sim), "slots");
        sim.world.bank.slots += 1;
        assert_eq!(shown(&mut guide, &sim), "fight");
    }

    #[test]
    fn who_opened_the_almanac_is_not_told_of_it() {
        let (_, mut sim) = game();
        let mut guide = GuideUi::default();
        guide.look(&PageRef::Almanac);
        assert_eq!(shown(&mut guide, &sim), "lamp");
        give(&mut sim, "small_crate", 1);
        assert_eq!(shown(&mut guide, &sim), "slots");
    }

    #[test]
    fn who_is_further_along_is_told_of_the_almanac_at_the_next_chain() {
        let (ctx, mut sim) = game();
        let content = sim.content.clone();
        let text = Text::over(&ctx, &content.text);
        let at = |kept: &str| GuideUi {
            kept: Kept::parse(kept),
            ..GuideUi::default()
        };
        // As it was kept before it told of it.
        let mut guide = at("1");
        assert_eq!(shown(&mut guide, &sim), "slots");
        // Turned on again; nothing is said to be done.
        guide.show(false);
        guide.show(true);
        guide.tick(&sim, 1);
        assert_eq!(guide.done, None);
        assert_eq!(shown(&mut guide, &sim), "almanac");
        // In the first chain it waits.
        let mut new = at("0 away");
        new.show(true);
        assert_eq!(shown(&mut new, &sim), "lamp");
        let mut guide = at("1");
        let mut away = at("1 away");
        sim.world.bank.slots += 1;
        assert_eq!(shown(&mut guide, &sim), "almanac");
        assert_eq!(shown(&mut away, &sim), "almanac");
        assert!(away.view(&sim, &text).is_none(), "put away");
        // Past them all.
        let mut all = at(&CHAINS.len().to_string());
        assert_eq!(shown(&mut all, &sim), "almanac");
        assert!(!all.finished());
        all.look(&PageRef::Almanac);
        assert_eq!(shown(&mut all, &sim), "");
        assert!(all.finished());
    }

    #[test]
    fn the_chains_keep_their_places() {
        let first: Vec<&str> = CHAINS.iter().map(|chain| chain[0].id).collect();
        let kept = [
            "lamp", "slots", "fight", "pine", "tin", "again", "upgrade", "leave", "better",
            "shards", "pen", "crates",
        ];
        assert_eq!(first, kept);
        assert_eq!(goals().nth(book_at()), Some(&BOOK));
        assert!(CHAINS.iter().all(|chain| !chain.contains(&BOOK)));
    }

    /// Has Auto-Sell sell all that `recipe` makes, or none of it.
    fn auto_sell(sim: &mut Sim, recipe: &str, on: bool) {
        use rules::autosell::Rule;
        let (action, _) = sim.content.actions.find(recipe).unwrap();
        let below = on.then_some(Ql::MAX);
        let rule = Rule {
            below,
            ..Rule::default()
        };
        sim.world.autosell.insert(action, rule);
    }

    /// A frame in which `n` of `id` were made and sold at once.
    fn sold_at_once(guide: &mut GuideUi, sim: &Sim, id: &str, n: u64) {
        let (item, _) = sim.content.items.find(id).unwrap();
        let got = Event::Got {
            key: StackKey::common(item),
            count: n,
            ql: Ql::MIN_MADE,
        };
        let sold = Event::AutoSold {
            item,
            count: n,
            coins: rules::Coins(1),
        };
        let out = FrameOut {
            events: vec![got, sold],
            ..FrameOut::default()
        };
        guide.count(sim, &out);
    }

    #[test]
    fn goods_sold_as_they_are_made_meet_the_goal_to_make_them() {
        let (ctx, mut sim) = game();
        let content = sim.content.clone();
        let text = Text::over(&ctx, &content.text);
        let mut guide = GuideUi::default();
        // What the nails take was made, and they are next.
        give(&mut sim, "lump_iron", 1);
        assert_eq!(shown(&mut guide, &sim), "nails");
        auto_sell(&mut sim, "smith_nails", true);
        sold_at_once(&mut guide, &sim, "nails", 3);
        assert_eq!(shown(&mut guide, &sim), "nails");
        assert_eq!(guide.view(&sim, &text).unwrap().progress, (3, 4));
        // What was made counts on after the game was closed.
        let mut guide = GuideUi {
            kept: Kept::parse(&guide.kept.text()),
            ..GuideUi::default()
        };
        assert_eq!(shown(&mut guide, &sim), "nails");
        sold_at_once(&mut guide, &sim, "nails", 1);
        assert_eq!(shown(&mut guide, &sim), "planks");
        // They aren't asked for again before something takes them.
        assert_eq!(shown(&mut guide, &sim), "planks");
        sold_at_once(&mut guide, &sim, "plank_birch", 2);
        assert_eq!(guide.view(&sim, &text).unwrap().progress, (2, 6));
        // The crate takes nails, and those must be held.
        give(&mut sim, "plank_birch", 6);
        assert_eq!(shown(&mut guide, &sim), "nails");
        sold_at_once(&mut guide, &sim, "nails", 9);
        assert_eq!(shown(&mut guide, &sim), "nails");
        let note = guide.view(&sim, &text).unwrap();
        assert_eq!((note.progress, note.how), ((0, 4), text.get("guide.sold")));
        auto_sell(&mut sim, "smith_nails", false);
        let note = guide.view(&sim, &text).unwrap();
        assert_eq!(note.how, text.get("guide.nails.how"));
        give(&mut sim, "nails", 4);
        assert_eq!(shown(&mut guide, &sim), "crate");
        sold_at_once(&mut guide, &sim, "small_crate", 1);
        assert_ne!(shown(&mut guide, &sim), "crate");
        assert_eq!(guide.kept.chain, 1, "the chain is done");
    }

    #[test]
    fn what_the_next_recipe_takes_is_asked_for_though_it_was_made() {
        // Clay, daub and the kiln are in the private files.
        if !crate::has_private_files() {
            return;
        }
        let (_, mut sim) = game();
        let mut guide = GuideUi::default();
        guide.kept.chain = chain_of("shards");
        for (id, n) in [("rock_shard", 24), ("clay", 10), ("sand", 4)] {
            give(&mut sim, id, n);
        }
        assert_eq!(shown(&mut guide, &sim), "daub");
        auto_sell(&mut sim, "mix_daub", true);
        sold_at_once(&mut guide, &sim, "daub", 8);
        // The kiln is next, and is built of it.
        assert_eq!(shown(&mut guide, &sim), "daub");
        assert!(guide.back && guide.kept.made.is_none());
        give(&mut sim, "daub", 8);
        assert_eq!(shown(&mut guide, &sim), "kiln");
    }

    #[test]
    fn a_report_of_a_time_away_counts_and_what_is_dug_must_be_held() {
        let (_, mut sim) = game();
        let mut guide = GuideUi::default();
        give(&mut sim, "lump_iron", 1);
        shown(&mut guide, &sim);
        let (item, _) = sim.content.items.find("nails").unwrap();
        let mut report = rules::away::AwayReport::default();
        report.got.insert(StackKey::common(item), (7, 7));
        let out = FrameOut {
            away_over: Some(report),
            ..FrameOut::default()
        };
        guide.count(&sim, &out);
        assert_eq!(guide.kept.made, Some(("nails", 4)));
        let mut guide = GuideUi::default();
        guide.kept.chain = chain_of("pine");
        assert_eq!(shown(&mut guide, &sim), "pine");
        sold_at_once(&mut guide, &sim, "log_pine", 9);
        assert_eq!(shown(&mut guide, &sim), "pine");
    }

    #[test]
    fn crates_that_are_saved_up_arent_sold_yet() {
        let (_, mut sim) = game();
        let content = sim.content.clone();
        let (action, _) = content.actions.find("make_small_crate").unwrap();
        let (item, _) = content.items.find("small_crate").unwrap();
        auto_sell(&mut sim, "make_small_crate", true);
        let mut pile = rules::state::Pile::default();
        let one = rules::state::Instance::new(item, Ql(20 * Ql::SCALE));
        pile.singles.add(&one, 3);
        let rule = sim.world.autosell.get_mut(&action).unwrap();
        rule.saved.insert(StackKey::common(item), pile);
        sim.world.familiarity.insert(action, 3);
        let sold = Mark::Sold("make_small_crate", "small_crate");
        assert_eq!(progress(&sim, sold), Some((0, 1)));
        sim.world.autosell.get_mut(&action).unwrap().saved.clear();
        assert_eq!(progress(&sim, sold), Some((1, 1)));
    }

    #[test]
    fn slots_bought_when_the_bank_opened_smaller_count() {
        let (_, mut sim) = game();
        sim.world.bank.slots = 32;
        assert_eq!(progress(&sim, Mark::Slots), Some((0, 1)));
        let shops = sim.content.shops.iter();
        let offers =
            shops.flat_map(|(shop, def)| (0u16..).zip(&def.offers).map(move |o| (shop, o)));
        let slots = offers
            .filter(|(_, (_, o))| matches!(o.give, Give::BankSlots(_)))
            .map(|(shop, (n, _))| (shop, n))
            .next();
        let (shop, offer) = slots.unwrap_or_else(|| panic!("no slots sold"));
        sim.world.coins = rules::units::Coins(1_000_000);
        let buy = rules::shop::ShopCmd::Buy {
            shop,
            offer,
            count: 1,
        };
        sim.apply_to(&rules::Command::Shop(buy), &mut rules::event::Discard)
            .unwrap();
        assert!(sim.world.bank.slots < sim.content.tuning.start.bank_slots);
        assert_eq!(progress(&sim, Mark::Slots), Some((1, 1)));
    }

    #[test]
    fn goals_a_content_lacks_are_passed_over() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let first = current(&sim, &Kept::default(), None).and_then(|stand| goals().nth(stand.at));
        // It has none of the first chain's pages: the first goal on a page
        // every world has.
        assert_eq!(first.map(|g| g.id), Some("slots"));
    }
}
