//! What a trap is worth in the game's own fights (ticket 0737), kind by kind and place
//! by place: it helps clearly in a hard fight, and makes no Deadly foe an easy one.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows what each trap saves"
)]

mod fighter;

use std::sync::Arc;

use fighter::{FIGHTERS, armed, content, item};
use rules::combat::pace;
use rules::combat::threat::{Threat, threat, trapped};
use rules::combat::trap::Traps;
use rules::combat::{CombatEvent, FightCmd};
use rules::content::kinds::item::TrapDef;
use rules::save::{self, SaveFile, SaveMeta};
use rules::{Command, Content, CreatureId, Event, Pts, Ql, Sim, Sink};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};

/// How long each fights.
const HOURS: u32 = 48;

/// What the fights with one creature came to: the wounds it dealt and the kills of it.
struct Told {
    foe: CreatureId,
    there: bool,
    wounds: u64,
    kills: u64,
    /// The raw points each skill got.
    taught: Vec<u64>,
}

impl Told {
    /// The wounds a kill cost, in percent of the flee line.
    fn cost(&self, sim: &Sim) -> u64 {
        let line = u64::from(sim.content.tuning.combat.flee_at.0);
        self.wounds * 100 / line / self.kills.max(1)
    }
}

impl Sink for Told {
    fn push(&mut self, event: Event) {
        match event {
            Event::Combat(CombatEvent::Spawned { creature, .. }) => {
                self.there = creature == self.foe;
            }
            Event::Combat(CombatEvent::Struck { damage, .. }) if self.there => {
                self.wounds += u64::from(damage.0);
            }
            Event::Combat(CombatEvent::Killed { .. }) if self.there => self.kills += 1,
            _ => {}
        }
    }
}

/// [`HOURS`] of the fighter against `foe`, `trap` set for each.
fn hours(sim: &Sim, (area, foe): (&str, CreatureId), trap: Option<&str>) -> Told {
    let mut sim = sim.clone();
    let content = sim.content.clone();
    if let Some(trap) = trap {
        let trap = item(&content, trap);
        let level = sim.world.skills[0].whole();
        let ql = Ql(u32::from(level).clamp(15, 90) * Ql::SCALE);
        sim.world.grant(&content, trap, 9_000, ql);
        let set = sim.apply(&Command::Fight(FightCmd::Trap(Some(trap))));
        assert!(set.is_ok(), "{set:?}");
    }
    let area = content.areas.find(area);
    let area = area.unwrap_or_else(|| panic!("no such place")).0;
    let creature = Some(foe);
    let engage = Command::Fight(FightCmd::Engage { area, creature });
    let mut told = Told {
        foe,
        there: false,
        wounds: 0,
        kills: 0,
        taught: vec![0; sim.world.skills.len()],
    };
    let skills = sim.world.skills.clone();
    for _ in 0..HOURS * 360 {
        // Beaten back too often, it would go for an easier one. The dead can't.
        let _ = sim.apply_to(&engage, &mut told);
        let steps = 10 * 60;
        let passed = sim.apply_to(&Command::Advance { steps }, &mut told);
        assert!(passed.is_ok(), "{passed:?}");
        for (all, (now, was)) in told
            .taught
            .iter_mut()
            .zip(sim.world.skills.iter().zip(&skills))
        {
            *all += u64::from(now.0 - was.0);
        }
        sim.world.skills.clone_from(&skills);
    }
    told
}

#[test]
fn a_trap_helps_clearly_and_makes_no_deadly_foe_easy() {
    let Some(content) = content() else {
        return;
    };
    let mut saved = [(0, 0); 3];
    for (who, metal) in FIGHTERS.iter().zip([
        "iron",
        "iron",
        "iron",
        "steel",
        "steel",
        "steel",
        "sky_steel",
        "sky_steel",
    ]) {
        let sim = armed(&content, who, 11);
        let (_, area) = content.areas.find(who.1).expect("the place");
        let hardest = area.foes.iter().filter(|(_, weight)| *weight > 0);
        let hardest = hardest.max_by_key(|(foe, _)| rules::combat::cost(&sim, *foe, None));
        let foe = hardest.expect("a foe").0;
        let name = &content.creatures.get(foe).id;
        let is = threat(&sim, foe, None).expect("a weapon");
        let bare = hours(&sim, (who.1, foe), None);
        let was = bare.cost(&sim).max(1);
        println!("{:>3} {name} {is:?}: a kill costs {was}%", who.0);
        for (at, kind) in ["spike", "jaw", "net"].into_iter().enumerate() {
            let with = hours(&sim, (who.1, foe), Some(&format!("{kind}_trap_{metal}")));
            let costs = with.cost(&sim);
            println!(
                "      {kind} {metal}: {costs}%, {} kills for {}",
                with.kills, bare.kills
            );
            // Each is worth its use in every fight that can be won.
            assert!(with.kills == 0 || costs < was, "{name}: {kind} {metal}");
            saved[at].0 += costs * 100 / was;
            saved[at].1 += 1;
            assert!(
                is != Threat::Deadly || Threat::of(costs) >= Threat::Hard,
                "{name} is easy with {kind}"
            );
        }
    }
    for (all, n) in saved {
        let mean = all / n;
        println!("a kill costs {mean}% of what it did");
        assert!((60..=90).contains(&mean), "{mean}% on average");
    }
}

