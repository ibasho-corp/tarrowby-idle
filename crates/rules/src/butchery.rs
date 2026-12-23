//! Butchery (`docs/design/combat.md` §11, ticket 0330): cutting up the
//! corpses kills leave.
//!
//! A corpse is a stacking item with the tag `corpse`, a drop as any other,
//! kept with the food (`content::pantry`), so there is no limit to how many
//! wait. A `Butcher` action cuts one kind of corpse in the action engine, as
//! a `Make` does; a miss keeps the corpse (its `fail_consumes` is 0). In a
//! fight the character makes one attempt after each kill, and one after
//! another while it rests ([`cut`]), unless the player said no.

use crate::content::kinds::action::{ActionKind, Input};
use crate::event::Sink;
use crate::ids::ActionId;
use crate::sim::Sim;
use crate::state::Until;
use crate::units::Chance;
use crate::work::{self, Job};

/// The least chance at which the character cuts a corpse by itself: under it
/// the corpse waits for a better hand.
pub const LEAST: Chance = Chance(250_000_000);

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

/// The cut the character makes by itself: of the kinds of corpse it holds and
/// has room to cut, the one with the best chance, then the lowest id.
#[must_use]
pub fn best(sim: &Sim) -> Option<ActionId> {
    let kinds = sim.content.actions.iter();
    let kinds = kinds.filter(|(_, def)| {
        let held = |input: &Input| match *input {
            Input::Item { item, .. } => sim.world.bank.stacks_of(item).any(|(_, s)| s.count > 0),
            Input::Tag { .. } => true,
        };
        def.kind == ActionKind::Butcher && def.inputs.iter().all(held)
    });
    let open = kinds.filter_map(|(action, _)| {
        let plan = sim.plan(action, None).ok()?;
        (plan.missing.is_empty() && plan.chance >= LEAST).then_some((plan.chance, action))
    });
    open.reduce(|best, next| if next.0 > best.0 { next } else { best })
        .map(|(_, action)| action)
}

/// One attempt at the [`best`] cut, now, beside whatever the character does;
/// says the steps it takes: 0 when there is none, or the player said no.
pub(crate) fn cut(sim: &mut Sim, sink: &mut dyn Sink) -> u32 {
    if sim.world.settings.no_butcher {
        return 0;
    }
    let Some(action) = best(sim) else {
        return 0;
    };
    let job = Job {
        action,
        target: None,
        until: Until::Forever,
    };
    let done = work::once(sim, job, None, sink);
    done.map_or(0, |done| done.plan.steps)
}
