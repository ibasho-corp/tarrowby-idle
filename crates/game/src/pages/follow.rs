//! What a page holds by its number, followed as that number changes (ticket 0722): one
//! of the plain copies of a tool gets a number of its own once it is locked, worn or
//! worked on, and a thing with nothing to remember is counted among those alike.

use rules::in_use::InUse;
use rules::state::singles::{FIRST_COPY, address};
use rules::state::{Rarity, StackKey};
use rules::{Holding, InstanceId, ItemId, Ql, Sim};

use super::alike;

/// Whether `id` stands for plain copies, any one of those alike.
pub fn counted(id: InstanceId) -> bool {
    id.0 >= FIRST_COPY
}

/// What was known of the thing a page holds when it was last looked at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Follow {
    was: Option<Was>,
    /// A command takes one of the plain copies held out of them: that one is
    /// followed.
    taking: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Was {
    item: ItemId,
    ql: Ql,
    /// How many plain copies there were, by rarity.
    counts: [u64; 4],
    /// The last number given out.
    next: u32,
}

const RARITIES: [Rarity; 4] = [
    Rarity::Common,
    Rarity::Rare,
    Rarity::Supreme,
    Rarity::Fantastic,
];

/// Where a followed thing is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    /// A thing of its own, or the plain copy in use, which is shown by itself.
    One(InstanceId),
    /// Counted: the plain copies it is one of now, and its number among them.
    Copies(StackKey, InstanceId),
}

/// The plain copies of `item` in `sim`'s bank, by rarity.
fn counts(sim: &Sim, item: ItemId) -> [u64; 4] {
    RARITIES.map(|rarity| {
        let key = StackKey {
            rarity,
            ..StackKey::common(item)
        };
        alike::of(sim, key, false).map_or(0, |alike| alike.all().count)
    })
}

impl Follow {
    /// A command is about to take one of the plain copies held out of them.
    pub fn take(&mut self) {
        self.taking = true;
    }

    /// The player asks for something else: no command takes one out any more.
    pub fn rest(&mut self) {
        self.taking = false;
    }

    /// The player looks at something else.
    pub fn let_go(&mut self) {
        *self = Follow::default();
    }

    /// Where the thing `held` went since the last look; `None` when it is still there
    /// or gone for good. Of a tray of plain copies `held` is any one of them, and only
    /// what a command took out of it is followed. A page that shows the plain copy in use
    /// `apart` from the others follows it back to them, too.
    pub fn look(&mut self, sim: &Sim, held: Holding, apart: bool) -> Option<Now> {
        let bank = &sim.world.bank.instances;
        let found = self
            .was
            .as_ref()
            .and_then(|was| self.find(sim, (held, apart), was));
        let now = match (found, held) {
            (Some(Now::One(id) | Now::Copies(_, id)), _) | (None, Holding::Instance(id)) => {
                bank.get(&id).map(|held| (held.item, held.ql))
            }
            // Those of a tray have no one quality.
            (None, Holding::Stack(key)) => bank
                .copies_of(key.item, key.rarity)
                .map(|_| (key.item, Ql(0))),
        };
        if found.is_some() || !self.taking {
            self.taking = false;
            self.was = now.map(|(item, ql)| Was {
                item,
                ql,
                counts: counts(sim, item),
                next: sim.world.next_instance,
            });
        }
        found
    }

    fn find(&self, sim: &Sim, (held, apart): (Holding, bool), was: &Was) -> Option<Now> {
        let bank = &sim.world.bank.instances;
        let in_use = InUse::of(sim);
        let there = match held {
            Holding::Stack(_) => true,
            Holding::Instance(id) if apart && counted(id) => in_use.uses(held),
            Holding::Instance(id) => bank.contains_key(&id),
        };
        if there && !self.taking {
            return None;
        }
        // One taken out of plain copies, or their one in use, has a new number.
        let from_copies = !matches!(held, Holding::Instance(id) if !counted(id));
        if from_copies {
            let mut new = bank.own().range(InstanceId(was.next)..);
            if let Some((&id, _)) = new.find(|(_, thing)| thing.item == was.item) {
                return Some(Now::One(id));
            }
        }
        let now = counts(sim, was.item);
        let grown = (0..RARITIES.len()).rev().find(|&n| now[n] > was.counts[n]);
        let of = grown.map(|n| RARITIES[n]);
        // The one in use went back among the others, as another took over.
        let among = match held {
            Holding::Instance(id) if counted(id) => bank.get(&id).map(|held| held.rarity),
            _ => None,
        };
        let rarity = of.or(among)?;
        let key = StackKey {
            rarity,
            ..StackKey::common(was.item)
        };
        let exact = address(was.item, rarity, was.ql).filter(|id| bank.contains_key(id));
        let best = || {
            let all = bank.copies_of(was.item, rarity)?;
            all.last_key_value().map(|(&id, _)| id)
        };
        let id = exact.or_else(best)?;
        Some(if in_use.uses(Holding::Instance(id)) {
            Now::One(id)
        } else {
            Now::Copies(key, id)
        })
    }
}