/// Fighters of the levels at which the traps of each metal are made: which one of
/// [`FIGHTERS`] each is armed as, and the metal.
const MAKERS: [(u32, usize, &str); 3] = [(12, 1, "iron"), (38, 3, "steel"), (78, 6, "sky_steel")];

/// A fighter of `level` and the middle one of the creatures there are for it that are
/// `is` to it: armed as `own` of [`FIGHTERS`], else as a poorer one, else as a better.
fn meets(
    content: &Arc<Content>,
    (level, own): (u32, usize),
    is: Threat,
) -> (Sim, (&str, CreatureId)) {
    let rows = (0..=own).rev().chain(own + 1..FIGHTERS.len());
    let found = rows.into_iter().find_map(|row| {
        let mut who = FIGHTERS[row];
        who.0 = level;
        let sim = armed(content, &who, 11);
        let mut foes = Vec::new();
        for (area, def) in content.areas.iter() {
            for &(foe, weight) in &def.foes {
                let open = rules::combat::engageable(&sim, area, Some(foe)).is_ok();
                if weight > 0 && open && threat(&sim, foe, None) == Some(is) {
                    foes.push((def.id.as_str(), foe));
                }
            }
        }
        foes.sort_by_key(|(_, foe)| rules::combat::cost(&sim, *foe, None));
        let middle = *foes.get(foes.len() / 2)?;
        Some((sim, middle))
    });
    found.unwrap_or_else(|| panic!("nothing is {is:?} at {level}"))
}

/// Every trap of the player's level takes a tenth off what a kill of a Fair
/// or a Hard creature costs, in time or in wounds. Each is the best at one thing: a net keeps off the most wounds in a short fight, jaws in a long one, and
/// spikes make a long one the shortest (ticket 0777).
#[test]
fn each_trap_is_the_best_at_something() {
    let Some(content) = content() else {
        return;
    };
    let kinds = ["spike", "jaw", "net"];
    for is in [Threat::Fair, Threat::Hard] {
        // The shares of the time and of the wounds, added up over the levels.
        let mut all = [(0, 0); 3];
        for (level, own, metal) in MAKERS {
            let (sim, foe) = meets(&content, (level, own), is);
            let name = &content.creatures.get(foe.1).id;
            // Seconds and hundredths of a wound, a kill.
            let costs = |told: &Told| {
                let kills = told.kills.max(1);
                let wounds = told.wounds / kills / u64::from(Ql::SCALE / 100);
                (u64::from(HOURS) * 3_600 / kills, wounds)
            };
            let bare = costs(&hours(&sim, foe, None));
            println!("{level} {is:?} {name}: {} s, {} wounds", bare.0, bare.1);
            for (kind, all) in kinds.iter().zip(&mut all) {
                let trap = format!("{kind}_trap_{metal}");
                let with = costs(&hours(&sim, foe, Some(&trap)));
                let share = (with.0 * 1_000 / bare.0, with.1 * 1_000 / bare.1.max(1));
                println!(
                    "   {kind:>5}: {} s, {} wounds, {share:?} of 1,000",
                    with.0, with.1
                );
                // A net is for short fights: in a long one it does a little less.
                let long = is == Threat::Hard && *kind == "net";
                let most = if long { 920 } else { 900 };
                assert!(share.0.min(share.1) <= most, "{name}: {kind} {share:?}");
                *all = (all.0 + share.0, all.1 + share.1);
            }
        }
        let [spike, jaw, net] = all;
        if is == Threat::Fair {
            assert!(net.1 < jaw.1.min(spike.1), "{all:?}");
        } else {
            assert!(jaw.1 < net.1.min(spike.1), "{all:?}");
            assert!(spike.0 < net.0.min(jaw.0), "{all:?}");
        }
    }
}

