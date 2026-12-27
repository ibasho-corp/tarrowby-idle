//! Cheats, for tests, play.ron and the tools only (feature `cheats`): a
//! player's build never has them. Ticket 0204 fills them.

use serde::{Deserialize, Serialize};

use crate::event::{Event, Sink};
use crate::hunt;
use crate::ids::{CreatureId, ItemId, SkillId};
use crate::pets;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Instance, Rarity, StackKey};
use crate::units::{Coins, Pts, Ql, Steps, Wounds};
use crate::{caskets, veins};

/// What a test or a tool asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheatCmd {
    /// Puts `count` of `item` at quality `ql` (clamped to the made range)
    /// in the bank: a stack, or one instance each.
    Grant {
        /// The item.
        item: ItemId,
        /// How many.
        count: u32,
        /// Their quality.
        ql: Ql,
    },
    /// Sets a skill's points (at most 100).
    SetSkill {
        /// The skill.
        skill: SkillId,
        /// Its points.
        to: Pts,
    },
    /// Brings `skill`'s pet.
    Pet(SkillId),
    /// Counts this much time as worked in a skill.
    Worked {
        /// The skill.
        skill: SkillId,
        /// How much.
        steps: Steps,
    },
    /// Takes away what is worn: a world from before there was any.
    Disarm,
    /// Gives the bank this many slots.
    Slots(u16),
    /// Gives this much Rested.
    Rested(Steps),
    /// A seasoned fighter: every skill at 78 or more, 300 kills of every
    /// creature, the first place's great beast beaten and the second's here,
    /// hurt.
    Hunter,
    /// Makes the job under way the lucky one: it works and gives this tier.
    Lucky(Rarity),
    /// Puts `count` of `item` in the bank as they are described: their
    /// rarity and, for instances, the best they were, which no grant gives.
    Stock {
        /// The item.
        item: ItemId,
        /// Their rarity.
        rarity: Rarity,
        /// How many.
        count: u32,
        /// Their quality.
        ql: Ql,
        /// The best an instance was, if that is above `ql`.
        best: Ql,
    },
    /// Opens a vein of the first ores, each partly mined, as if some were found
    /// before.
    Veins,
    /// Gives two of each casket that work turns up, and follows a map.
    Treasure,
    /// A goblin camp where the character fights, of strength 0 to 2; 3 for
    /// one of each chest of that place.
    Camp(u8),
    /// This great beast turns up.
    Beast(CreatureId),
    /// This many lessons in every skill, each at 50 at least, and 300
    /// gold, or 10 where there are some.
    Lessons(u32),
}

/// What [`CheatCmd::Disarm`] does.
fn disarm(sim: &mut Sim) {
    for id in std::mem::take(&mut sim.world.equipped).into_values() {
        sim.world.bank.instances.remove(&id);
    }
}

/// What [`CheatCmd::Hunter`] does.
fn hunter(sim: &mut Sim, sink: &mut dyn Sink) {
    let world = &mut sim.world;
    for points in &mut world.skills {
        *points = (*points).max(Pts::points(78));
    }
    let kills = sim.content.creatures.iter().map(|(c, _)| (c, 300));
    world.records.kills.extend(kills);
    let mut areas: Vec<_> = sim.content.areas.iter().map(|(_, def)| def).collect();
    areas.sort_by_key(|def| def.level());
    let mut beasts = areas.iter().filter_map(|def| def.beasts.first());
    let (first, second) = (beasts.next(), beasts.next());
    if let Some(&(beast, _)) = first {
        world.hunt.beasts.entry(beast).or_default().beaten = 2;
    }
    if let Some(&(beast, _)) = second.or(first) {
        let known = world.hunt.beasts.entry(beast).or_default();
        (known.wounds, known.left_at) = (Wounds(250 * Wounds::SCALE), world.now);
        // Its place is one of the content's.
        let _ = hunt::uniques::cheat(sim, beast, sink);
    }
}

