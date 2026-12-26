//! What makes all skill gained more, by name (ticket 0693): the meal, Rested, the
//! skill's lessons, and each thing at home or worn. The rules multiply by
//! `body::gain_mults`, which fights, work, medicine and the ranch share; this names its parts, and what it
//! can't name it still counts ([`From::Rest`]), so the parts always come to the whole.

use crate::command::Holding;
use crate::content::Content;
use crate::ids::SkillId;
use crate::state::World;
use crate::units::{Mult, apply_mults};
use crate::{body, buffs, gear, home, lessons, mods};

/// Where some of the skill gained comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// The meal the character is on.
    Meal,
    /// Rested.
    Rested,
    /// The lessons learned in the skill, which `gain::award` counts.
    Lessons,
    /// A thing at home, or worn.
    Thing(Holding),
    /// All else: pets, roads, whole sets.
    Rest,
}

/// Each source of more of `skill` now, with the share it adds. The things and the
/// rest are added up, then the meal, Rested, the lessons and they multiply.
#[must_use]
pub fn parts(content: &Content, world: &World, skill: SkillId) -> Vec<(From, i64)> {
    let over = |m: Mult| i64::from(m.0) - i64::from(Mult::SCALE);
    let home = home::best(content, &world.bank).into_values();
    let home = home.map(|thing| (thing.what, mods::share_by(thing.gives(), mods::gains)));
    let worn = gear::in_use(content, world).filter_map(|id| {
        let own = gear::own_mods(content, world.bank.instances.get(&id)?);
        Some((Holding::Instance(id), mods::share_by(own, mods::gains)))
    });
    let things: Vec<_> = home.chain(worn).collect();
    let named: i64 = things.iter().map(|(_, by)| by).sum();
    let rest = over(mods::gain(content, world)) - named;
    let things = things.into_iter().map(|(what, by)| (From::Thing(what), by));
    let mut all = vec![
        (From::Meal, i64::from(body::gives(content, world).gain.0)),
        (From::Rested, over(buffs::gain(content, world))),
        (
            From::Lessons,
            lessons::share(content, world, skill).0.into(),
        ),
    ];
    all.extend(things);
    all.push((From::Rest, rest));
    all.retain(|(_, by)| *by != 0);
    all
}

/// What all of it multiplies the gain of `skill` by.
#[must_use]
pub fn whole(content: &Content, world: &World, skill: SkillId) -> Mult {
    let all = body::gain_mults(content, world);
    let by = apply_mults(u64::from(Mult::SCALE), &all);
    let by = lessons::with(content, world, skill, by.into());
    Mult(u32::try_from(by).unwrap_or(u32::MAX))
}
