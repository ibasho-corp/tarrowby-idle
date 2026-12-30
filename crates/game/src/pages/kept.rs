//! What the bank's pages work out of the world and ask for in every frame, kept until
//! what it rests on changes: the bank, what is worn, the settings that say which tool,
//! bow and arrow are used, and at how many times the price things sell. A clock that
//! ticks changes none of them.
//!
//! What is kept is what the function that works it out said; the test at the end plays
//! at random and compares the two.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use rules::allow::Choices;
use rules::content::Content;
use rules::gear::ToolPicks;
use rules::ids::{SlotId, ToolKind};
use rules::in_use::InUse;
use rules::state::Bank;
use rules::trade::Sale;
use rules::units::{Mult, Worth};
use rules::{Holding, InstanceId, ItemId, Sim, mods};

use super::bank::{self, Held, What};
use super::tool_pick;
use crate::shell::asks::Loss;

/// What selling one of a thing, and what selling all of it, loses.
type Losses = [Option<Loss>; 2];

/// What was worked out of a world, and what of the world it rests on.
pub(super) struct Kept {
    content: Weak<Content>,
    bank: Bank,
    equipped: BTreeMap<SlotId, InstanceId>,
    tools: ToolPicks,
    allow: Choices,
    no_bow: bool,
    better: Mult,
    /// The slots of the bank and of the pantry.
    held: [RefCell<Option<Rc<Vec<Held>>>>; 2],
    worths: [RefCell<Option<Rc<Vec<Worth>>>>; 2],
    used: RefCell<BTreeMap<Holding, bool>>,
    others: RefCell<BTreeMap<Holding, Option<(ToolKind, ItemId)>>>,
    bundles: RefCell<BTreeMap<What, (bool, bool)>>,
    losses: RefCell<BTreeMap<What, Losses>>,
    sales: RefCell<BTreeMap<What, [Sale; 2]>>,
}

thread_local! {
    static KEPT: RefCell<Option<Rc<Kept>>> = const { RefCell::new(None) };
}

/// What is kept of `sim`'s world as it is now. Looking whether it still holds goes
/// through the whole bank: once for a page, not for each slot.
pub(super) fn of(sim: &Sim) -> Rc<Kept> {
    KEPT.with_borrow_mut(|kept| match kept {
        Some(kept) if kept.holds(sim) => Rc::clone(kept),
        _ => Rc::clone(kept.insert(Rc::new(Kept::new(sim)))),
    })
}

/// The answer of `known` for `what`, or what `make` says now.
fn once<K: Ord, V: Clone>(known: &RefCell<BTreeMap<K, V>>, what: K, make: impl FnOnce() -> V) -> V {
    if let Some(own) = known.borrow().get(&what) {
        return own.clone();
    }
    let own = make();
    known.borrow_mut().insert(what, own.clone());
    own
}

impl Kept {
    fn new(sim: &Sim) -> Kept {
        let world = &sim.world;
        Kept {
            content: Arc::downgrade(&sim.content),
            bank: world.bank.clone(),
            equipped: world.equipped.clone(),
            tools: world.settings.tools.clone(),
            allow: world.settings.allow.clone(),
            no_bow: world.settings.no_bow,
            better: mods::prices(&sim.content, world),
            held: Default::default(),
            worths: Default::default(),
            used: RefCell::default(),
            others: RefCell::default(),
            bundles: RefCell::default(),
            losses: RefCell::default(),
            sales: RefCell::default(),
        }
    }

    /// Whether `sim` still has all that it rests on.
    fn holds(&self, sim: &Sim) -> bool {
        let world = &sim.world;
        std::ptr::eq(self.content.as_ptr(), Arc::as_ptr(&sim.content))
            && self.no_bow == world.settings.no_bow
            && self.equipped == world.equipped
            && self.tools == world.settings.tools
            && self.allow == world.settings.allow
            && self.bank == world.bank
            && self.better == mods::prices(&sim.content, world)
    }