/// The rating and the skill an hour the pages tell count the trap set, and are what the
/// fights come to: for a Fair, a Hard and a Deadly foe.
#[test]
fn the_rating_and_the_skill_an_hour_told_count_the_trap() {
    let Some(content) = content() else {
        return;
    };
    let fighting = content.tuning.combat.fighting.expect("the skill");
    for is in [Threat::Fair, Threat::Hard, Threat::Deadly] {
        let found = FIGHTERS[2..].iter().find_map(|who| {
            let sim = armed(&content, who, 11);
            let foes = &content.areas.find(who.1)?.1.foes;
            let own = |foe: &CreatureId| threat(&sim, *foe, None) == Some(is);
            let foe = foes.iter().map(|&(foe, _)| foe).find(own)?;
            Some((who, sim, foe))
        });
        let (who, sim, foe) = found.unwrap_or_else(|| panic!("no {is:?} one"));
        println!("{} {} {is:?}", who.0, content.creatures.get(foe).id);
        for kind in ["none", "spike", "jaw", "net"] {
            let metal = if who.0 < 33 { "iron" } else { "steel" };
            let id = (kind != "none").then(|| format!("{kind}_trap_{metal}"));
            let mut sim = sim.clone();
            if let Some(id) = &id {
                let trap = item(&content, id);
                let ql = Ql(who.0 * Ql::SCALE);
                sim.world.grant(&content, trap, 9_000, ql);
                sim.world.hunt.traps.item = Some(trap);
            }
            let hour = pace::an_hour(&sim, &[(foe, None, 1)]).expect("a weapon").0;
            let rated = trapped(&sim, foe, None).expect("a weapon");
            assert_eq!(threat(&sim, foe, None), Some(is), "the setting's own");
            let told = hours(&sim, (who.1, foe), id.as_deref());
            let each = |skill: usize| told.taught[skill] / u64::from(HOURS);
            for (skill, def) in content.skills.iter() {
                let got = each(usize::from(skill.0));
                if got > 0 {
                    println!("  {kind:>5} {}: {got} an hour", def.id);
                }
            }
            let costs = told.cost(&sim);
            let share = u64::from(hour) * 100 / each(usize::from(fighting.0)).max(1);
            println!("  {kind:>5} told {hour}, {share}%; {rated:?}, a kill costs {costs}%");
            assert!((75..=133).contains(&share), "{kind}: {share}% told");
            assert!(rated <= is, "{kind}");
        }
    }
}

/// A save from when Traps was a skill: its level is put aside and told of, the lessons in
/// it are paid back, all else is as it was, and no trap is set.
#[test]
fn a_save_with_the_old_traps_skill_loads() {
    let Some(content) = content() else {
        return;
    };
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.skills.fill(Pts::points(30));
    let was = sim.world.skills.clone();
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    let points = Pts::points(44).0;
    file.world.skills.insert("traps".to_owned(), points);
    file.world.lessons.insert("traps".to_owned(), 2);
    let loaded = save::from_text(content.clone(), &file.to_text());
    let (mut sim, meta, notes) = loaded.unwrap_or_else(|e| panic!("{e:?}"));
    let aside: Vec<_> = meta.orphans.keys().collect();
    assert_eq!(aside, ["skill:traps"]);
    assert_eq!(notes.cut.len(), 1, "{:?}", notes.cut);
    assert!(notes.lessons.0 > 0);
    assert_eq!(sim.world.skills, was);
    assert_eq!(sim.world.hunt.traps, Traps::default());
    // Saved again it is no skill's.
    let again = SaveFile::of(&sim, &made, &SaveMeta::default());
    assert!(!again.world.skills.contains_key("traps"));
    assert!(sim.apply(&Command::Advance { steps: 600 }).is_ok());
}

#[test]
fn a_better_metal_does_more() {
    let Some(content) = content() else {
        return;
    };
    for kind in ["spike", "jaw", "net"] {
        let does = ["iron", "steel", "sky_steel"].map(|metal| {
            let trap = item(&content, &format!("{kind}_trap_{metal}"));
            match content.items.get(trap).trap.expect("a trap") {
                TrapDef::Wounds(ql) => ql.0,
                TrapDef::Takes(share) | TrapDef::Slows(share) => share.0,
                TrapDef::Misses(n) => n,
            }
        });
        assert!(does.is_sorted_by(|a, b| a < b), "{kind}: {does:?}");
    }
}
