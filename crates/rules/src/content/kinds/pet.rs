//! Pets: the animal of a skill (`crate::pets`, ticket 0235). A row is its
//! skill's id; its name, kind and sentence are the texts `pet.<id>`,
//! `pet.<id>.kind` and `pet.<id>.about`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::Content;
use crate::content::cx::{Cx, Row};
use crate::ids::SkillId;
use crate::mods::{Modifier, Op, Sel, Target};

/// A pet as a content file writes it: `(id: "mining")`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPet {
    /// The id of its skill.
    pub id: String,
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

/// Every pet of `rows` on the built `content`: its work is the tuning's
/// share faster, and Fighting's pet makes swings faster.
pub fn resolve_all(
    rows: &[Row<RawPet>],
    content: &Content,
    cx: &mut Cx,
) -> BTreeMap<SkillId, PetDef> {
    let faster = i32::try_from(content.tuning.pets.faster.0).unwrap_or(0);
    let mut pets = BTreeMap::new();
    for row in rows {
        let id = &row.raw.id;
        let skill = cx.skill(&row.at, id);
        let target = if content.tuning.combat.fighting == Some(skill) {
            Target::SwingSpeed
        } else {
            Target::Speed(Sel::Skill(skill))
        };
        let def = PetDef {
            id: id.clone(),
            stream: format!("pet.{id}"),
            mods: vec![Modifier {
                target,
                op: Op::Pct(-faster),
            }],
        };
        pets.insert(skill, def);
    }
    pets
}
