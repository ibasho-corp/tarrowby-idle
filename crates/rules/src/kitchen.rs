//! The kitchen: finding recipes (ticket 0215, `docs/design/food-and-cooking.md`
//! §5). A recipe is an ordinary `Make` action; one the content marks `hidden`
//! is unknown until it has been cooked once, burned or not, by putting what it
//! takes together ([`KitchenCmd::Cook`]).
//!
//! [`taste`] says what the ingredients put together come to: a new dish, one
//! already known, or what to add. It is free, changes nothing and draws
//! nothing from the world's luck. Its hint leads to one recipe and stays with
//! it as the player follows it, for the recipes are in one order ([`rank`])
//! that what is in the slots doesn't change: adding what the hint names only
//! leaves other recipes out.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, Input, Need, Req};
use crate::content::kinds::page::PageDef;
use crate::content::kinds::shop::Give;
use crate::event::{Event, Sink};
use crate::gear;
use crate::ids::{ActionId, ItemId, ProjectId, SkillId, TagId, ToolKind};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Until, World};
use crate::units::Pts;
use crate::work::{self, Plan, familiarity};

/// The most ingredients put together, and the most a hidden recipe takes.
pub const SLOTS: usize = 6;
/// Why a mix can't be cooked to find something: it makes nothing new.
pub const NO_NEW_DISH: &str = "refused.no_new_dish";
/// Why a recipe isn't written down: the player can cook it.
pub const COOK_IT: &str = "refused.cook_it";
/// Why a recipe can't be started: it hasn't been found.
pub const NOT_LEARNED: &str = "refused.not_learned";

/// What ingredients are put together in: a tool, and where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Vessel {
    /// The pan or the pot, if any.
    pub tool: Option<ToolKind>,
    /// The fire, if any.
    pub station: Option<ProjectId>,
}

impl Vessel {
    /// Nothing at all: what needs neither pan nor fire.
    pub const NONE: Vessel = Vessel {
        tool: None,
        station: None,
    };

    /// What `def` is made in.
    #[must_use]
    pub fn of(def: &ActionDef) -> Vessel {
        Vessel {
            tool: def.tool.as_ref().map(|t| t.kind),
            station: def.station,
        }
    }
}

/// The content's recipes to find, worked out once ([`Content::index`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    /// Every hidden recipe.
    pub hidden: Vec<ActionId>,
    /// Every recipe of the skills that have hidden ones.
    pub recipes: Vec<ActionId>,
    /// What the hidden ones are made in, the most used first.
    pub vessels: Vec<Vessel>,
}

impl Book {
    /// The book of `content`'s actions.
    #[must_use]
    pub fn of(content: &Content) -> Book {
        let hidden = content.actions.iter().filter(|(_, d)| d.hidden);
        let hidden: Vec<ActionId> = hidden.map(|(id, _)| id).collect();
        let mut skills: BTreeSet<SkillId> = BTreeSet::new();
        let mut vessels: BTreeMap<Vessel, usize> = BTreeMap::new();
        for &id in &hidden {
            let def = content.actions.get(id);
            skills.insert(def.skill);
            *vessels.entry(Vessel::of(def)).or_default() += 1;
        }
        let recipes = content.actions.iter();
        let recipes = recipes.filter(|(_, d)| skills.contains(&d.skill));
        let mut vessels: Vec<(Reverse<usize>, Vessel)> =
            vessels.into_iter().map(|(v, n)| (Reverse(n), v)).collect();
        vessels.sort_unstable();
        Book {
            hidden,
            recipes: recipes.map(|(id, _)| id).collect(),
            vessels: vessels.into_iter().map(|(_, v)| v).collect(),
        }
    }
}

/// What the player asks of the kitchen. Each names what the ingredients are
/// put in and the ingredients: one to [`SLOTS`] different items.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KitchenCmd {
    /// Cooks one of the new dish they make: it is learned once done.
    Cook {
        /// What they are in.
        vessel: Vessel,
        /// The ingredients.
        items: Vec<ItemId>,
    },
    /// Writes down the new dish they make, whose level is still too high to
    /// cook it. Uses nothing up.
    Learn {
        /// What they are in.
        vessel: Vessel,
        /// The ingredients.
        items: Vec<ItemId>,
    },
}

