//! Goods a recipe makes, sold as they are made (`docs/design/economy.md` §2, ticket 0733).
//!
//! The player sets for each recipe a quality to sell below, off at first, and whether rare
//! goods stay, on at first. It judges only what that work makes, as it is made:
//!
//! ```text
//! made -> not below the mark, or rare ----------------------------> the bank
//!      -> of a locked stack, in use, or his best of what he uses -> the bank
//!      -> worth 10c or more by itself ----------------------------> sold
//!      -> worth less ------> saved up with the recipe --> sold ten or a bundle at once
//! ```
//!
//! - What is saved up is a [`Pile`] of the recipe's own, not a mark on what the bank
//!   has: a stack's units and plain copies are only counts by quality there, so a mark
//!   could pass to an older one. It takes no slot and nothing uses it up. The player may
//!   take it back; a lower mark, or none, gives back what isn't below it too, if the bank
//!   has room for it. Without room it stays, and is never sold under that mark.
//! - What sells one by one waits too while it is worth less than [`WAITS`]: a sale pays
//!   whole copper, so ten of 1.9c bring 19c together and 10c alone.
//! - Its bundles are the bank's own: the size of [`Goods::bundle`], but no fewer than
//!   [`TOGETHER`] with one in it that sells by itself, the worst first, and what
//!   [`crate::bundle`] pays.
//! - Of a kind the character uses, the best one stays: the first of it, one put to use, and
//!   one better than each he has of an item in use. Of a stack that is used the first
//!   units better by a fine band ([`crate::units::Fine`]) stay.
//! - All else is as if it was kept: skill, records, luck and what is said of it.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::bank_cmd;
use crate::bundle;
use crate::command::Holding;
use crate::content::Content;
use crate::content::kinds::action::ActionKind;
use crate::event::{Event, Sink};
use crate::ids::{ActionId, InstanceId, ItemId};
use crate::in_use::{self, InUse};
use crate::mods;
use crate::rarity::{self, How};
use crate::refusal::Refusal;
use crate::save::dto::{BankDto, CopiesDto, HeldDto, Loader, PileDto, SavePart};
use crate::sim::Sim;
use crate::state::{Bank, Instance, Lot, Pick, Pile, Rarity, StackKey, World};
use crate::trade::{self, Goods};
use crate::units::{Coins, Mult, Ql, Worth};

/// What one brings by itself, in copper, that is not worth saving up any more: what a
/// sale of one alone loses is less than a tenth of it.
const WAITS: u64 = 10;
/// How many that sell by themselves are sold at once, when they are saved up.
const TOGETHER: u64 = 10;

/// What the player says of a recipe's goods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoSell {
    /// Sells those below this quality, or with `None` keeps them all, and gives back
    /// what is saved up and isn't below it, if there is room for all of that.
    Below(Option<Ql>),
    /// Keeps the rare ones, or sells them as the others.
    KeepRare(bool),
    /// Puts what is saved up in the bank; refused without room for all of it.
    TakeBack,
}

/// What holds for one recipe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// Goods below this quality are sold; none are without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<Ql>,
    /// Whether rare ones are too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sell_rare: bool,
    /// What waits until there is enough of it for a sale, whose size it has: 0 where no
    /// number makes one, and where some of it isn't below the mark.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub saved: BTreeMap<StackKey, Pile>,
}

impl Rule {
    /// Saves up `pile` too, with what there is of `key`; [`Rule::settle`] comes after.
    fn join(&mut self, key: StackKey, pile: Pile) {
        match self.saved.entry(key) {
            Entry::Vacant(none) => {
                none.insert(pile);
            }
            Entry::Occupied(own) => own.into_mut().join(pile),
        }
    }

    /// Sets how many of each pile a sale takes, by the mark as it is now.
    fn settle(&mut self, content: &Content) {
        for (key, pile) in &mut self.saved {
            size_up(content, (key.item, key.rarity), pile, self.below);
        }
    }

