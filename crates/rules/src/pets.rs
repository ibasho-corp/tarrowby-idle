//! Pets (`docs/design/pets.md`, ticket 0235): the animal a skill may bring,
//! and the hours worked in each skill.
//!
//! Each hour worked in a skill has the same chance to bring its pet, until
//! the hour it is certain. One draw a skill says in which hour, and it comes
//! from the world's seed and the skill's id alone ([`due`]): it is stored
//! nowhere, moves no other luck, and is the same live, away and however time
//! is split. A pet that came gives its [`PetDef::mods`] for good.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;

use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::pet::{OldPet, PetDef};
use crate::event::{Event, Sink};
use crate::ids::{PetId, SkillId};
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{Activity, World};
use crate::time::Hooks;
use crate::units::{Chance, Dec, Mult, Steps};

/// The steps of an hour.
pub const HOUR: u64 = Steps::secs(3_600).0;

/// All the draws there can be: every `u32`.
const DRAWS: u64 = 1 << 32;

/// The most hours to a certain pet content may ask for.
const MOST_HOURS: u64 = 10_000;

/// The pets' numbers, as content writes them:
/// `Pets((one_in: 383, certain: "1080h", faster: "3%"))`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPets {
    /// One hour of this many brings the pet.
    pub one_in: u32,
    /// The time worked by which it has come for certain, in whole hours.
    pub certain: Dec<Steps>,
    /// How much faster it makes its skill's work.
    pub faster: Dec<Mult>,
}

/// The pets' numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PetsTuning {
    /// How much faster a pet makes its skill's work.
    pub faster: Mult,
    /// How many of all the draws still wait after each whole hour worked,
    /// from all of them at 0 to none at the last.
    waits: Vec<u64>,
}

impl PetsTuning {
    /// One hour in `one_in` brings a pet, certain after `hours` hours.
    #[must_use]
    pub fn new(one_in: u32, hours: u64, faster: Mult) -> PetsTuning {
        let one_in = u64::from(one_in.max(2));
        let mut waits = vec![DRAWS];
        let mut left = DRAWS;
        for _ in 1..hours.clamp(1, MOST_HOURS) {
            left = left * (one_in - 1) / one_in;
            waits.push(left);
        }
        waits.push(0);
        PetsTuning { faster, waits }
    }

    /// The time worked by which a pet has come for certain.
    #[must_use]
    pub fn certain(&self) -> Steps {
        let hours = u64::try_from(self.waits.len()).unwrap_or(1) - 1;
        Steps(hours * HOUR)
    }

    /// How many draws still wait after `hours` whole hours.
    fn waiting(&self, hours: u64) -> u64 {
        let at = usize::try_from(hours).unwrap_or(usize::MAX);
        self.waits.get(at).copied().unwrap_or(0)
    }

    /// The time worked at which the pet of `draw` comes, at least a step.
    #[must_use]
    pub fn due(&self, draw: u32) -> Steps {
        let draw = u64::from(draw);
        // The first is above every draw, so there is an hour before `after`.
        let after = self.waits.partition_point(|&w| w > draw).max(1);
        let hour = u64::try_from(after).unwrap_or(1) - 1;
        let (from, to) = (self.waiting(hour), self.waiting(hour + 1));
        let into = (from - 1 - draw) * HOUR / (from - to);
        Steps((hour * HOUR + into).max(1))
    }

    /// How many draws still wait after `worked`, evenly within an hour.
    fn waiting_at(&self, worked: Steps) -> u64 {
        let (from, to) = (
            self.waiting(worked.0 / HOUR),
            self.waiting(worked.0 / HOUR + 1),
        );
        from - (from - to) * (worked.0 % HOUR) / HOUR
    }

    /// The chance that a pet that hasn't come after `worked` comes in the
    /// next `more` of work. It is the odds of any player there, and says
    /// nothing of this one's draw.
    #[must_use]
    pub fn chance(&self, worked: Steps, more: Steps) -> Chance {
        let now = self.waiting_at(worked);
        if now == 0 {
            return Chance::ONE;
        }
        let then = self.waiting_at(worked.plus(more.0));
        let share = (now - then) * u64::from(Chance::ONE.0) / now;
        Chance(u32::try_from(share).unwrap_or(Chance::ONE.0))
    }
}

impl Default for PetsTuning {
    fn default() -> PetsTuning {
        PetsTuning::new(383, 1_080, Mult(300))
    }
}

