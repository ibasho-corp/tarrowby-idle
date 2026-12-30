//! What a tray of plain copies comes to: how many in which quality group, what they are
//! worth and what a sale or a bundle of them brings (ticket 0722).
//!
//! There may be thousands of qualities in one tray, and the pages ask for these in every
//! frame. So each is worked out once and kept until those copies, or what the game pays,
//! change ([`Look`]); a frame then costs the same however many there are.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use rules::choice::{Share, Takes};
use rules::content::Content;
use rules::in_use::InUse;
use rules::state::singles::{FIRST_COPY, Look};
use rules::state::{Instance, Lot, Pick, Rarity, Stack, StackKey, Way};
use rules::trade::{Goods, Sale};
use rules::units::{Band, Mult, Ql, Worth};
use rules::{Coins, Holding, InstanceId, ItemId, Sim, bank_cmd, bundle, mods};

/// The copies of one quality group.
#[derive(Clone, Copy)]
pub struct Group {
    /// Which.
    pub band: Band,
    /// How many, and their qualities added up.
    pub lot: Lot,
    /// The quality of the worst.
    pub least: Ql,
    /// The quality of the best.
    pub most: Ql,
    /// The best.
    pub best: InstanceId,
}

/// What some of a tray bring, as a [`Way`] takes them.
pub struct Sums {
    /// How many sell only in bundles.
    pub loose: u64,
    /// The sale of the first.
    pub one: Sale,
    /// The sale of all that sell one by one.
    pub all: Sale,
    /// The bundles they make.
    pub offer: Option<Rc<bundle::Offer>>,
    /// What the first bundle pays, if there is one.
    pub bundle: Coins,
}

/// What each way that was asked about brings.
type Taken = Vec<(Way, Rc<Sums>)>;

/// So many ways are remembered: a player who moves a mark along asks for one each time.
const WAYS: usize = 12;

/// What a tray comes to.
pub struct Alike {
    /// Its groups, the worst first.
    pub groups: Vec<Group>,
    /// What all of them are worth, at so many times the price.
    worth: Cell<Option<(Mult, Worth)>>,
    /// At how many times the price, and what those that a pick takes bring.
    sums: RefCell<(Mult, Taken)>,
    /// How many of them each way that was asked about takes.
    lots: RefCell<Vec<(Way, Lot)>>,
}

impl Alike {
    /// All of them, by how many and their qualities added up.
    pub fn all(&self) -> Lot {
        let mut all = Lot::default();
        for group in &self.groups {
            all.put(group.lot);
        }
        all
    }

    /// What all of the tray `key`, which it is of, are worth at `better` times the price.
    pub fn worth(&self, sim: &Sim, (key, apart): (StackKey, bool), better: Mult) -> Worth {
        if let Some((_, worth)) = self.worth.get().filter(|(own, _)| *own == better) {
            return worth;
        }
        let lots = copies(sim, key, apart).map(|(_, ql, n)| Lot::of(n, ql));
        let kind = (key.item, key.rarity);
        let worth = Goods::new(&sim.content, kind, better, lots).worth();
        self.worth.set(Some((better, worth)));
        worth
    }

    /// How many of the tray `key`, which it is of, `way` takes, and their qualities.
    pub fn lot(&self, sim: &Sim, (key, apart): (StackKey, bool), way: Way) -> Lot {
        let mut known = self.lots.borrow_mut();
        if let Some(&(_, lot)) = known.iter().find(|(own, _)| *own == way) {
            return lot;
        }
        let mut lot = Lot::default();
        for (_, ql, n) in copies(sim, key, apart).filter(|&(_, ql, _)| way.holds(ql)) {
            lot.put(Lot::of(n, ql));
        }
        if known.len() >= WAYS {
            known.remove(0);
        }
        known.push((way, lot));
        lot
    }

