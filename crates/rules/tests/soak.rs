//! The soak (`docs/architecture.md` §14): a seeded player picks among
//! `legal_commands` 200 times, every pick must go through, two runs of
//! one seed end on one hash, and saving and reloading the world after
//! every command keeps its hash and changes nothing that follows (engine
//! ticket 2527 replaces it).

use rules::content::fixtures;
use rules::save::{LoadNotes, SaveMeta, from_text, to_text};
use rules::{Command, Sim};
use shuyi_core::TurnRules;
use shuyi_core::hash::StateHash;
use shuyi_core::made::{ContentHash, Made};
use shuyi_core::rng::SimRng;

/// Commands each soak plays.
const COMMANDS: usize = 200;

/// Plays `COMMANDS` picks of seed `seed` and says the hash after each;
/// with `reload`, each command plays on the world saved and loaded back
/// after the one before.
fn soak(seed: u64, reload: bool) -> Vec<StateHash> {
    let mut sim = Sim::new(fixtures::tiny(), seed);
    let made = Made::new("soak", ContentHash(sim.content.fingerprint));
    let mut meta = SaveMeta::default();
    let mut rng = SimRng::stream(seed, "soak");
    let mut hashes = Vec::with_capacity(COMMANDS);
    for i in 0..COMMANDS {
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
        let hash = sim.hash();
        if reload {
            let text = to_text(&sim, &made, &meta);
            let (back, back_meta, notes) = match from_text(sim.content.clone(), &text) {
                Ok(loaded) => loaded,
                Err(e) => panic!("seed {seed}, command {i}: the save doesn't load: {e:?}"),
            };
            assert_eq!(back.hash(), hash, "seed {seed}, command {i}: {command:?}");
            assert_eq!(notes, LoadNotes::default());
            sim = back;
            meta = back_meta;
        }
        hashes.push(hash);
    }
    hashes
}

#[test]
fn legal_play_always_goes_through_and_replays() {
    for seed in [1, 150, 0xdead_beef] {
        assert_eq!(
            soak(seed, false),
            soak(seed, false),
            "seed {seed} replayed differently"
        );
    }
}

#[test]
fn saving_and_reloading_after_every_command_changes_nothing() {
    for seed in [1, 150, 0xdead_beef] {
        assert_eq!(
            soak(seed, true),
            soak(seed, false),
            "seed {seed}: reloading changed the game"
        );
    }
}
