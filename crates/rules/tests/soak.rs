//! The soak harness (`docs/architecture.md` §14), its skeleton: a seeded
//! player picks among `legal_commands` for a while, every pick must go
//! through, and two runs of one seed end on one hash. Ticket 0207 adds
//! saving and reloading the world after each command.

use rules::content::fixtures;
use rules::{Command, Sim};
use shuyi_core::TurnRules;
use shuyi_core::hash::StateHash;
use shuyi_core::rng::SimRng;

/// Commands each soak plays.
const COMMANDS: usize = 200;

/// Plays `COMMANDS` picks of seed `seed` and says the hash after each.
fn soak(seed: u64) -> Vec<StateHash> {
    let mut sim = Sim::new(fixtures::tiny(), seed);
    let mut rng = SimRng::stream(seed, "soak");
    let mut hashes = Vec::with_capacity(COMMANDS);
    for _ in 0..COMMANDS {
        let legal = sim.legal_commands();
        assert!(!legal.is_empty(), "nothing legal");
        let n = u32::try_from(legal.len()).unwrap_or(u32::MAX);
        let pick = usize::try_from(rng.next_u32() % n).unwrap_or(0);
        let mut command = legal[pick].clone();
        // Shorter waits than the bots' ten minutes, so work and choices mix.
        if let Command::Advance { steps } = &mut command {
            *steps = 1 + rng.next_u32() % *steps;
        }
        if let Err(refusal) = sim.apply(&command) {
            panic!("seed {seed}: legal {command:?} refused: {refusal:?}");
        }
        assert!(sim.world.skills.iter().all(|p| *p <= rules::Pts::MAX));
        hashes.push(sim.hash());
    }
    hashes
}

#[test]
fn legal_play_always_goes_through_and_replays() {
    for seed in [1, 150, 0xdead_beef] {
        assert_eq!(soak(seed), soak(seed), "seed {seed} replayed differently");
    }
}