    /// Everything `sim`'s bank or `pantry` holds ([`bank::held`]).
    pub(super) fn held(&self, sim: &Sim, pantry: bool, in_use: &InUse<'_>) -> Rc<Vec<Held>> {
        let mut own = self.held[usize::from(pantry)].borrow_mut();
        let all = own.get_or_insert_with(|| Rc::new(bank::held(sim, pantry, in_use)));
        Rc::clone(all)
    }

    /// What each of [`Kept::held`] is worth.
    pub(super) fn worths(&self, sim: &Sim, pantry: bool) -> Rc<Vec<Worth>> {
        let make = || {
            let all = self.held(sim, pantry, &InUse::of(sim));
            Rc::new(all.iter().map(|h| h.worth(sim, self.better)).collect())
        };
        let mut own = self.worths[usize::from(pantry)].borrow_mut();
        Rc::clone(own.get_or_insert_with(make))
    }

    /// Whether `what` is in use now ([`InUse::uses`]).
    pub(super) fn uses(&self, in_use: &InUse<'_>, what: Holding) -> bool {
        once(&self.used, what, || in_use.uses(what))
    }

    /// The tool to pick for all work instead ([`tool_pick::other`]).
    pub(super) fn other(&self, sim: &Sim, what: Holding) -> Option<(ToolKind, ItemId)> {
        once(&self.others, what, || tool_pick::other(sim, what))
    }

    /// Whether `h` sells only in bundles, and whether some of it does.
    pub(super) fn bundles(&self, sim: &Sim, h: &Held) -> (bool, bool) {
        let make = || (h.only_bundles(sim), h.some_bundles(sim));
        once(&self.bundles, h.what(), make)
    }

    /// What selling `h` loses ([`bank::losses`]).
    pub(super) fn losses(&self, sim: &Sim, h: &Held) -> Losses {
        once(&self.losses, h.what(), || bank::losses(sim, h))
    }

    /// The sale of one of `h`, and that of all of it.
    pub(super) fn sales(&self, sim: &Sim, h: &Held) -> [Sale; 2] {
        once(&self.sales, h.what(), || {
            [h.sale(sim, 1), h.sale_of_all(sim)]
        })
    }
}

/// What is told of each item by the content alone, worked out when first asked for: some
/// of it goes through all the work there is.
pub(super) struct OfItems<T>(RefCell<(Weak<Content>, BTreeMap<ItemId, T>)>);

impl<T: Clone> OfItems<T> {
    /// Nothing yet.
    pub(super) const fn new() -> OfItems<T> {
        OfItems(RefCell::new((Weak::new(), BTreeMap::new())))
    }

    /// What `make` says of `item`.
    pub(super) fn get(&self, sim: &Sim, item: ItemId, make: impl FnOnce() -> T) -> T {
        let (content, known) = &mut *self.0.borrow_mut();
        if !std::ptr::eq(content.as_ptr(), Arc::as_ptr(&sim.content)) {
            *content = Arc::downgrade(&sim.content);
            known.clear();
        }
        known.entry(item).or_insert_with(make).clone()
    }
}

#[cfg(test)]
mod tests {
    use rules::bank_cmd::BankCmd;
    use rules::event::Discard;
    use rules::gear::{GearCmd, ToolPick};
    use rules::settings::SettingCmd;
    use rules::state::{Rarity, Until};
    use rules::units::{Pts, Ql};
    use rules::{ActionId, Command};
    use shuyi::core::rng::SimRng;

    use super::*;