/// Builds `raw`, refusing odds and hours no pet can have.
pub fn resolve_tuning(raw: &RawPets, at: &Origin, cx: &mut Cx) -> PetsTuning {
    let hours = raw.certain.0.0.div_ceil(HOUR);
    if raw.one_in < 2 {
        cx.error(at, Some("one_in"), "pets: `one_in` must be 2 or more");
    }
    if hours > MOST_HOURS {
        let message = format!("pets: `certain` must be at most {MOST_HOURS} hours");
        cx.error(at, Some("certain"), message);
    }
    if raw.faster.0 > Mult(Mult::SCALE / 2) {
        cx.error(at, Some("faster"), "pets: `faster` must be at most 50%");
    }
    PetsTuning::new(raw.one_in, hours, raw.faster.0)
}

/// What the player asks of the pets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PetCmd {
    /// Shows the pet of this skill beside the work, or none. What a pet
    /// gives doesn't depend on it.
    Show(Option<SkillId>),
    /// Shows this pet of a skill that is no more.
    ShowOld(PetId),
}

/// A pet that has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    /// The world's time when it came.
    pub at: Steps,
    /// The time worked in its skill until then.
    pub after: Steps,
}

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pets {
    /// The time ever worked in each skill, whether it has a pet or not.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub worked: BTreeMap<SkillId, Steps>,
    /// The pets that came, by skill.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub found: BTreeMap<SkillId, Found>,
    /// The one shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<SkillId>,
    /// The pets that came by a skill that is no more. They stay.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub old: BTreeMap<PetId, Found>,
    /// The one of them shown, while `shown` is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_old: Option<PetId>,
}

impl Pets {
    /// The time worked in `skill`.
    #[must_use]
    pub fn worked(&self, skill: SkillId) -> Steps {
        self.worked.get(&skill).copied().unwrap_or_default()
    }

    /// The time worked in all skills.
    #[must_use]
    pub fn worked_in_all(&self) -> Steps {
        let all = self.worked.values();
        all.fold(Steps(0), |sum, one| sum.plus(one.0))
    }
}

/// What happened to a pet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum PetEvent {
    /// The pet of a skill came.
    Joined {
        /// The skill.
        skill: SkillId,
        /// The time worked in it until then.
        after: Steps,
    },
}

/// The skill being worked now, whose hours count: a job's own, and
/// Fighting for a fight.
#[must_use]
pub fn at_work(content: &Content, world: &World) -> Option<SkillId> {
    match &world.activity {
        Activity::Working(work) => Some(content.actions.get(work.action).skill),
        Activity::Fighting(_) => content.tuning.combat.fighting,
        Activity::Idle | Activity::Dead { .. } => None,
    }
}

/// The time worked in `pet`'s skill at which it comes to the world made
/// with `seed`.
#[must_use]
pub fn due(tuning: &PetsTuning, seed: u64, pet: &PetDef) -> Steps {
    tuning.due(SimRng::stream(seed, &pet.stream).next_u32())
}

/// Whether `skill`'s pet is worth telling of: its skill has work, or time
/// was spent in it, or it came.
#[must_use]
pub fn open(content: &Content, world: &World, skill: SkillId) -> bool {
    content.pets.contains_key(&skill)
        && (content.actions_of_skill.contains_key(&skill)
            || content.tuning.combat.fighting == Some(skill)
            || world.pets.worked.contains_key(&skill)
            || world.pets.found.contains_key(&skill))
}

/// The pet of a skill that is no more in place `id`.
#[must_use]
pub fn old(content: &Content, id: PetId) -> Option<&OldPet> {
    content.old_pets.get(usize::from(id.0))
}

/// Whether the old pet `id` is the one that helps its skill: it came, the
/// skill's own pet hasn't, nor has an old one before it.
#[must_use]
pub fn old_helps(content: &Content, world: &World, id: PetId) -> bool {
    let helped = |id: PetId| old(content, id)?.skill;
    let pets = &world.pets;
    let Some(skill) = helped(id).filter(|s| !pets.found.contains_key(s)) else {
        return false;
    };
    pets.old.keys().find(|&&one| helped(one) == Some(skill)) == Some(&id)
}

