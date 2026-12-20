//! Combat on the game's own content (ticket 0208): the woodland edge,
//! fought with the starting hatchet, kills rats, trains the hatchet,
//! Normal fighting and Fighting, and fills the bank with drops.

use rules::combat::{CombatEvent, FightCmd};
use rules::state::Activity;
use rules::{Command, Event, Sim, Sink};

/// Counts the kills of one creature.
struct Kills(rules::CreatureId, u32);

impl Sink for Kills {
    fn push(&mut self, e: Event) {
        if let Event::Combat(CombatEvent::Killed { creature, .. }) = e
            && creature == self.0
        {
            self.1 += 1;
        }
    }
}

#[test]
fn the_woodland_edge_fought_with_a_hatchet_kills_rats_trains_and_drops() {
    let content = game::stages::own(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(content, 7);
    let c = &sim.content;
    let area = c
        .areas
        .names
        .get("woodland_edge")
        .expect("the woodland edge");
    let rat = c.creatures.names.get("large_rat").expect("the large rat");
    let skills: Vec<_> = ["hatchet", "normal_fighting", "fighting"]
        .map(|s| c.skills.names.get(s).expect("a combat skill"))
        .into();
    let stacks = sim.world.bank.stacks.len();
    let before = sim.world.clone();
    let (weapon, _) = rules::combat::weapon(c, &sim.world).expect("a weapon");
    let hatchet = c.items.names.get("hatchet").expect("the hatchet");
    assert_eq!(sim.world.bank.instances[&weapon].item, hatchet);
    let mut kills = Kills(rat, 0);
    sim.apply_to(
        &Command::Fight(FightCmd::Engage {
            area,
            creature: Some(rat),
        }),
        &mut kills,
    )
    .expect("engages");
    // Ten minutes, a second at a time, while the fight lasts.
    for _ in 0..600 {
        if !matches!(sim.world.activity, Activity::Fighting(_)) {
            break;
        }
        sim.apply_to(&Command::Advance { steps: 60 }, &mut kills)
            .expect("time passes");
    }
    assert!(kills.1 >= 3, "{} rats in ten minutes", kills.1);
    for s in skills {
        assert!(sim.world.skill(s) > before.skill(s), "{s:?} didn't rise");
    }
    assert!(sim.world.bank.stacks.len() > stacks, "no drops");
    assert_eq!(sim.world.coins, before.coins);
}