    /// What is saved up and not below the mark: all of it without one.
    fn over(&self) -> BTreeMap<StackKey, Pile> {
        let below = self.below.unwrap_or(Ql::ZERO);
        let all = self.saved.iter();
        let all = all.map(|(key, pile)| (*key, pile.clone().split_from(below)));
        all.filter(|(_, pile)| pile.count() > 0).collect()
    }

    /// Takes in the rule of another recipe that is this one now: what both saved up, and
    /// of what the player said the one that sells less.
    fn merge(&mut self, content: &Content, other: Rule) {
        // None sells nothing, so it is the lowest mark.
        self.below = self.below.min(other.below);
        self.sell_rare &= other.sell_rare;
        for (key, pile) in other.saved {
            self.join(key, pile);
        }
        self.settle(content);
    }
}

/// The recipes the player said something of.
pub type Rules = BTreeMap<ActionId, Rule>;

/// Whether `item` can be sold for coins.
fn pays(content: &Content, item: ItemId) -> bool {
    bank_cmd::sold(content, item) && content.items.get(item).value > Worth(0)
}

/// Whether the goods of `action` can be sold as they are made: it makes something of
/// materials, and that is worth coins.
#[must_use]
pub fn can(content: &Content, action: ActionId) -> bool {
    let def = content.actions.get(action);
    matches!(def.kind, ActionKind::Make | ActionKind::Burn)
        && !def.inputs.is_empty()
        && def.project.is_none()
        && content.road_of(action).is_none()
        && def.outputs.iter().any(|out| pays(content, out.item))
}

/// Applies what the player says of `action`.
pub(crate) fn apply(
    sim: &mut Sim,
    action: ActionId,
    what: AutoSell,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    if action.0 >= sim.content.actions.len() || !can(&sim.content, action) {
        return Err(Refusal::Unknown);
    }
    let content = Arc::clone(&sim.content);
    let room = room_back(&content, &sim.world, action);
    let rule = sim.world.autosell.entry(action).or_default();
    let mut back = BTreeMap::new();
    match what {
        AutoSell::Below(below) => {
            rule.below = below
                .filter(|&ql| ql > Ql::ZERO)
                .map(|ql| ql.clamp(Ql::MIN_MADE, Ql::MAX));
            let over = rule.over();
            if room_for(&content, &sim.world.bank, &over) {
                let below = rule.below.unwrap_or(Ql::ZERO);
                for pile in rule.saved.values_mut() {
                    drop(pile.split_from(below));
                }
                rule.saved.retain(|_, pile| pile.count() > 0);
                back = over;
            }
            rule.settle(&content);
        }
        AutoSell::KeepRare(on) => rule.sell_rare = !on,
        AutoSell::TakeBack if !room => return Err(Refusal::BankFull),
        AutoSell::TakeBack => back = std::mem::take(&mut rule.saved),
    }
    if *rule == Rule::default() {
        sim.world.autosell.remove(&action);
    }
    for (key, pile) in back {
        give_back(&mut sim.world, key, pile);
    }
    // What waited over the mark can be enough for a sale under a higher one.
    let rule = sim.world.autosell.get(&action);
    let enough = rule.into_iter().flat_map(|rule| {
        let goes = |key: &StackKey| rule.sell_rare || key.rarity == Rarity::Common;
        let full = rule.saved.iter().filter(|(_, pile)| pile.bundles() > 0);
        full.map(|(key, _)| *key).filter(move |key| goes(key))
    });
    for key in enough.collect::<Vec<_>>() {
        sell_saved(sim, action, key, sink);
    }
    Ok(())
}

/// Whether the bank has room for all that `action` has saved up. Single things take none.
#[must_use]
pub fn room_back(content: &Content, world: &World, action: ActionId) -> bool {
    let rule = world.autosell.get(&action);
    rule.is_none_or(|rule| room_for(content, &world.bank, &rule.saved))
}