/// The kitchen's part of the world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kitchen {
    /// Recipes known without having been cooked. One that has been cooked is
    /// known by its completions. Left out while empty, so a world that wrote
    /// none down hashes as before.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub learned: BTreeSet<ActionId>,
}

/// Whether the player knows `action`: it was never hidden, it has been done
/// once, or it is written down.
#[must_use]
pub fn knows(content: &Content, world: &World, action: ActionId) -> bool {
    !content.actions.get(action).hidden
        || familiarity::completions(world, action) > 0
        || world.kitchen.learned.contains(&action)
}

/// How many of `page`'s recipes the player knows, and how many it has.
#[must_use]
pub fn found(content: &Content, world: &World, page: &PageDef) -> (usize, usize) {
    let all = content.actions.iter();
    let all = all.filter(|(_, def)| page.hosts.contains(&def.skill));
    all.fold((0, 0), |(known, of), (id, _)| {
        (known + usize::from(knows(content, world, id)), of + 1)
    })
}

/// The ingredient chosen for `plan`'s dish, not known yet, that isn't there
/// any more: another of its kind isn't taken in its place.
pub(crate) fn chosen_gone(sim: &Sim, plan: &Plan) -> Option<ItemId> {
    if knows(&sim.content, &sim.world, plan.action) {
        return None;
    }
    let chosen = sim.world.settings.pins.get(&plan.action)?;
    let mut chosen = chosen.values().map(|key| key.item);
    chosen.find(|item| !plan.takes.iter().any(|take| take.item == *item))
}

/// Notes that `action`, unknown until now, has been done.
pub(crate) fn learned(world: &mut World, action: ActionId, sink: &mut dyn Sink) {
    // What it was tried with isn't what it is to be cooked with.
    world.settings.pins.remove(&action);
    sink.push(Event::Learned { action });
}

/// Whether `input` takes `item`.
fn takes(content: &Content, input: &Input, item: ItemId) -> bool {
    match input {
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => content.items.get(item).tags.contains(tag),
    }
}

/// Which of `inputs` each of `items` fills, one each and none of those in the
/// bits of `spoken`; none when they don't all find one. An item fills the
/// input that names it, which no other item can; the rest are tried every
/// way.
fn fill(
    content: &Content,
    inputs: &[Input],
    items: &[ItemId],
    spoken: u8,
) -> Option<[usize; SLOTS]> {
    if inputs.len() > SLOTS || items.len() > inputs.len() {
        return None;
    }
    let mut to = [0; SLOTS];
    let mut taken = spoken;
    let mut rest = Vec::new();
    for (n, item) in items.iter().enumerate() {
        let named = |i: &Input| matches!(i, Input::Item { item: own, .. } if own == item);
        let own = (0..inputs.len()).find(|&i| taken & (1 << i) == 0 && named(&inputs[i]));
        match own {
            Some(i) => {
                taken |= 1 << i;
                to[n] = i;
            }
            None => rest.push(n),
        }
    }
    place(content, inputs, items, &rest, taken, &mut to).then_some(to)
}

/// Finds each of the `rest` of `items` an input of its kind not yet `taken`.
fn place(
    content: &Content,
    inputs: &[Input],
    items: &[ItemId],
    rest: &[usize],
    taken: u8,
    to: &mut [usize; SLOTS],
) -> bool {
    let Some((&n, rest)) = rest.split_first() else {
        return true;
    };
    (0..inputs.len()).any(|i| {
        let free = taken & (1 << i) == 0 && takes(content, &inputs[i], items[n]);
        if !free || !place(content, inputs, items, rest, taken | (1 << i), to) {
            return false;
        }
        to[n] = i;
        true
    })
}

/// How well the player can come by something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Supply {
    /// The bank holds enough.
    Held,
    /// Work that is open, a shop or a fight gives it.
    Near,
    /// Not yet.
    #[default]
    Far,
}

