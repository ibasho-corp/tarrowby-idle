//! What asks first (ticket 0617): the one rule for the whole game. A click
//! does what it says at once, with a notice where there is something to say.
//! A question comes first only where the player would lose something for good
//! that a slip could cost: [`loss`] names it, and a page builds its question
//! from that and from nothing else.
//!
//! What only costs coins has its price on the button, and what is bought by
//! the count has its picker (`pages::shop`); neither asks again. What is free
//! is simply taken.

use rules::bank_cmd::BankCmd;
use rules::body::BodyCmd;
use rules::draughts::DraughtCmd;
use rules::farm::FarmCmd;
use rules::home;
use rules::in_use::{InUse, Role};
use rules::projects::ProjectCmd;
use rules::ranch::RanchCmd;
use rules::rarity::RareCmd;
use rules::state::{Bank, Pick, Rarity, StackKey};
use rules::trade;
use rules::units::Steps;
use rules::work::ware;
use rules::{Command, Holding, ItemId, ProjectId, Sim};

/// What a command loses for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    /// A meal that is rare or lasts for long yet, for another.
    Meal,
    /// A draught of another kind that is at work.
    Draught,
    /// The wishbone, used up.
    Wishbone,
    /// A thing found or made rare.
    Rare,
    /// The only tool of its kind.
    LastTool,
    /// What the game uses now: a tool, a weapon, clothes, a bed, a thing at home.
    InUse,
    /// What grows on a plot, once some of it has.
    Grown,
    /// The time a load has been in, which starts again.
    Burnt,
    /// An animal.
    Animal,
    /// What is in the hold, for nothing.
    Thrown,
}

/// What went on for less than this, a game or a load, has nothing to lose yet
/// (one minute).
const A_START: u64 = Steps::secs(60).0;

/// Whether importing a save over a game of `played` steps asks first: not over
/// one that was only just begun. One that can't be read, `None`, may be long.
pub fn import_asks(played: Option<u64>) -> bool {
    played.is_none_or(|steps| steps >= A_START)
}

/// A meal with more than this left is not eaten over by a slip, in steps
/// (three minutes).
const MUCH_LEFT: u32 = 3 * 60 * 60;

/// What `command` would lose, so that the player is asked first; none for all
/// that is simply done. Every command there is has its line here: a new one
/// doesn't build until it is said whether it asks.
pub fn loss(sim: &Sim, command: &Command) -> Option<Loss> {
    let world = &sim.world;
    match command {
        Command::Body(BodyCmd::Eat { .. } | BodyCmd::EatOf { .. }) => {
            let meal = world.body.meal.as_ref()?;
            let rare = meal.rarity != Rarity::Common;
            (rare || meal.left.remaining() > MUCH_LEFT).then_some(Loss::Meal)
        }
        Command::Draught(DraughtCmd::Drink(key)) => {
            let now = world.buffs.draught?;
            (now.item != key.item).then_some(Loss::Draught)
        }
        Command::Rare(RareCmd::Raise(_)) => Some(Loss::Wishbone),
        Command::Bank(BankCmd::Sell { what, count }) => sold(sim, *what, (Pick::Worst, *count)),
        Command::Bank(BankCmd::SellOf { key, pick, count }) => {
            sold(sim, Holding::Stack(*key), (*pick, *count))
        }
        Command::Farm(FarmCmd::DigUp { plot }) => {
            let plots = rules::farm::plots(&sim.content, world);
            let plot = plots.get(usize::from(*plot))?;
            let grows = plot.grows.as_ref()?;
            (rules::farm::growth(grows, world.now) > 0).then_some(Loss::Grown)
        }
        Command::Ranch(RanchCmd::Sell { .. }) => Some(Loss::Animal),
        // What went in comes back; the time it has been in doesn't.
        Command::Project(ProjectCmd::Unload { station, room }) => {
            let time = u64::from(time_in(sim, *station, *room)?);
            (time >= A_START).then_some(Loss::Burnt)
        }
        // What is common comes back from any work: only a rare one is lost.
        Command::Bank(BankCmd::SellBundles { key, .. }) => {
            (key.rarity != Rarity::Common).then_some(Loss::Rare)
        }
        // One kind or all: whatever of it is there still.
        Command::Bank(BankCmd::Throw(kinds)) => {
            let there = |key: &StackKey| world.bank.hold.iter().any(|(held, _)| held == key);
            let goes = kinds.iter().any(|(key, count)| *count > 0 && there(key));
            goes.then_some(Loss::Thrown)
        }
        // The bank offers it for what is poorer than the best of its kind, and it
        // leaves what is rare, locked or in use.
        Command::Bank(BankCmd::SellBelow { .. }) => None,
        // The bank asks before each, with all that goes (`pages::bank_select::ask`).
        Command::Bank(BankCmd::SellMany(chosen)) => {
            let used = InUse::of(sim);
            let shares = rules::choice::shares(sim, &used, chosen);
            let rare = shares
                .iter()
                .any(|share| share.key.rarity != Rarity::Common);
            rare.then_some(Loss::Rare)
        }
        // Undone by another click.
        Command::Bank(
            BankCmd::Lock { .. }
            | BankCmd::Split { .. }
            | BankCmd::Bundle { .. }
            | BankCmd::BundleOf { .. }
            | BankCmd::BreakUp { .. }
            | BankCmd::BundleMany(_)
            | BankCmd::Take(_)
            | BankCmd::TakeAll,
        )
        | Command::Body(BodyCmd::AutoEat { .. })
        | Command::Farm(
            FarmCmd::Plan { .. }
            | FarmCmd::PlanAll { .. }
            | FarmCmd::Compost { .. }
            | FarmCmd::Step { .. }
            | FarmCmd::Auto { .. }
            | FarmCmd::RotateAll { .. },
        )
        | Command::Ranch(
            RanchCmd::Move { .. }
            | RanchCmd::Keep { .. }
            | RanchCmd::Harness { .. }
            | RanchCmd::Beside { .. },
        )
        | Command::Gear(_)
        | Command::Setting(_)
        | Command::Pet(_)
        | Command::Grove(_)
        | Command::Camp(_) => None,
        // A casket has nothing but what is in it.
        Command::Bank(BankCmd::Open(_)) => None,
        // What it takes is beside its button.
        Command::Farm(FarmCmd::Clear { .. })
        | Command::Ranch(
            RanchCmd::BuildPen
            | RanchCmd::Widen { .. }
            | RanchCmd::Buy { .. }
            | RanchCmd::Feed { .. }
            | RanchCmd::Pair { .. },
        )
        | Command::Shop(_)
        | Command::Kitchen(_)
        | Command::Medicine(_)
        | Command::Rare(RareCmd::Use { .. }) => None,
        // Work changes with a click.
        Command::Start { .. } | Command::Stop | Command::Fight(_) | Command::Project(_) => None,
        // The clock's, and systems with nothing to ask for yet.
        Command::Advance { .. }
        | Command::Away { .. }
        | Command::CatchUp { .. }
        | Command::Queue(_)
        | Command::Track(_)
        | Command::Tale(_)
        | Command::Ghost(_)
        | Command::Shelf(_) => None,
        #[cfg(feature = "tools")]
        Command::Cheat(_) => None,
    }
}