    /// What those that `way` takes of the tray `key` of `sim`, which it is of, bring.
    pub fn sums(&self, sim: &Sim, key: StackKey, way: impl Into<Way>) -> Rc<Sums> {
        let way = way.into();
        let better = mods::prices(&sim.content, &sim.world);
        let mut known = self.sums.borrow_mut();
        if known.0 != better {
            *known = (better, Vec::new());
        }
        // How many chests are in use rests on the other chests too.
        let home = sim.content.items.get(key.item).home.is_some();
        known.1.retain(|(own, _)| !home || *own != way);
        if let Some((_, sums)) = known.1.iter().find(|(own, _)| *own == way) {
            return sums.clone();
        }
        let tray = bank_cmd::Tray::of(sim, key, way);
        let offer = bundle::offer_in(sim, &tray);
        let whole = offer.as_ref().filter(|offer| offer.most() > 0);
        let sums = Rc::new(Sums {
            loose: tray.loose(),
            one: tray.sale(sim, 1),
            all: tray.sale(sim, u64::MAX),
            bundle: whole.map_or(Coins(0), |offer| offer.pays(sim, 1)),
            offer: offer.map(Rc::new),
        });
        if known.1.len() >= WAYS {
            known.1.remove(0);
        }
        known.1.push((way, sums.clone()));
        sums
    }
}

/// What the bundles of an item and rarity come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packed {
    /// How many there are.
    pub bundles: u64,
    /// All their units.
    pub units: Lot,
    /// The sale of the first and that of all, at so many times the price.
    sales: (Mult, [Sale; 2]),
}

impl Packed {
    fn sales(sim: &Sim, key: StackKey) -> (Mult, [Sale; 2]) {
        let better = mods::prices(&sim.content, &sim.world);
        (better, [1, u64::MAX].map(|n| bundle::sale(sim, key, n)))
    }

    fn work_out(sim: &Sim, key: StackKey) -> Packed {
        let mut units = Lot::default();
        let piles = sim.world.bank.bundles.get(&key).into_iter().flatten();
        for pile in piles {
            units.put(pile.units.all());
            for (_, thing, n) in pile.singles.entries() {
                units.put(Lot::of(n, thing.ql));
            }
        }
        Packed {
            bundles: sim.world.bank.bundled(key).0,
            units,
            sales: Packed::sales(sim, key),
        }
    }
}

/// What [`Packed`] goes by: of each pile the size, the units and the plain copies.
struct Piles {
    each: Vec<(u64, Stack, Option<Look>)>,
    content: Weak<Content>,
}

/// The sale of the first bundle of `key` and that of all, at `better` times the price,
/// which is what the game pays now: the pages ask for hundreds with one look at it.
pub fn packed_sales(sim: &Sim, key: StackKey, better: Mult) -> [Sale; 2] {
    let (own, sales) = packed(sim, key).sales;
    if own == better {
        return sales;
    }
    let anew = Packed::sales(sim, key);
    PACKED.with_borrow_mut(|known| {
        if let Some((_, packed)) = known.get_mut(&key) {
            packed.sales = anew;
        }
    });
    anew.1
}

/// What the bundles of `key` come to, kept until they change.
pub fn packed(sim: &Sim, key: StackKey) -> Packed {
    let piles = sim.world.bank.bundles.get(&key).map_or(&[][..], |all| all);
    // Things of their own have no look: those few are gone through each time.
    if piles.iter().any(|pile| !pile.singles.own().is_empty()) {
        return Packed::work_out(sim, key);
    }
    let now = piles.iter();
    let now = now.map(|p| {
        (
            p.size,
            p.units.clone(),
            p.singles.look(key.item, key.rarity),
        )
    });
    PACKED.with_borrow_mut(|known| {
        if let Some((own, packed)) = known.get(&key)
            && own.each.iter().cloned().eq(now.clone())
            && std::ptr::eq(own.content.as_ptr(), Arc::as_ptr(&sim.content))
        {
            return *packed;
        }
        let own = Piles {
            each: now.collect(),
            content: Arc::downgrade(&sim.content),
        };
        let packed = Packed::work_out(sim, key);
        known.insert(key, (own, packed));
        packed
    })
}