/// What the pets that came give, for `mods::lasting`: each in its own
/// skill, shown or not, and once in each skill.
pub fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let found = world.pets.found.keys();
    let pets = found.filter_map(|skill| content.pets.get(skill));
    let old_ones = world.pets.old.keys().copied();
    let old_ones = old_ones.filter(|&id| old_helps(content, world, id));
    let old_ones = old_ones.filter_map(|id| Some(&old(content, id)?.def));
    pets.chain(old_ones)
        .flat_map(|pet| &pet.mods)
        .map(|m| (m, 1))
}

/// This system's clock in the time loop: the pet of the skill at work.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

fn next_due(sim: &Sim) -> u64 {
    let (content, world) = (&*sim.content, &sim.world);
    let Some(skill) = at_work(content, world) else {
        return u64::MAX;
    };
    let Some(pet) = content.pets.get(&skill) else {
        return u64::MAX;
    };
    if world.pets.found.contains_key(&skill) {
        return u64::MAX;
    }
    let due = due(&content.tuning.pets, world.seed, pet);
    // Past due (the odds or the list changed since): with the next step.
    due.0.saturating_sub(world.pets.worked(skill).0)
}

fn elapse(sim: &mut Sim, n: u64) {
    if let Some(skill) = at_work(&sim.content, &sim.world) {
        let worked = sim.world.pets.worked.entry(skill).or_default();
        *worked = worked.plus(n);
    }
}

fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    if let Some(skill) = at_work(&sim.content, &sim.world) {
        join(sim, skill, sink);
    }
}

/// `skill`'s pet comes; the first shows itself.
pub(crate) fn join(sim: &mut Sim, skill: SkillId, sink: &mut dyn Sink) {
    let at = sim.world.now;
    let pets = &mut sim.world.pets;
    let after = pets.worked(skill);
    if pets.found.is_empty() && pets.old.is_empty() {
        pets.shown = Some(skill);
    }
    pets.found.insert(skill, Found { at, after });
    sink.push(Event::Pet(PetEvent::Joined { skill, after }));
}

/// Applies `cmd`: a pet that hasn't come can't be shown.
pub(crate) fn apply(sim: &mut Sim, cmd: &PetCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    let pets = &mut sim.world.pets;
    let (skill, old) = match *cmd {
        PetCmd::Show(skill) => (skill, None),
        PetCmd::ShowOld(id) => (None, Some(id)),
    };
    let missing = skill.is_some_and(|s| !pets.found.contains_key(&s))
        || old.is_some_and(|id| !pets.old.contains_key(&id));
    if missing {
        return Err(Refusal::Unknown);
    }
    (pets.shown, pets.shown_old) = (skill, old);
    Ok(())
}

/// A pet that came, saved, in steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoundDto {
    /// The world's time when it came.
    pub at: u64,
    /// The time worked until then.
    pub after: u64,
}

/// The pets, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetsDto {
    /// The steps worked, by skill id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub worked: BTreeMap<String, u64>,
    /// The pets that came, by skill id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub found: BTreeMap<String, FoundDto>,
    /// The skill id of the one shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
}

impl SavePart for Pets {
    type Dto = PetsDto;

    fn to_dto(&self, content: &Content) -> PetsDto {
        let name = |skill: &SkillId| content.skills.names.name(*skill).to_owned();
        let found = self.found.iter().map(|(skill, f)| {
            let row = FoundDto {
                at: f.at.0,
                after: f.after.0,
            };
            (name(skill), row)
        });
        // An old one keeps the id of the skill it came by.
        let was = |id: &PetId| Some(old(content, *id)?.def.id.clone());
        let stayed = self.old.iter().filter_map(|(id, f)| {
            let row = FoundDto {
                at: f.at.0,
                after: f.after.0,
            };
            Some((was(id)?, row))
        });
        let shown = self.shown.as_ref().map(name);
        PetsDto {
            worked: self.worked.iter().map(|(s, n)| (name(s), n.0)).collect(),
            found: found.chain(stayed).collect(),
            shown: shown.or_else(|| self.shown_old.as_ref().and_then(was)),
        }
    }