/// What the player holds and can come by now, by item: what [`taste`] prefers
/// its hints by. It changes with the bank, the skills and what is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Larder {
    /// The largest stack of each item.
    most: Vec<u64>,
    /// Whether each can be come by.
    near: Vec<bool>,
    /// The level each waits for: 0 for one that can be come by, else that of
    /// the easiest work that gives it, or of what that work takes.
    later: Vec<Pts>,
}

impl Larder {
    /// The larder of `sim`'s world.
    #[must_use]
    pub fn of(sim: &Sim) -> Larder {
        let content: &Content = &sim.content;
        let bank = &sim.world.bank;
        let mut most = vec![0; content.items.len().into()];
        for (key, stack) in bank.stacks.iter().filter(|(key, _)| key.is_plain()) {
            let to: &mut u64 = &mut most[usize::from(key.item.0)];
            *to = stack.count.max(*to);
        }
        let mut near: Vec<bool> = most.iter().map(|n| *n > 0).collect();
        for (_, shop) in content.shops.iter() {
            for offer in &shop.offers {
                if let Give::Item { item, .. } = offer.give {
                    near[usize::from(item.0)] = true;
                }
            }
        }
        let areas = content.areas.iter();
        for (_, area) in areas.filter(|(_, a)| sim.first_unmet(&a.requires).is_none()) {
            for (foe, _) in &area.foes {
                let loot = content.loot.get(content.creatures.get(*foe).loot);
                for row in loot.always.iter().chain(&loot.entries) {
                    near[usize::from(row.item.0)] = true;
                }
            }
        }
        // Then what open work makes of what there is, until that is all.
        let mut tools: BTreeMap<ToolKind, bool> = BTreeMap::new();
        let open = content.actions.iter().filter(|&(id, def)| {
            let tool = def.tool.as_ref().filter(|t| t.need == Need::Required);
            let has = tool.is_none_or(|t| {
                let owned = || gear::best_tool(content, &sim.world, bank, (t.kind, None)).is_some();
                *tools.entry(t.kind).or_insert_with(owned)
            });
            has && sim.first_unmet(&def.requires).is_none()
                && def.station.is_none_or(|p| sim.has_station(p))
                && knows(content, &sim.world, id)
        });
        let mut open: Vec<&ActionDef> = open.map(|(_, def)| def).collect();
        loop {
            let before = open.len();
            open.retain(|def| {
                let ready = def.inputs.iter().all(|input| match input {
                    Input::Item { item, .. } => near[usize::from(item.0)],
                    Input::Tag { tag, .. } => {
                        let of = content.items_with_tag.get(tag);
                        of.is_some_and(|of| of.iter().any(|i| near[usize::from(i.0)]))
                    }
                });
                if ready {
                    for item in def.gives(content) {
                        near[usize::from(item.0)] = true;
                    }
                }
                !ready
            });
            if open.len() == before {
                break;
            }
        }
        // The rest waits for work, and for what that work itself waits for.
        // Every pass only lowers a level, to one of a recipe's: it ends.
        let far = |near: &bool| if *near { Pts::ZERO } else { Pts::MAX };
        let mut larder = Larder {
            later: near.iter().map(far).collect(),
            most,
            near,
        };
        let known = |id: &ActionId| knows(content, &sim.world, *id);
        let known = content.actions.iter().filter(|(id, _)| known(id));
        let known: Vec<(&ActionDef, Pts)> = known.map(|(_, d)| (d, waits(sim, d))).collect();
        let mut fell = true;
        while std::mem::take(&mut fell) {
            for &(def, own) in &known {
                let waits = def.inputs.iter().map(|i| larder.wait(content, i, &[]));
                let level = waits.fold(own, Pts::max);
                for item in def.gives(content) {
                    let least = &mut larder.later[usize::from(item.0)];
                    fell |= level < *least;
                    *least = level.min(*least);
                }
            }
        }
        larder
    }