/// What a share of a choice comes to at so many times the price, as long as what it is of
/// stays as it was.
struct Shared {
    share: Share,
    content: Weak<Content>,
    better: Mult,
    now: Now,
    takes: Takes,
}

/// What a share goes by.
#[derive(PartialEq)]
enum Now {
    /// The stack.
    Units(Stack),
    /// The plain copies, whether the best of them is in use, and the quality of each
    /// thing of its own.
    Things(Option<Look>, bool, Vec<Ql>),
}

/// What `share` of a choice comes to at `better` times the price, kept until what it is of changes.
pub fn takes(sim: &Sim, used: &InUse<'_>, share: &Share, better: Mult) -> Takes {
    let (key, bank) = (share.key, &sim.world.bank);
    let now = if let Some(stack) = bank.stack(key) {
        Now::Units(stack.clone())
    } else {
        let all = bank.instances.copies_of(key.item, key.rarity);
        let best = all.and_then(|all| all.last_key_value());
        let apart = best.is_some_and(|(&id, _)| used.uses(Holding::Instance(id)));
        let own = share.own().iter();
        let own = own.filter_map(|id| Some(bank.instances.get(id)?.ql));
        Now::Things(
            bank.instances.look(key.item, key.rarity),
            apart,
            own.collect(),
        )
    };
    let home = sim.content.items.get(key.item).home.is_some();
    // Bundles have an answer of their own that is kept ([`packed`]), and how many
    // chests are in use rests on the other chests too.
    if home || share.is_packed() {
        return share.takes(sim, used, better);
    }
    SHARED.with_borrow_mut(|known| {
        if let Some(own) = known.get(&key)
            && own.share == *share
            && own.better == better
            && own.now == now
            && std::ptr::eq(own.content.as_ptr(), Arc::as_ptr(&sim.content))
        {
            return own.takes;
        }
        let takes = share.takes(sim, used, better);
        let own = Shared {
            share: share.clone(),
            content: Arc::downgrade(&sim.content),
            better,
            now,
            takes,
        };
        known.insert(key, own);
        takes
    })
}

struct Known {
    look: Look,
    content: Weak<Content>,
    alike: Rc<Alike>,
}

/// An item and rarity, and whether one of the best lies apart.
type Kind = (ItemId, Rarity, bool);

