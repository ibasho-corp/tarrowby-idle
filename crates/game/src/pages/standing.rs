//! What the player has and can do ([`Standing`]): what the answers of a page
//! that asks the rules about hundreds of recipes rest on. Such a page keeps
//! its answer with the standing it was worked out from, and asks again when
//! that changes (at each attempt's end, say), not at every frame.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rules::content::Content;
use rules::kitchen;
use rules::state::World;
use rules::{InstanceId, Sim};

/// Whatever of a world can change what can be made of what there is.
#[derive(Clone, Debug)]
pub struct Standing {
    content: Arc<Content>,
    bank: rules::state::Bank,
    equipped: BTreeMap<rules::ids::SlotId, InstanceId>,
    settings: rules::state::PlaySettings,
    projects: rules::projects::Projects,
    tracks: rules::tracks::Tracks,
    upgrades: BTreeSet<String>,
    /// Every skill's whole points: what a requirement asks.
    levels: Vec<u8>,
    /// How many hidden recipes are found.
    found: usize,
}

/// Every skill's whole points.
fn levels(world: &World) -> impl Iterator<Item = u8> {
    world.skills.iter().map(|points| points.whole())
}

/// How many hidden recipes `sim`'s player has found.
fn found(sim: &Sim) -> usize {
    let hidden = sim.content.kitchen.hidden.iter();
    hidden
        .filter(|&&id| kitchen::knows(&sim.content, &sim.world, id))
        .count()
}

impl Standing {
    /// That of `sim`'s world now.
    pub fn of(sim: &Sim) -> Standing {
        let world = &sim.world;
        Standing {
            content: sim.content.clone(),
            bank: world.bank.clone(),
            equipped: world.equipped.clone(),
            settings: world.settings.clone(),
            projects: world.projects.clone(),
            tracks: world.tracks.clone(),
            upgrades: world.upgrades.clone(),
            levels: levels(world).collect(),
            found: found(sim),
        }
    }

    /// Whether it is still that of `sim`'s world.
    pub fn holds(&self, sim: &Sim) -> bool {
        let world = &sim.world;
        Arc::ptr_eq(&self.content, &sim.content)
            && self.levels.iter().copied().eq(levels(world))
            && self.bank == world.bank
            && self.equipped == world.equipped
            && self.settings == world.settings
            && self.projects == world.projects
            && self.tracks == world.tracks
            && self.upgrades == world.upgrades
            && self.found == found(sim)
    }
}

/// An answer kept with the question `Q` it is to and the standing it was
/// worked out in.
#[derive(Clone, Debug)]
pub struct Kept<Q, A>(Option<(Q, Standing, A)>);

impl<Q, A> Default for Kept<Q, A> {
    fn default() -> Self {
        Kept(None)
    }
}

/// What is kept is never news: two states of a page are the same whatever
/// they have worked out.
impl<Q, A> PartialEq for Kept<Q, A> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<Q, A> Eq for Kept<Q, A> {}

impl<Q: PartialEq, A> Kept<Q, A> {
    /// The answer to `to` in `sim`'s world, if it is kept.
    pub fn get(&self, to: &Q, sim: &Sim) -> Option<&A> {
        let (asked, standing, answer) = self.0.as_ref()?;
        (asked == to && standing.holds(sim)).then_some(answer)
    }

    /// Keeps the answer to `to`: `work`s it out unless it is kept already.
    pub fn keep(&mut self, to: Q, sim: &Sim, work: impl FnOnce() -> A) {
        if self.get(&to, sim).is_none() {
            self.0 = Some((to, Standing::of(sim), work()));
        }
    }
}

#[cfg(test)]
mod tests {
    use rules::content::fixtures;
    use rules::state::Rarity;
    use rules::units::{Pts, Ql};

    use super::*;

    #[test]
    fn an_answer_is_kept_until_what_it_rests_on_changes() {
        let mut sim = Sim::new(fixtures::with_food(), 1);
        let mut kept: Kept<u8, u32> = Kept::default();
        let mut asked = 0;
        let mut ask = |sim: &Sim, to: u8| {
            kept.keep(to, sim, || {
                asked += 1;
                asked
            });
            *kept.get(&to, sim).unwrap()
        };
        assert_eq!((ask(&sim, 1), ask(&sim, 1), ask(&sim, 2)), (1, 1, 2));
        // Time and part of a point change nothing.
        sim.world.now.0 += 60;
        sim.world.skills[0] = Pts(sim.world.skills[0].0 + 1);
        assert_eq!(ask(&sim, 2), 2);
        sim.world.skills[0] = Pts::points(50);
        assert_eq!(ask(&sim, 2), 3);
        let nuts = sim.content.items.find("nuts").unwrap().0;
        sim.world.bank.put(nuts, Rarity::Common, 1, Ql::MAX);
        assert_eq!((ask(&sim, 2), ask(&sim, 2)), (4, 4));
    }
}