/// The steps the load in `room` of `station` has been in, if it isn't done.
pub fn time_in(sim: &Sim, station: ProjectId, room: u8) -> Option<u32> {
    let loads = &sim.world.projects.rooms.get(&station)?.loads;
    let load = loads.get(usize::from(room))?.as_ref()?;
    let left = load.left;
    (!load.done).then(|| left.length().saturating_sub(left.remaining()))
}

/// What selling `what` loses: a rare find, the only tool of its kind, or what is
/// in use. Of a stack `units` go: how many, and which first.
fn sold(sim: &Sim, what: Holding, units: (Pick, u64)) -> Option<Loss> {
    let id = match what {
        Holding::Stack(key) if key.rarity != Rarity::Common => return Some(Loss::Rare),
        Holding::Stack(key) => return ends_use(sim, key, units).then_some(Loss::InUse),
        Holding::Instance(id) => id,
    };
    let held = sim.world.bank.instances.get(&id)?;
    let kind = |item: ItemId| sim.content.items.get(item).tool.as_ref().map(|t| t.kind);
    let last = kind(held.item).is_some() && {
        // Never copy by copy: there may be very many of them.
        let bank = &sim.world.bank.instances;
        let own = bank
            .own()
            .values()
            .filter(|i| kind(i.item) == kind(held.item));
        let copies = bank
            .copies()
            .filter(|((item, _), _)| kind(*item) == kind(held.item));
        let copies = copies.flat_map(|(_, all)| all.values().map(|copies| copies.count));
        // cut: with two of them it isn't the last.
        own.map(|_| 1).chain(copies).take(2).sum::<u64>() <= 1
    };
    match held.rarity {
        Rarity::Common if last => Some(Loss::LastTool),
        // What is used now, with a worse one to fall back on or none.
        Rarity::Common => InUse::of(sim)
            .uses(Holding::Instance(id))
            .then_some(Loss::InUse),
        _ => Some(Loss::Rare),
    }
}

/// Whether the stack of `key` is used at home or as a ware and its use gives less, or
/// nothing, once `count` of its units went, those of `pick` first: not where something
/// else gives as much.
fn ends_use(sim: &Sim, key: StackKey, (pick, count): (Pick, u64)) -> bool {
    let what = Holding::Stack(key);
    // Of a tray of plain copies the one in use is not sold.
    if sim.world.bank.stack(key).is_none() {
        return false;
    }
    let mut used = InUse::of(sim).about(what).used;
    used.retain(|role| matches!(role, Role::Home(_) | Role::Ware(_)));
    // The page asks for each slot in each frame: the bank is copied only for these.
    if used.is_empty() {
        return false;
    }
    let gives = |role: &Role, bank: &Bank| match role {
        Role::Home(spot) => {
            let best = home::best(&sim.content, bank);
            best.get(spot.as_str()).map(home::AtHome::worth)
        }
        Role::Ware(item) => {
            let best = ware::pick(&sim.content, bank, *item);
            best.map(|ware| i64::from(ware.adds.0))
        }
        _ => None,
    };
    let mut left = sim.world.bank.clone();
    // What sells only in bundles stays.
    let may = |ql| !trade::cheap(&sim.content, (key.item, key.rarity), ql);
    left.take_lots_of(key, count, pick, may);
    let less = |role: &Role| gives(role, &left) < gives(role, &sim.world.bank);
    used.iter().any(less)
}