/// Applies `cmd`: an id this content doesn't have is `Unknown`, and a grant
/// that doesn't fit is `BankFull`.
pub(crate) fn apply(sim: &mut Sim, cmd: &CheatCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        CheatCmd::Grant { item, count, ql } => {
            let content = sim.content.clone();
            if item.0 >= content.items.len() {
                return Err(Refusal::Unknown);
            }
            let ql = ql.clamp(Ql::MIN_MADE, Ql::MAX);
            let bank = &sim.world.bank;
            let fits = if content.items.get(item).stack {
                bank.has_room_for(
                    &content,
                    StackKey {
                        item,
                        rarity: Rarity::Common,
                        tier: bank.tier_of(item, ql),
                    },
                )
            } else {
                bank.has_room_for_instances(&content, u64::from(count))
            };
            if !fits {
                return Err(Refusal::BankFull);
            }
            let first = sim.world.next_instance;
            match sim.world.grant(&content, item, count, ql) {
                Some(key) => sink.push(Event::Got {
                    key,
                    count: u64::from(count),
                    ql,
                }),
                None => {
                    for n in first..sim.world.next_instance {
                        sink.push(Event::Made {
                            instance: crate::ids::InstanceId(n),
                            item,
                            ql,
                        });
                    }
                }
            }
            Ok(())
        }
        CheatCmd::SetSkill { skill, to } => {
            let Some(points) = sim.world.skills.get_mut(usize::from(skill.0)) else {
                return Err(Refusal::Unknown);
            };
            *points = to.min(Pts::MAX);
            Ok(())
        }
        CheatCmd::Pet(skill) => pet(sim, skill, sink),
        CheatCmd::Worked { skill, steps } => worked(sim, skill, steps),
        CheatCmd::Slots(slots) => {
            sim.world.bank.slots = sim.world.bank.slots.max(slots);
            Ok(())
        }
        CheatCmd::Hunter => {
            hunter(sim, sink);
            Ok(())
        }
        CheatCmd::Lessons(n) => {
            for skill in crate::lessons::can_rise(&sim.content) {
                let points = &mut sim.world.skills[usize::from(skill.0)];
                *points = (*points).max(Pts::points(50));
                sim.world.lessons.learned.insert(skill, n);
            }
            sim.world.lessons.learned.retain(|_, n| *n > 0);
            sim.world.coins = Coins(if n == 0 { 3_000_000 } else { 100_000 });
            Ok(())
        }
        CheatCmd::Disarm => {
            disarm(sim);
            Ok(())
        }
        CheatCmd::Veins => {
            veins::cheat(sim);
            Ok(())
        }
        CheatCmd::Treasure => {
            caskets::cheat(sim, sink);
            Ok(())
        }
        CheatCmd::Camp(what) => hunt::camps::cheat(sim, what, sink),
        CheatCmd::Beast(creature) => hunt::uniques::cheat(sim, creature, sink),
        CheatCmd::Rested(steps) => {
            sim.world.buffs.rest(steps);
            Ok(())
        }
        CheatCmd::Lucky(tier) => crate::rarity::force(sim, tier),
        CheatCmd::Stock {
            item,
            rarity,
            count,
            ql,
            best,
        } => stock(sim, (item, rarity), count, (ql, best)),
    }
}

/// Brings `skill`'s pet, if it has one that hasn't come.
fn pet(sim: &mut Sim, skill: SkillId, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let had = sim.world.pets.found.contains_key(&skill);
    if had || !sim.content.pets.contains_key(&skill) {
        return Err(Refusal::Unknown);
    }
    pets::join(sim, skill, sink);
    Ok(())
}

/// Counts `steps` as worked in `skill`.
fn worked(sim: &mut Sim, skill: SkillId, steps: Steps) -> Result<(), Refusal> {
    if skill.0 >= sim.content.skills.len() {
        return Err(Refusal::Unknown);
    }
    let worked = sim.world.pets.worked.entry(skill).or_default();
    *worked = worked.plus(steps.0);
    Ok(())
}

/// Puts things in the bank as they are described ([`CheatCmd::Stock`]).
fn stock(
    sim: &mut Sim,
    (item, rarity): (ItemId, Rarity),
    count: u32,
    (ql, best): (Ql, Ql),
) -> Result<(), Refusal> {
    if item.0 >= sim.content.items.len() {
        return Err(Refusal::Unknown);
    }
    let ql = ql.clamp(Ql::MIN_MADE, Ql::MAX);
    let world = &mut sim.world;
    if sim.content.items.get(item).stack {
        let tier = world.bank.tier_of(item, ql);
        if !world
            .bank
            .has_room_for(&sim.content, StackKey { item, rarity, tier })
        {
            return Err(Refusal::BankFull);
        }
        world.bank.put(item, rarity, u64::from(count), ql);
        return Ok(());
    }
    if !world
        .bank
        .has_room_for_instances(&sim.content, u64::from(count))
    {
        return Err(Refusal::BankFull);
    }
    for _ in 0..count {
        let id = world.new_instance();
        let mut made = Instance::new(item, ql);
        made.rarity = rarity;
        made.best = best.clamp(ql, Ql::MAX);
        world.bank.instances.insert(id, made);
    }
    Ok(())
}