/// Whether `bank` has room for all of `saved`.
fn room_for(content: &Content, bank: &Bank, saved: &BTreeMap<StackKey, Pile>) -> bool {
    let new: BTreeSet<StackKey> = saved
        .iter()
        .flat_map(|(key, pile)| {
            let tier = |units: Lot| bank.tier_of(key.item, units.ql());
            let lots = lots(pile).into_iter();
            lots.map(tier).map(|tier| StackKey { tier, ..*key })
        })
        .filter(|key| !bank.stacks.contains_key(key) && !bank.bundles.contains_key(key))
        .collect();
    bank.has_slots(content, new.len() as u64)
}

/// The units of `pile` that stack, by fine band; the best one known by itself.
fn lots(pile: &Pile) -> Vec<Lot> {
    pile.units.first(u64::MAX, Pick::Worst, |_| true)
}

/// Puts `pile` in the bank, room or not: it is the player's.
pub(crate) fn give_back(world: &mut World, key: StackKey, pile: Pile) {
    for units in lots(&pile) {
        let tier = world.bank.tier_of(key.item, units.ql());
        world.bank.put_lot(StackKey { tier, ..key }, units);
    }
    world.bank.instances.append(pile.singles);
}

/// Whether the player wants one of `kind` of quality `ql` sold when `action` makes it.
fn marked(
    content: &Content,
    world: &World,
    action: ActionId,
    kind: (ItemId, Rarity),
    ql: Ql,
) -> bool {
    world.autosell.get(&action).is_some_and(|rule| {
        rule.below.is_some_and(|below| ql < below)
            && (rule.sell_rare || kind.1 == Rarity::Common)
            && pays(content, kind.0)
    })
}

/// Whether the character uses `item` for nothing. Asked for each unit made, so what each
/// item is for is not worked out anew (`content.uses`).
fn unused(content: &Content, item: ItemId) -> bool {
    content.uses.roles[usize::from(item.0)].is_empty()
}

/// Whether nothing that `action` makes of `item` up to quality `most` needs a slot of the
/// bank: all is sold. Of what is used the first ones stay.
#[must_use]
pub fn sells_all(
    content: &Content,
    world: &World,
    action: ActionId,
    item: ItemId,
    most: Ql,
) -> bool {
    marked(content, world, action, (item, Rarity::Common), most) && unused(content, item)
}

/// Whether units of `kind` that stack, of quality `ql`, are sold as `action` makes them.
pub(crate) fn sells(
    content: &Content,
    world: &World,
    action: ActionId,
    kind: (ItemId, Rarity),
    ql: Ql,
) -> bool {
    if !marked(content, world, action, kind, ql) {
        return false;
    }
    let bank = &world.bank;
    let key = StackKey {
        item: kind.0,
        rarity: kind.1,
        tier: bank.tier_of(kind.0, ql),
    };
    if bank.stack(key).is_some_and(|stack| stack.locked) {
        return false;
    }
    unused(content, kind.0)
        || bank.stacks_of(kind.0).any(|(key, stack)| {
            let known = bank.best_known.contains(&kind.0);
            let best = stack.best();
            key.rarity >= kind.1
                && stack.count > 0
                && (best >= ql || !known && best.fine() == ql.fine())
        })
}

/// Whether a rare unit of quality `ql` is sold as `action` makes it. Of a single thing
/// [`things`] judges.
pub(crate) fn sells_rare(
    content: &Content,
    world: &World,
    action: ActionId,
    (item, tier, ql): (ItemId, Rarity, Ql),
) -> bool {
    content.items.get(item).stack && sells(content, world, action, (item, tier), ql)
}

/// Tells of a rare unit found as [`rarity::add`] does, and leaves the bank as it was: what
/// it had never goes in its place.
pub(crate) fn rare(
    content: &Content,
    world: &mut World,
    (item, rarity, ql): (ItemId, Rarity, Ql),
    how: How,
    sink: &mut dyn Sink,
) {
    let tier = world.bank.tier_of(item, ql);
    let key = StackKey { item, rarity, tier };
    let had = world.bank.stacks.remove(&key);
    rarity::add(content, world, (item, rarity, ql), how, sink);
    world.bank.stacks.remove(&key);
    world.bank.stacks.extend(had.map(|had| (key, had)));
}