    /// How well `count` of `item` can be come by.
    #[must_use]
    pub fn supply(&self, item: ItemId, count: u32) -> Supply {
        let at = usize::from(item.0);
        if self.most.get(at).is_some_and(|n| *n >= u64::from(count)) {
            Supply::Held
        } else if self.near.get(at).copied().unwrap_or(false) {
            Supply::Near
        } else {
            Supply::Far
        }
    }

    /// The level the player waits for before `input` can be come by, from no
    /// item of `but`: 0 when it can be now.
    fn wait(&self, content: &Content, input: &Input, but: &[ItemId]) -> Pts {
        let one = |item: ItemId| {
            let later = self.later.get(usize::from(item.0));
            later.copied().unwrap_or(Pts::MAX)
        };
        match input {
            Input::Item { item, .. } => one(*item),
            Input::Tag { tag, .. } => {
                let of = content.items_with_tag.get(tag).into_iter().flatten();
                let of = of.filter(|i| !but.contains(i));
                of.map(|i| one(*i)).min().unwrap_or(Pts::MAX)
            }
        }
    }

    /// How well `input` can be come by, from no item of `but`.
    fn input(&self, content: &Content, input: &Input, but: &[ItemId]) -> Supply {
        match input {
            Input::Item { item, count, .. } => self.supply(*item, *count),
            Input::Tag { tag, count, .. } => {
                let of = content.items_with_tag.get(tag).into_iter().flatten();
                let of = of.filter(|i| !but.contains(i));
                of.map(|i| self.supply(*i, *count))
                    .min()
                    .unwrap_or_default()
            }
        }
    }
}

/// What to add to the ingredients.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// The recipe it leads to, which the player isn't told.
    pub action: ActionId,
    /// What that one still wants.
    pub input: Input,
    /// How well the player can come by it.
    pub supply: Supply,
    /// How far off the recipe is: the level it or an ingredient waits for (0
    /// when met), and
    /// how well all it takes can be come by. Less is nearer.
    pub far: (Pts, Supply),
}

/// What ingredients put together come to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tasted {
    /// The new dish they make, one the player can cook if there is one.
    pub new: Option<ActionId>,
    /// The dish they make that the player knows.
    pub known: Option<ActionId>,
    /// What to add, while they are part of a new dish.
    pub hint: Option<Hint>,
    /// Every item that, added, still leads to a new dish.
    pub leads: BTreeSet<ItemId>,
    /// How many new dishes take all of them, in each of the content's vessels
    /// ([`Book::vessels`]).
    pub fits: Vec<usize>,
}

/// The highest level `def` needs that the player hasn't reached; 0 for none.
fn waits(sim: &Sim, def: &ActionDef) -> Pts {
    let unmet = def.requires.iter().filter(|r| !sim.met(r));
    let level = |req: &Req| match req {
        Req::Skill(_, level) => *level,
        _ => Pts::MAX,
    };
    unmet.map(level).max().unwrap_or(Pts::ZERO)
}

/// Where `def` comes among the recipes a hint may lead to: one the player can
/// cook and get everything for now, else the one the lowest level opens, its
/// own or an ingredient's; one whose every ingredient is held, else can be
/// come by; then an order of the world's own.
fn rank(sim: &Sim, larder: &Larder, def: &ActionDef) -> (Pts, Supply, u32) {
    let named = def.inputs.iter().filter_map(|input| match input {
        Input::Item { item, .. } => Some(*item),
        Input::Tag { .. } => None,
    });
    // The onion it names isn't its other vegetable too.
    let named: Vec<ItemId> = named.collect();
    let inputs = def.inputs.iter();
    let supply = inputs.map(|i| larder.input(&sim.content, i, &named)).max();
    let draw = SimRng::stream(sim.world.seed, &format!("taste:{}", def.id)).next_u32();
    let wait = def
        .inputs
        .iter()
        .map(|i| larder.wait(&sim.content, i, &named));
    let wait = wait.fold(waits(sim, def), Pts::max);
    (wait, supply.unwrap_or_default(), draw)
}

