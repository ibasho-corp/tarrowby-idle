//! Butchery (`docs/design/combat.md` §11, ticket 0330): cutting up the
//! corpses kills leave.
//!
//! A corpse is a stacking item with the tag `corpse`, a drop as any other,
//! kept with the food (`content::pantry`), so there is no limit to how many
//! wait. A `Butcher` action cuts one kind of corpse in the action engine, as
//! a `Make` does; a miss keeps the corpse (its `fail_consumes` is 0). In a
//! fight the character cuts after each kill ([`after_kill`]), and one corpse
//! after another while it rests ([`cut`]), unless the player said no. After a
//! kill it makes a second attempt while a corpse still waits, so that what it
//! missed goes down again by itself and never piles up (ticket 0654).
//! Each attempt says what came of it ([`Event::Butchered`]).

use std::cmp::Reverse;

use crate::combat::Fight;
use crate::content::kinds::action::Input;
use crate::event::{Event, Sink};
use crate::gear::{Rack, Work};
use crate::ids::{ActionId, CreatureId, ItemId, ToolKind};
use crate::mods::{self, Gathered};
use crate::sim::Sim;
use crate::state::{Rarity, Until};
use crate::units::{Chance, Steps};
use crate::work::plan::{self, Plan};
use crate::work::{self, Job, check};

/// The least chance at which the character cuts a corpse by itself: under it
/// the corpse is left for when the skill is higher.
pub const LEAST: Chance = Chance(250_000_000);

/// The most attempts after one kill: the corpse just left, and one more while
/// any waits. With one alone every miss would lie there for good.
pub const AFTER_KILL: u32 = 2;

/// Whether the character has ever held what `action` cuts.
#[must_use]
pub fn met(sim: &Sim, action: ActionId) -> bool {
    let known = |input: &Input| match *input {
        Input::Item { item, .. } => {
            sim.world.records.things.contains_key(&item)
                || sim.world.bank.stacks_of(item).next().is_some()
        }
        Input::Tag { .. } => true,
    };
    sim.content.actions.get(action).inputs.iter().all(known)
}

/// The corpses that wait for the character to cut them: not the rare ones, nor
/// those locked, which are the player's to use.
#[must_use]
pub fn waiting(sim: &Sim) -> u64 {
    let cuts = sim.content.cuts.iter();
    let kinds = cuts.flat_map(|&cut| &sim.content.actions.get(cut).inputs);
    let kinds = kinds.filter_map(|input| match *input {
        Input::Item { item, .. } => Some(item),
        Input::Tag { .. } => None,
    });
    let stacks = kinds.flat_map(|item| sim.world.bank.stacks_of(item));
    let stacks = stacks.filter(|(key, stack)| key.rarity == Rarity::Common && !stack.locked);
    stacks.map(|(_, stack)| stack.count).sum()
}

/// The cut the character makes by itself: of the kinds of corpse it holds and
/// has room to cut, the one with the best chance, then the lowest id.
#[must_use]
pub fn best(sim: &Sim) -> Option<ActionId> {
    next(sim).map(|plan| plan.action)
}

