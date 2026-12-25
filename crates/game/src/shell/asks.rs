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
use rules::ranch::RanchCmd;
use rules::rarity::RareCmd;
use rules::state::Rarity;
use rules::{Command, Holding, InstanceId, ItemId, Sim};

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
    /// The best of what work or fights use.
    Best,
    /// What grows on a plot, once some of it has.
    Grown,
    /// An animal.
    Animal,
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
        Command::Bank(BankCmd::Sell { what, .. }) => sold(sim, *what),
        Command::Bank(BankCmd::SellOf { key, .. }) => sold(sim, Holding::Stack(*key)),
        Command::Farm(FarmCmd::DigUp { plot }) => {
            let plots = rules::farm::plots(&sim.content, world);
            let plot = plots.get(usize::from(*plot))?;
            let grows = plot.grows.as_ref()?;
            (rules::farm::growth(grows, world.now) > 0).then_some(Loss::Grown)
        }
        Command::Ranch(RanchCmd::Sell { .. }) => Some(Loss::Animal),
        // The bank offers it for what is poorer than the best of its kind, and it
        // leaves what is rare, locked or in use.
        Command::Bank(BankCmd::SellBelow { .. }) => None,
        // Undone by another click.
        Command::Bank(BankCmd::Lock { .. } | BankCmd::Split { .. })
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
        // Work changes with a click, and a load taken out gives back what went in.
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

/// What selling `what` loses: a rare find, or the only or the best tool of
/// its kind.
fn sold(sim: &Sim, what: Holding) -> Option<Loss> {
    let id = match what {
        Holding::Stack(key) => return (key.rarity != Rarity::Common).then_some(Loss::Rare),
        Holding::Instance(id) => id,
    };
    let held = sim.world.bank.instances.get(&id)?;
    let kind = |item: ItemId| sim.content.items.get(item).tool.as_ref().map(|t| t.kind);
    let last = kind(held.item).is_some() && {
        let all = sim.world.bank.instances.values();
        all.filter(|i| kind(i.item) == kind(held.item)).count() <= 1
    };
    match held.rarity {
        Rarity::Common if last => Some(Loss::LastTool),
        // The one work and fights use, with a worse one to fall back on.
        Rarity::Common => is_best(sim, id).then_some(Loss::Best),
        _ => Some(Loss::Rare),
    }
}

/// Whether `id` is the best tool held of its kind, the bow fights open with,
/// or the best clothes for some work.
fn is_best(sim: &Sim, id: InstanceId) -> bool {
    let (content, bank) = (&sim.content, &sim.world.bank);
    let bow = rules::combat::volley::bow(content, &sim.world);
    if bow.is_some_and(|b| b.id == id) && !sim.world.settings.no_bow {
        return true;
    }
    let held = bank.instances.get(&id);
    // Clothes for some work, on by themselves.
    if rules::wardrobe::in_use(content, &sim.world, id) {
        return true;
    }
    let tool = held.and_then(|i| content.items.get(i.item).tool.as_ref());
    tool.and_then(|t| rules::gear::best_tool(content, bank, t.kind))
        .is_some_and(|(best, _)| best == id)
}