/// Among recipes the same ingredients make: the one that names the most of
/// them, then the lowest level, then the first.
fn closest(def: &ActionDef, id: ActionId) -> (Reverse<usize>, Pts, ActionId) {
    let named = def
        .inputs
        .iter()
        .filter(|i| matches!(i, Input::Item { .. }));
    (Reverse(named.count()), def.difficulty, id)
}

/// The new dish `items` make in `vessel`, one the player can cook first.
fn new_dish(sim: &Sim, vessel: Vessel, items: &[ItemId]) -> Option<ActionId> {
    let content = &sim.content;
    let hidden = content.kitchen.hidden.iter().copied();
    let made = hidden.filter(|&id| {
        let def = content.actions.get(id);
        def.inputs.len() == items.len()
            && Vessel::of(def) == vessel
            && fill(content, &def.inputs, items, 0).is_some()
            && !knows(content, &sim.world, id)
    });
    made.min_by_key(|&id| {
        let def = content.actions.get(id);
        (waits(sim, def), closest(def, id))
    })
}

/// What `items`, all different, come to in `vessel`, for a player with
/// `larder`.
#[must_use]
pub fn taste(sim: &Sim, larder: &Larder, vessel: Vessel, items: &[ItemId]) -> Tasted {
    let content: &Content = &sim.content;
    let book = &content.kitchen;
    let mut out = Tasted {
        new: new_dish(sim, vessel, items),
        fits: vec![0; book.vessels.len()],
        ..Tasted::default()
    };
    let mut best: Option<((Pts, Supply, u32), ActionId)> = None;
    let mut kinds: BTreeSet<TagId> = BTreeSet::new();
    for &id in &book.hidden {
        let def = content.actions.get(id);
        if fill(content, &def.inputs, items, 0).is_none() || knows(content, &sim.world, id) {
            continue;
        }
        let own = Vessel::of(def);
        if let Some(at) = book.vessels.iter().position(|v| *v == own) {
            out.fits[at] += 1;
        }
        if own != vessel || def.inputs.len() == items.len() {
            continue;
        }
        for (_, input) in wanted(content, def, items) {
            match input {
                Input::Item { item, .. } => out.leads.extend([*item]),
                Input::Tag { tag, .. } => kinds.extend([*tag]),
            }
        }
        if !items.is_empty() {
            let rank = rank(sim, larder, def);
            if best.is_none_or(|b| (rank, id) < b) {
                best = Some((rank, id));
            }
        }
    }
    for tag in kinds {
        let of = content.items_with_tag.get(&tag).into_iter().flatten();
        out.leads.extend(of);
    }
    out.leads.retain(|item| !items.contains(item));
    out.hint = best.and_then(|((waits, all, _), action)| {
        // What is at hand first, so that a click is all it takes.
        let wants = wanted(content, content.actions.get(action), items);
        let by_hand = wants.map(|(n, i)| (larder.input(content, i, items), n, i));
        let (supply, _, input) = by_hand.min_by_key(|&(supply, n, _)| (supply, n))?;
        Some(Hint {
            action,
            input: input.clone(),
            supply,
            far: (waits, all),
        })
    });
    if !items.is_empty() {
        let known = book.recipes.iter().copied().filter(|&id| {
            let def = content.actions.get(id);
            def.inputs.len() == items.len()
                && Vessel::of(def) == vessel
                && fill(content, &def.inputs, items, 0).is_some()
                && knows(content, &sim.world, id)
        });
        out.known = known.min_by_key(|&id| closest(content.actions.get(id), id));
    }
    out
}

/// The inputs of `def` that what is added to `items` could fill, each with
/// its place.
fn wanted<'a>(
    content: &'a Content,
    def: &'a ActionDef,
    items: &'a [ItemId],
) -> impl Iterator<Item = (usize, &'a Input)> {
    let inputs = def.inputs.iter().enumerate();
    inputs.filter(|&(n, input)| {
        let there = matches!(input, Input::Item { item, .. } if items.contains(item));
        !there && fill(content, &def.inputs, items, 1 << n).is_some()
    })
}