/// The plan of the [`best`] cut. Looked for at every kill, so the chances come first,
/// from bonuses gathered once, and only the likeliest is planned until one can be done.
fn next(sim: &Sim) -> Option<Plan> {
    let (content, world) = (&*sim.content, &sim.world);
    let kinds = sim.content.cuts.iter().copied().filter(|&cut| {
        let held = |input: &Input| match *input {
            Input::Item { item, .. } => sim.world.bank.stacks_of(item).any(|(_, s)| s.count > 0),
            Input::Tag { .. } => true,
        };
        sim.content.actions.get(cut).inputs.iter().all(held)
    });
    let mut kinds = kinds.peekable();
    kinds.peek()?;
    let lasting: Vec<_> = mods::lasting(content, world).collect();
    let mut rack: Option<(ToolKind, Rack<'_>)> = None;
    let chances = kinds.map(|action| {
        let def = content.actions.get(action);
        let hand = def.tool.as_ref().and_then(|tool| {
            if rack.as_ref().is_none_or(|(kind, _)| *kind != tool.kind) {
                rack = Some((tool.kind, Rack::of(content, &world.bank, tool.kind)));
            }
            let (_, rack) = rack.as_ref()?;
            let (id, ql) = rack.used(world, Work::At(action))?;
            Some(check::in_hand(content, &world.bank, id, ql))
        });
        let with = (def, hand.map(|hand| hand.instance));
        let help = Gathered::beside(lasting.clone(), content, world, with);
        let odds = plan::odds((content, world), action, hand, def.difficulty, &help);
        (odds.chance, action)
    });
    let mut chances: Vec<(Chance, ActionId)> = chances.filter(|&(c, _)| c >= LEAST).collect();
    // Of equal ones the first stays the first.
    chances.sort_by_key(|&(chance, _)| Reverse(chance));
    let mut plans = chances
        .into_iter()
        .filter_map(|(_, action)| sim.plan(action, None).ok());
    plans.find(|plan| plan.missing.is_empty())
}

/// The steps from a kill of `creature` to the next foe, on average: its `respawn`,
/// or the cuts of its corpse if they take longer. A miss leaves the corpse for a
/// second cut after a later kill, so a kill has one cut or two ([`AFTER_KILL`]).
#[must_use]
pub fn waits(sim: &Sim, creature: CreatureId, respawn: u32) -> u32 {
    if sim.world.settings.no_butcher {
        return respawn;
    }
    let content = &sim.content;
    let loot = content.loot.get(content.creatures.get(creature).loot);
    let left = |input: &Input| match *input {
        Input::Item { item, .. } => loot.always.iter().any(|row| row.item == item),
        Input::Tag { .. } => false,
    };
    let mut cuts = content.cuts.iter().copied().filter(|&action| {
        content.actions.get(action).inputs.iter().all(left) && sim.unlocked(action)
    });
    let plan = cuts.find_map(|action| sim.plan(action, None).ok());
    let Some(plan) = plan.filter(|plan| plan.chance >= LEAST) else {
        return respawn;
    };
    let one = respawn.max(plan.steps);
    let two = respawn.max(plan.steps.saturating_mul(AFTER_KILL));
    // A corpse takes 1 / chance cuts: what is over one is the part of the kills
    // with a second.
    let chance = plan.chance.0.clamp(1, Chance::ONE.0);
    let again = u64::from((Chance::ONE.0 - chance).min(chance));
    let more = u64::from(two - one) * again / u64::from(chance);
    one.saturating_add(u32::try_from(more).unwrap_or(u32::MAX))
}

/// What is butchered passes through here to `to`, noting what came in.
struct Noted<'a> {
    to: &'a mut dyn Sink,
    success: bool,
    got: Vec<(ItemId, u64)>,
}

impl Sink for Noted<'_> {
    fn push(&mut self, e: Event) {
        match &e {
            Event::Got { key, count, .. } => self.got.push((key.item, *count)),
            Event::Completed { success, .. } => self.success = *success,
            _ => {}
        }
        self.to.push(e);
    }

    fn now(&mut self, now: Steps) {
        self.to.now(now);
    }
}

/// The cuts after a kill in the fight under way, [`AFTER_KILL`] at most; says
/// the steps they take.
pub(crate) fn after_kill(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) -> u32 {
    let mut steps = 0u32;
    for _ in 0..AFTER_KILL {
        match cut(sim, fight, sink) {
            0 => break,
            more => steps = steps.saturating_add(more),
        }
    }
    steps
}

/// One attempt at the [`best`] cut, now, between the foes of `fight`, which
/// counts it; says the steps it takes: 0 when there is none, or the player
/// said no.
pub(crate) fn cut(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) -> u32 {
    if sim.world.settings.no_butcher {
        return 0;
    }
    let Some(plan) = next(sim) else {
        return 0;
    };
    let action = plan.action;
    let job = Job {
        action,
        target: None,
        until: Until::Forever,
    };
    let mut noted = Noted {
        to: sink,
        success: false,
        got: Vec::new(),
    };
    let Ok(done) = work::once_as(sim, (job, plan), None, &mut noted) else {
        return 0;
    };
    let Noted { success, got, .. } = noted;
    fight.cut = fight.cut.saturating_add(success.into());
    sink.push(Event::Butchered {
        action,
        success,
        got,
    });
    done.plan.steps
}