    fn from_dto(dto: PetsDto, load: &mut Loader<'_>) -> Pets {
        let mut pets = Pets::default();
        for (name, n) in dto.worked {
            match load.skill(&name) {
                // Two skills made one: the hours of both.
                Some(skill) => {
                    let worked = pets.worked.entry(skill).or_default();
                    *worked = worked.plus(n);
                }
                None => load.orphan(format!("pet_worked:{name}"), &n),
            }
        }
        let content = load.content;
        let old = |name: &str| {
            let at = content.old_pets.iter().position(|p| p.def.id == name)?;
            u16::try_from(at).ok().map(PetId)
        };
        for (name, row) in dto.found {
            let found = Found {
                at: Steps(row.at),
                after: Steps(row.after),
            };
            if let Some(id) = old(&name) {
                pets.old.insert(id, found);
                continue;
            }
            match load.skill(&name) {
                Some(skill) => {
                    pets.found.entry(skill).or_insert(found);
                }
                None => load.orphan(format!("pet_found:{name}"), &row),
            }
        }
        let shown_old = dto.shown.as_deref().and_then(old);
        pets.shown_old = shown_old.filter(|id| pets.old.contains_key(id));
        let shown = dto.shown.filter(|_| pets.shown_old.is_none());
        let shown = shown.and_then(|name| load.skill(&name));
        pets.shown = shown.filter(|skill| pets.found.contains_key(skill));
        pets
    }
}

/// The pets an away report tells of, saved: skill id, and the steps worked.
pub(crate) fn came_dto(came: &[(SkillId, Steps)], content: &Content) -> Vec<(String, u64)> {
    let name = |skill: SkillId| content.skills.names.name(skill).to_owned();
    came.iter().map(|&(s, after)| (name(s), after.0)).collect()
}

/// They, loaded; one whose skill is gone is left out.
pub(crate) fn came_from(dto: Vec<(String, u64)>, load: &mut Loader<'_>) -> Vec<(SkillId, Steps)> {
    let rows = dto.into_iter();
    rows.filter_map(|(name, after)| Some((load.skill(&name)?, Steps(after))))
        .collect()
}

/// Puts a row an earlier load couldn't place back in `dto`; `false` when it
/// isn't one of this system's.
pub(crate) fn adopt(dto: &mut PetsDto, kind: &str, id: &str, text: &str) -> bool {
    match kind {
        "pet_worked" => ron::from_str::<u64>(text).is_ok_and(|n| {
            let worked = dto.worked.entry(id.to_owned()).or_default();
            *worked = worked.saturating_add(n);
            true
        }),
        "pet_found" => ron::from_str::<FoundDto>(text).is_ok_and(|row| {
            dto.found.entry(id.to_owned()).or_insert(row);
            true
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_and_the_last_draw() {
        let t = PetsTuning::default();
        // The highest draw is the luckiest: a step of work.
        assert_eq!(t.due(u32::MAX), Steps(1));
        // The lowest waits until all but the last step of the certain hour.
        let last = t.due(0);
        assert!(
            last < t.certain() && last.0 >= t.certain().0 - 2,
            "{last:?}"
        );
        assert_eq!(t.certain(), Steps(1_080 * HOUR));
        // It never comes later for a higher draw.
        let dues: Vec<Steps> = (0..=4_096u32)
            .map(|k| t.due(k.saturating_mul(1 << 20)))
            .collect();
        assert!(dues.is_sorted_by(|a, b| a >= b));
    }

    #[test]
    fn the_chance_is_the_same_in_every_hour_until_it_is_certain() {
        let t = PetsTuning::default();
        let night = Steps(12 * HOUR);
        let fresh = t.chance(Steps(0), night);
        // 1 - (382/383)^12 = 3.0885%.
        assert!(fresh.0.abs_diff(30_885_000) < 10_000, "{fresh:?}");
        for hours in [1, 100, 700, 1_067] {
            let later = t.chance(Steps(hours * HOUR), night);
            assert!(later.0.abs_diff(fresh.0) < 2_000, "{hours}: {later:?}");
        }
        assert_eq!(t.chance(Steps(1_070 * HOUR), night), Chance::ONE);
        assert_eq!(t.chance(Steps(2_000 * HOUR), night), Chance::ONE);
        assert_eq!(t.chance(Steps(5), Steps(0)), Chance::ZERO);
    }

    #[test]
    fn odd_numbers_still_give_a_pet() {
        let t = PetsTuning::new(0, 0, Mult(0));
        assert_eq!(t.certain(), Steps(HOUR));
        assert_eq!(t.due(u32::MAX), Steps(1));
        // So steep that no draw is left long before the last hour.
        let t = PetsTuning::new(2, 200, Mult(0));
        assert!(t.due(0) <= Steps(33 * HOUR));
        assert_eq!(t.chance(Steps(100 * HOUR), Steps(1)), Chance::ONE);
    }
}