/// Every item that goes in a dish the player hasn't found.
#[must_use]
pub fn wanted_items(sim: &Sim) -> BTreeSet<ItemId> {
    let content = &sim.content;
    let (mut items, mut kinds) = (BTreeSet::new(), BTreeSet::new());
    let hidden = content.kitchen.hidden.iter().copied();
    for id in hidden.filter(|&id| !knows(content, &sim.world, id)) {
        for input in &content.actions.get(id).inputs {
            match input {
                Input::Item { item, .. } => items.extend([*item]),
                Input::Tag { tag, .. } => kinds.extend([*tag]),
            }
        }
    }
    let kinds = kinds
        .iter()
        .filter_map(|tag| content.items_with_tag.get(tag));
    items.extend(kinds.flatten());
    items
}

/// How many of each of `items` one attempt of `action`, which they make,
/// takes.
#[must_use]
pub fn amounts(content: &Content, action: ActionId, items: &[ItemId]) -> Vec<(ItemId, u32)> {
    let inputs = &content.actions.get(action).inputs;
    let filled = fill(content, inputs, items, 0).unwrap_or_default();
    let count = |at: usize| match inputs.get(at) {
        Some(Input::Item { count, .. } | Input::Tag { count, .. }) => *count,
        None => 0,
    };
    let each = items.iter().zip(filled);
    each.map(|(item, at)| (*item, count(at))).collect()
}

/// The new dish `items` make in `vessel`, or why there is none.
fn made(sim: &Sim, vessel: Vessel, items: &[ItemId]) -> Result<ActionId, Refusal> {
    let content = &sim.content;
    let twice = (1..items.len()).any(|n| items[n..].contains(&items[n - 1]));
    let known = |i: &ItemId| i.0 < content.items.len();
    if items.is_empty() || items.len() > SLOTS || twice || !items.iter().all(known) {
        return Err(Refusal::Unknown);
    }
    if !content.kitchen.vessels.contains(&vessel) {
        return Err(Refusal::Unknown);
    }
    if let Some(item) = items.iter().find(|i| sim.world.bank.plain(**i) == 0) {
        return Err(Refusal::NoInputs(*item));
    }
    new_dish(sim, vessel, items).ok_or(Refusal::Rule(NO_NEW_DISH))
}

/// Applies `cmd`.
pub(crate) fn apply(sim: &mut Sim, cmd: &KitchenCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match cmd {
        KitchenCmd::Cook { vessel, items } => {
            let action = made(sim, *vessel, items)?;
            pin(sim, action, items)?;
            // What it takes the place of goes on once it is learned.
            work::begin(sim, action, None, Until::Due, sink)
        }
        KitchenCmd::Learn { vessel, items } => {
            let action = made(sim, *vessel, items)?;
            if sim.unlocked(action) {
                return Err(Refusal::Rule(COOK_IT));
            }
            sim.world.kitchen.learned.insert(action);
            learned(&mut sim.world, action, sink);
            Ok(())
        }
    }
}

/// Has `action` use the `items` chosen, each the best stack of it: the trout
/// goes in and not the better salmon.
fn pin(sim: &mut Sim, action: ActionId, items: &[ItemId]) -> Result<(), Refusal> {
    let inputs = &sim.content.actions.get(action).inputs;
    let filled = fill(&sim.content, inputs, items, 0).ok_or(Refusal::Unknown)?;
    let mut pins = BTreeMap::new();
    for (&item, &at) in items.iter().zip(&filled) {
        let (Input::Item { count, min_ql, .. } | Input::Tag { count, min_ql, .. }) = inputs[at];
        let bank = &sim.world.bank;
        let best = bank.pick_item(item, u64::from(count), min_ql);
        let stack = best.ok_or(Refusal::NoInputs(item))?;
        if let Input::Tag { tag, .. } = inputs[at] {
            pins.insert(tag, stack);
        }
    }
    let all = &mut sim.world.settings.pins;
    if pins.is_empty() {
        // Never an empty entry: a save wouldn't keep it.
        all.remove(&action);
    } else {
        all.insert(action, pins);
    }
    Ok(())
}