thread_local! {
    /// What the shares of a choice come to.
    static SHARED: RefCell<BTreeMap<StackKey, Shared>> = const { RefCell::new(BTreeMap::new()) };
    /// What was worked out, for each kind the last.
    static KNOWN: RefCell<BTreeMap<Kind, Known>> = const { RefCell::new(BTreeMap::new()) };
    /// The bundles of each kind.
    static PACKED: RefCell<BTreeMap<StackKey, (Piles, Packed)>> =
        const { RefCell::new(BTreeMap::new()) };
    /// The sales of single things with those like them.
    static SALES: RefCell<BTreeMap<InstanceId, (With, Sale)>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// The plain copies of the item and rarity of `key`, the worst first: number, quality
/// and how many; without the one in use, which is of the best, where it lies `apart`.
fn copies(sim: &Sim, key: StackKey, apart: bool) -> impl Iterator<Item = (InstanceId, Ql, u64)> {
    let all = sim.world.bank.instances.copies_of(key.item, key.rarity);
    let last = all.and_then(|all| all.last_key_value()).map(|(&id, _)| id);
    let all = all.into_iter().flatten().map(move |(&id, copies)| {
        let used = u64::from(apart && Some(id) == last);
        (id, copies.thing.ql, copies.count - used)
    });
    all.filter(|&(_, _, n)| n > 0)
}

/// What the plain copies of the item and rarity of `key` come to, without the one in use
/// where it lies `apart`; none where there are none.
pub fn of(sim: &Sim, key: StackKey, apart: bool) -> Option<Rc<Alike>> {
    let look = sim.world.bank.instances.look(key.item, key.rarity)?;
    KNOWN.with(|known| {
        let kind = (key.item, key.rarity, apart);
        let content = Arc::as_ptr(&sim.content);
        if let Some(own) = known.borrow().get(&kind)
            && own.look == look
            && own.content.as_ptr() == content
        {
            return Some(own.alike.clone());
        }
        let alike = Rc::new(work_out(sim, key, apart));
        let own = Known {
            look,
            content: Arc::downgrade(&sim.content),
            alike: alike.clone(),
        };
        known.borrow_mut().insert(kind, own);
        Some(alike)
    })
}

/// The sale of the single thing `id` with those that go with it ([`bank_cmd::like`]).
pub fn sale_with(sim: &Sim, id: InstanceId) -> Sale {
    let anew = || {
        let all = bank_cmd::like(sim, id);
        Sale {
            count: all.iter().map(|&(_, n)| n).sum(),
            pays: bank_cmd::sale_of_singles(sim, &all),
        }
    };
    let bank = &sim.world.bank.instances;
    let own = bank.get(&id).map(|own| (own.item, own.rarity));
    let Some((item, rarity)) = own else {
        return anew();
    };
    let Some(look) = bank.look(item, rarity) else {
        return anew();
    };
    // The things of their own that may go too are few.
    let others = bank.of_with(item).take_while(|(id, ..)| id.0 < FIRST_COPY);
    let copies = bank.copies_of(item, rarity);
    let best = copies.and_then(|all| all.last_key_value());
    let best = best.map(|(&id, copies)| (id, &copies.thing, copies.count));
    let used = InUse::of(sim);
    let free = |id, thing: &Instance| !thing.locked && !used.uses(Holding::Instance(id));
    let beside = others.chain(best);
    let beside = beside.map(|(id, thing, _)| (id, thing.ql, free(id, thing)));
    let with = With {
        look,
        content: Arc::downgrade(&sim.content),
        better: mods::prices(&sim.content, &sim.world),
        beside: beside.collect(),
    };
    SALES.with_borrow_mut(|known| {
        if let Some((own, sale)) = known.get(&id)
            && own.same(&with)
        {
            return *sale;
        }
        let sale = anew();
        known.insert(id, (with, sale));
        sale
    })
}

/// What the sale of a single thing with those like it goes by.
struct With {
    look: Look,
    content: Weak<Content>,
    better: Mult,
    beside: Vec<(InstanceId, Ql, bool)>,
}

impl With {
    fn same(&self, now: &With) -> bool {
        self.look == now.look
            && self.content.ptr_eq(&now.content)
            && (self.better, &self.beside) == (now.better, &now.beside)
    }
}

/// What bundles `pick` can make of `what`: of a tray as it was worked out before.
pub fn offer(sim: &Sim, what: Holding, pick: Pick) -> Option<Rc<bundle::Offer>> {
    let anew = || bundle::offer_of(sim, what, pick).map(Rc::new);
    let Holding::Stack(key) = what else {
        return anew();
    };
    let bank = &sim.world.bank;
    let copies = bank.instances.copies_of(key.item, key.rarity);
    let Some((&best, _)) = copies.and_then(|all| all.last_key_value()) else {
        return anew();
    };
    if bank.stack(key).is_some() {
        return anew();
    }
    let apart = InUse::of(sim).uses(Holding::Instance(best));
    of(sim, key, apart)?.sums(sim, key, pick).offer.clone()
}

fn work_out(sim: &Sim, key: StackKey, apart: bool) -> Alike {
    let mut groups: Vec<Group> = Vec::new();
    for (id, ql, n) in copies(sim, key, apart) {
        let (band, lot) = (ql.band(), Lot::of(n, ql));
        match groups.last_mut().filter(|group| group.band == band) {
            Some(group) => {
                group.lot.put(lot);
                (group.most, group.best) = (ql, id);
            }
            None => groups.push(Group {
                band,
                lot,
                least: ql,
                most: ql,
                best: id,
            }),
        }
    }
    Alike {
        groups,
        worth: Cell::new(None),
        sums: RefCell::new((Mult::ONE, Vec::new())),
        lots: RefCell::new(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use rules::Command;
    use rules::bank_cmd::BankCmd;
    use rules::content::fixtures;
    use shuyi::core::TurnRules;

    use super::*;

    fn key(sim: &Sim) -> StackKey {
        let mut tools = sim.content.items.iter();
        let tool = tools.find(|(_, def)| def.tool.is_some() && def.value > Worth(0));
        StackKey::common(tool.unwrap_or_else(|| panic!("no tool")).0)
    }

    /// What is kept says the same as what is worked out anew, whatever happened to the
    /// copies since: some more, one gone, another world with as many.
    #[test]
    fn what_is_kept_goes_with_the_copies() {
        let mut sim = Sim::new(fixtures::tiny(), 3);
        let key = key(&sim);
        let content = sim.content.clone();
        let count = Command::Advance { steps: 1 };
        let same = |sim: &Sim| {
            let kept = of(sim, key, false);
            let Some(kept) = kept else {
                assert!(
                    sim.world
                        .bank
                        .instances
                        .copies_of(key.item, key.rarity)
                        .is_none()
                );
                return (0, Worth(0));
            };
            let better = mods::prices(&sim.content, &sim.world);
            let new = work_out(sim, key, false);
            let worth = |alike: &Alike| alike.worth(sim, (key, false), better);
            assert_eq!((kept.all(), worth(&kept)), (new.all(), worth(&new)));
            for pick in [Pick::Worst, Pick::Best, Pick::Only(Band(1))] {
                let (kept, new) = (kept.sums(sim, key, pick), new.sums(sim, key, pick));
                assert_eq!((kept.loose, kept.all), (new.loose, new.all));
                assert_eq!(kept.offer, new.offer);
            }
            (kept.all().count, worth(&kept))
        };
        let mut seen = Vec::new();
        for ql in [30, 31, 62, 62, 90] {
            sim.world.grant(&content, key.item, 1, Ql(ql * Ql::SCALE));
            assert!(sim.apply(&count).is_ok());
            seen.push(same(&sim));
        }
        // One world goes on while another is kept, as a forecast does.
        let before = sim.clone();
        let had = same(&before);
        let all = sim.world.bank.instances.copies_of(key.item, key.rarity);
        let worst = all.and_then(|all| all.keys().next().copied());
        let worst = worst.unwrap_or_else(|| panic!("none"));
        assert!(sim.world.bank.instances.remove(&worst).is_some());
        assert_ne!(same(&sim), had);
        assert_eq!(same(&before), had);
        assert!(seen.windows(2).all(|two| two[0] != two[1]), "{seen:?}");
    }

    /// So does what is kept of bundles, as some are made, sold and broken up.
    #[test]
    fn what_is_kept_of_bundles_goes_with_them() {
        let mut sim = Sim::new(fixtures::tiny(), 3);
        let key = key(&sim);
        let content = sim.content.clone();
        for ql in 0..200 {
            sim.world
                .grant(&content, key.item, 3, Ql(ql * Ql::HUNDREDTH));
        }
        assert!(sim.apply(&Command::Advance { steps: 1 }).is_ok());
        let what = Holding::Stack(key);
        let mut seen = Vec::new();
        for cmd in [
            BankCmd::Bundle { what, count: 3 },
            BankCmd::SellBundles { key, count: 1 },
            BankCmd::Bundle { what, count: 2 },
            BankCmd::BreakUp { key, count: 1 },
        ] {
            let before = (sim.clone(), packed(&sim, key));
            assert!(sim.apply(&Command::Bank(cmd.clone())).is_ok(), "{cmd:?}");
            assert_eq!(packed(&sim, key), Packed::work_out(&sim, key));
            assert_eq!(packed(&before.0, key), before.1);
            seen.push(packed(&sim, key).bundles);
        }
        assert_eq!(seen, [3, 2, 4, 3]);
    }
}