    /// Something that a player, the clock or a find does to `sim`.
    fn anything(sim: &mut Sim, luck: &mut SimRng) {
        let content = Arc::clone(&sim.content);
        let mut one_of = |n: u16| u16::try_from(luck.next_u32() % u32::from(n.max(1))).unwrap_or(0);
        let item = ItemId(one_of(content.items.len()));
        let action = ActionId(one_of(content.actions.len()));
        let points = u32::from(one_of(100));
        let mut below = |n: usize| usize::from(one_of(u16::try_from(n).unwrap_or(u16::MAX)));
        let ids = sim.world.bank.instances.entries().map(|(id, ..)| id);
        let ids: Vec<InstanceId> = ids.collect();
        let mut all: Vec<Holding> = ids.iter().copied().map(Holding::Instance).collect();
        all.extend(sim.world.bank.stacks.keys().copied().map(Holding::Stack));
        let what = all.get(below(all.len())).copied();
        let id = ids.get(below(ids.len())).copied();
        let count = [1, 7, u64::MAX][below(3)];
        let command = match below(13) {
            0..=3 => {
                let ql = Ql(points * Ql::SCALE);
                let rarity = [Rarity::Common, Rarity::Common, Rarity::Rare][below(3)];
                if content.items.get(item).stack {
                    let n = [1, 40, 3_000][below(3)];
                    sim.world.bank.put(item, rarity, n, ql);
                } else {
                    sim.world.grant(&content, item, [1, 3][below(2)], ql);
                }
                return;
            }
            4 => {
                let skill = below(sim.world.skills.len());
                sim.world.skills[skill] = Pts::points([1, 30, 99][below(3)]);
                return;
            }
            5 => what.map(|what| Command::Bank(BankCmd::Sell { what, count })),
            6 => {
                let on = below(2) == 0;
                what.map(|what| Command::Bank(BankCmd::Lock { what, on }))
            }
            7 => what.map(|what| Command::Bank(BankCmd::Bundle { what, count })),
            8 => id.map(|id| Command::Gear(GearCmd::Wear(id))),
            9 => Some(Command::Setting(SettingCmd::Bow(below(2) == 0))),
            10 => id.and_then(|id| {
                let item = sim.world.bank.instances.get(&id)?.item;
                let kind = content.items.get(item).tool.as_ref()?.kind;
                let pick = (below(3) > 0).then_some(ToolPick::Item(item));
                Some(Command::Setting(SettingCmd::Tool {
                    kind,
                    skill: None,
                    pick,
                }))
            }),
            11 => Some(Command::Start {
                action,
                target: None,
                until: Until::Forever,
            }),
            _ => Some(Command::Advance { steps: 3_000 }),
        };
        if let Some(command) = command {
            // What is refused changes nothing.
            let _ = sim.apply_to(&command, &mut Discard);
        }
    }

    /// What is kept says the same as what is worked out anew, whatever happened since.
    #[test]
    fn what_is_kept_is_what_would_be_worked_out_anew() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let (mut had, mut anew) = (0, 0);
        for seed in 1..13 {
            let mut sim = Sim::new(ctx.game.own.clone(), seed);
            sim.world.bank.slots = 200;
            let mut luck = SimRng::stream(seed, "kept");
            let mut last = of(&sim);
            for turn in 0..150 {
                anything(&mut sim, &mut luck);
                // Not looked at after every turn: more than one thing changes, too.
                if turn % 3 == 1 {
                    continue;
                }
                let (kept, new, in_use) = (of(&sim), Kept::new(&sim), InUse::of(&sim));
                if Rc::ptr_eq(&kept, &last) {
                    had += 1;
                } else {
                    anew += 1;
                }
                last = Rc::clone(&kept);
                for pantry in [false, true] {
                    let all = kept.held(&sim, pantry, &in_use);
                    assert_eq!(*all, bank::held(&sim, pantry, &in_use));
                    assert_eq!(kept.worths(&sim, pantry), new.worths(&sim, pantry));
                    for h in all.iter() {
                        let what = h.holding;
                        assert_eq!(kept.uses(&in_use, what), in_use.uses(what), "{h:?}");
                        assert_eq!(kept.other(&sim, what), tool_pick::other(&sim, what));
                        assert_eq!(kept.bundles(&sim, h), new.bundles(&sim, h), "{h:?}");
                        assert_eq!(kept.losses(&sim, h), new.losses(&sim, h), "{h:?}");
                        assert_eq!(kept.sales(&sim, h), new.sales(&sim, h), "{h:?}");
                    }
                }
            }
        }
        assert!(had > 20 && anew > 100, "{had} kept, {anew} anew");
    }
}