/// Whether the new single thing `id` stays, though it is below the mark: it is used, or
/// the player uses its item and has none as good.
fn stays(sim: &Sim, id: InstanceId, new: &Instance) -> bool {
    let (content, world) = (&*sim.content, &sim.world);
    if bank_cmd::in_use(world, id) {
        return true;
    }
    if unused(content, new.item) {
        return false;
    }
    if in_use::has_as_good(content, world, id, new) {
        return false;
    }
    let used = InUse::of(sim);
    let mut all = world.bank.instances.of_with(new.item);
    all.any(|(id, ..)| used.uses(Holding::Instance(id)))
}

/// Sells or saves up the single things `action` just made, those with the numbers from
/// `first` on, that are to be sold.
pub(crate) fn things(sim: &mut Sim, action: ActionId, first: u32, sink: &mut dyn Sink) {
    if !sim.world.autosell.contains_key(&action) {
        return;
    }
    let content = Arc::clone(&sim.content);
    let mut gone: BTreeMap<(ItemId, Rarity), Vec<Good>> = BTreeMap::new();
    for id in (first..sim.world.next_instance).map(InstanceId) {
        let Some(new) = sim.world.bank.instances.get(&id) else {
            continue;
        };
        let kind = (new.item, new.rarity);
        let mut makes = content.actions.get(action).outputs.iter();
        if !makes.any(|out| out.item == kind.0)
            || !marked(&content, &sim.world, action, kind, new.ql)
            || stays(sim, id, new)
        {
            continue;
        }
        if let Some(new) = sim.world.bank.instances.remove(&id) {
            let good = (Lot::of(1, new.ql), Some(new));
            gone.entry(kind).or_default().push(good);
        }
    }
    for (kind, goods) in gone {
        sell(sim, action, kind, goods, sink);
    }
}

/// Sells or saves up `lots` of `kind`, which stacks: `action` just made them, and the bank
/// doesn't have them.
pub(crate) fn units(
    sim: &mut Sim,
    action: ActionId,
    kind: (ItemId, Rarity),
    lots: Vec<Lot>,
    sink: &mut dyn Sink,
) {
    let goods = lots.into_iter().map(|lot| (lot, None)).collect();
    sell(sim, action, kind, goods, sink);
}

/// Units of one quality, or a single thing.
type Good = (Lot, Option<Instance>);

/// What one of `kind` of quality `ql` brings by itself, in copper. No bonus to prices
/// counts, as for [`trade::cheap`].
fn alone(content: &Content, kind: (ItemId, Rarity), ql: Ql) -> u64 {
    let one = [Lot::of(1, ql)];
    Goods::new(content, kind, Mult::ONE, one).pays().0
}

/// Sells those of `goods` that bring [`WAITS`] each or more, together, and saves the others
/// up; sells what is saved up as far as there is enough.
fn sell(
    sim: &mut Sim,
    action: ActionId,
    kind: (ItemId, Rarity),
    goods: Vec<Good>,
    sink: &mut dyn Sink,
) {
    let content = Arc::clone(&sim.content);
    let (cheap, dear): (Vec<Good>, Vec<Good>) = goods
        .into_iter()
        .partition(|(lot, _)| alone(&content, kind, lot.ql()) < WAITS);
    if !dear.is_empty() {
        let better = mods::prices(&content, &sim.world);
        let dear = dear.into_iter().map(|(lot, _)| lot);
        let dear = Goods::new(&content, kind, better, dear);
        paid(sim, (kind.0, dear.count(), dear.pays()), sink);
    }
    if cheap.is_empty() {
        return;
    }
    let key = StackKey {
        rarity: kind.1,
        ..StackKey::common(kind.0)
    };
    let rule = sim.world.autosell.entry(action).or_default();
    let own = rule.saved.entry(key).or_default();
    for (lot, thing) in cheap {
        match thing {
            Some(thing) => own.singles.add(&thing, 1),
            None => own.put(lot),
        }
    }
    sell_saved(sim, action, key, sink);
}

