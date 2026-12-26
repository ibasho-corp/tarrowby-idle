//! Pets: the animal of a skill (`crate::pets`, ticket 0235). A row is its
//! skill's id; its name, kind and sentence are the texts `pet.<id>`,
//! `pet.<id>.kind` and `pet.<id>.about`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::Content;
use crate::content::cx::{Cx, Row};
use crate::content::pack::RenameKind;
use crate::ids::SkillId;
use crate::mods::{Modifier, Op, Sel, Target};

/// A pet as a content file writes it: `(id: "mining")`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPet {
    /// The id of its skill.
    pub id: String,
    /// Whether that skill is no more: the pet comes to nobody now, and who
    /// has it keeps it.
    #[serde(default)]
    pub old: bool,
}

/// A pet of a skill that is no more. It helps the skill its own became part
/// of, if there is one, as that one's own pet does, never on top of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldPet {
    /// The pet. Its id is the skill's old one.
    pub def: PetDef,
    /// The skill it helps.
    pub skill: Option<SkillId>,
}

/// A pet, built. Its skill is the key it is kept by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PetDef {
    /// Its id, which is its skill's.
    pub id: String,
    /// The name of the luck stream that says when it comes.
    pub stream: String,
    /// What it gives.
    pub mods: Vec<Modifier>,
}

/// Every pet of `rows` whose skill is in the built `content`: its work is the
/// tuning's share faster, and Fighting's pet makes swings faster.
pub fn resolve_all(
    rows: &[Row<RawPet>],
    content: &Content,
    cx: &mut Cx,
) -> BTreeMap<SkillId, PetDef> {
    let mut pets = BTreeMap::new();
    for row in rows.iter().filter(|row| !row.raw.old) {
        let skill = cx.skill(&row.at, &row.raw.id);
        pets.insert(skill, built(&row.raw.id, Some(skill), content));
    }
    pets
}

/// Every pet of `rows` whose skill is no more, by the renames of the built
/// `content`. A skill that is still there has a pet of its own.
pub fn resolve_old(rows: &[Row<RawPet>], content: &Content, cx: &mut Cx) -> Vec<OldPet> {
    let mut old = Vec::new();
    for row in rows.iter().filter(|row| row.raw.old) {
        let id = &row.raw.id;
        if content.skills.find(id).is_some() {
            let message = format!("pet `{id}` is `old`, and its skill is still there");
            cx.error(&row.at, Some(id), message);
        }
        let now = content.renames.get(RenameKind::Skill, id);
        let skill = now.and_then(|now| content.skills.names.get(now));
        old.push(OldPet {
            def: built(id, skill, content),
            skill,
        });
    }
    old
}

/// The pet `id`, which helps `skill`.
fn built(id: &str, skill: Option<SkillId>, content: &Content) -> PetDef {
    let faster = i32::try_from(content.tuning.pets.faster.0).unwrap_or(0);
    let helps = skill.map(|skill| Modifier {
        target: if content.tuning.combat.fighting == Some(skill) {
            Target::SwingSpeed
        } else {
            Target::Speed(Sel::Skill(skill))
        },
        op: Op::Pct(-faster),
    });
    PetDef {
        id: id.to_owned(),
        stream: format!("pet.{id}"),
        mods: helps.into_iter().collect(),
    }
}