/// Sells what `action` has saved up of `key` as far as there is enough of it below the
/// mark. The rest, saved up under a higher one when the bank had no room to take it back,
/// stays.
fn sell_saved(sim: &mut Sim, action: ActionId, key: StackKey, sink: &mut dyn Sink) {
    let (content, kind) = (Arc::clone(&sim.content), (key.item, key.rarity));
    let Some(rule) = sim.world.autosell.get_mut(&action) else {
        return;
    };
    let below = rule.below;
    let Some(own) = rule.saved.get_mut(&key) else {
        return;
    };
    let over = own.split_from(below.unwrap_or(Ql::ZERO));
    let mut sales = Vec::new();
    // Those that are left are the best, of which fewer may be enough.
    loop {
        measure(&content, kind, own);
        let bundles = own.bundles();
        if bundles == 0 {
            break;
        }
        sales.push((bundles, own.split(bundles)));
    }
    if over.count() > 0 {
        own.join(over);
        size_up(&content, kind, own, below);
    }
    if own.count() == 0 {
        rule.saved.remove(&key);
    }
    // Most often there is not enough yet, and no bonus to look up.
    if sales.is_empty() {
        return;
    }
    let better = mods::prices(&content, &sim.world);
    for (bundles, gone) in sales {
        let pays = bundle::worth(&content, kind, gone.first(u64::MAX), bundles, better);
        paid(sim, (kind.0, gone.count(), pays), sink);
    }
}

/// [`measure`] of a pile that waits under the mark `below`: none where some of it isn't
/// below that.
fn size_up(content: &Content, kind: (ItemId, Rarity), pile: &mut Pile, below: Option<Ql>) {
    measure(content, kind, pile);
    let lots = pile.first(u64::MAX);
    let under = |lot: &Lot| below.is_some_and(|below| lot.ql() < below);
    if !lots.iter().all(under) {
        pile.size = 0;
    }
}

/// Sets how many of what is saved up in `pile` are sold at once: as many as the bank puts
/// in a bundle, and no fewer than [`TOGETHER`] with one in it that sells by itself.
fn measure(content: &Content, kind: (ItemId, Rarity), pile: &mut Pile) {
    let lots = pile.first(u64::MAX);
    let best = lots.iter().map(Lot::ql).max();
    let sells = best.is_some_and(|ql| !trade::cheap(content, kind, ql));
    let bundle = Goods::new(content, kind, Mult::ONE, lots).bundle();
    let least = if sells { TOGETHER } else { 0 };
    pile.size = bundle.map_or(0, |size| size.max(least));
}

/// Pays for goods sold and says so.
fn paid(sim: &mut Sim, (item, count, coins): (ItemId, u64, Coins), sink: &mut dyn Sink) {
    sim.world.coins = Coins(sim.world.coins.0.saturating_add(coins.0));
    sink.push(Event::AutoSold { item, count, coins });
}

/// Between two parts of a rule's text; no id and no units ([`crate::save::dto`]) have one.
const NEXT: &str = " ";
/// Between a kind that stacks and its units.
const UNITS: char = '=';
/// Between a kind of single things and their qualities.
const THINGS: char = '/';

/// `rules`, saved, each as one text, for a player can have one for every recipe
/// (ADR-0021): the recipe, `:` and the mark in raw quality, 0 for none; `!` if rare goods
/// are sold too; then each kind that is saved up, with its units as the bank writes them.
///
/// ```text
/// make_peg:500000 peg=2aQ peg:rare=1A      make_saw:200000! saw/3dF
/// ```
pub(crate) fn save(rules: &Rules, content: &Content) -> Vec<String> {
    let text = |(action, rule): (&ActionId, &Rule)| {
        let name = content.actions.names.name(*action);
        let below = rule.below.map_or(0, |ql| ql.0);
        let rare = if rule.sell_rare { "!" } else { "" };
        let mut parts = vec![format!("{name}:{below}{rare}")];
        // The size is worked out again.
        let whole = |pile: &Pile| {
            vec![Pile {
                size: 1,
                ..pile.clone()
            }]
        };
        let held = Bank {
            bundles: rule.saved.iter().map(|(k, p)| (*k, whole(p))).collect(),
            ..Bank::default()
        };
        let held = held.to_dto(content);
        let stacks = held.bundled.of.iter().zip(held.bundled.units.split(' '));
        parts.extend(stacks.map(|(of, units)| format!("{of}{UNITS}{units}")));
        // They are only ever put in as plain copies.
        let copies = held.bundles.iter().flat_map(|pile| &pile.copies);
        parts.extend(copies.map(|own| {
            let colon = if own.rarity.is_empty() { "" } else { ":" };
            format!("{}{colon}{}{THINGS}{}", own.item, own.rarity, own.of)
        }));
        parts.join(NEXT)
    };
    rules.iter().map(text).collect()
}

/// A text of [`save`]: the recipe's id, its rule, and what is saved up.
fn read(text: &str) -> (&str, Rule, BankDto) {
    let mut parts = text.split(NEXT);
    let head = parts.next().unwrap_or_default();
    let (head, sell_rare) = match head.strip_suffix('!') {
        Some(head) => (head, true),
        None => (head, false),
    };
    let (action, below) = head.split_once(':').unwrap_or((head, ""));
    let below = below.parse().ok().filter(|&ql| ql > 0);
    let rule = Rule {
        below: below.map(|ql| Ql(ql).min(Ql::MAX)),
        sell_rare,
        saved: BTreeMap::new(),
    };
    let (mut of, mut units, mut bundles) = (Vec::new(), Vec::new(), Vec::new());
    for part in parts {
        if let Some((kind, own)) = part.split_once(UNITS) {
            of.push(kind.to_owned());
            units.push(own);
        } else if let Some((kind, own)) = part.split_once(THINGS) {
            let (item, rarity) = kind.split_once(':').unwrap_or((kind, ""));
            let copies = vec![CopiesDto {
                item: item.to_owned(),
                rarity: rarity.to_owned(),
                of: own.to_owned(),
            }];
            bundles.push(PileDto {
                size: 1,
                copies,
                ..PileDto::default()
            });
        }
    }
    let stacks = HeldDto {
        sizes: vec![1; of.len()],
        units: units.join(" "),
        of,
    };
    let saved = BankDto {
        bundled: stacks,
        bundles,
        ..BankDto::default()
    };
    (action, rule, saved)
}

/// The rules of `saved` into `world`, whose bank is there. What is saved up for a recipe
/// that is no more, or doesn't sell any more, goes to the bank. Two recipes, or two items,
/// that are one now have what both saved up.
pub(crate) fn load(saved: &[String], world: &mut World, load: &mut Loader<'_>) {
    for text in saved {
        let (action, mut rule, held) = read(text);
        let action = load.action(action);
        let action = action.filter(|&action| can(load.content, action));
        let mut held = Bank::from_dto(held, load);
        for (key, piles) in std::mem::take(&mut held.bundles) {
            for pile in piles {
                if action.is_some() {
                    rule.join(StackKey { tier: 0, ..key }, pile);
                } else {
                    give_back(world, key, pile);
                }
            }
        }
        // What stacks now and didn't, or the other way.
        for (key, stack) in held.stacks {
            world.bank.join(key, &stack);
        }
        world.bank.instances.append(held.instances);
        rule.settle(load.content);
        if let Some(action) = action.filter(|_| rule != Rule::default()) {
            match world.autosell.entry(action) {
                Entry::Vacant(none) => {
                    none.insert(rule);
                }
                Entry::Occupied(own) => own.into_mut().merge(load.content, rule),
            }
        }
    }
}
