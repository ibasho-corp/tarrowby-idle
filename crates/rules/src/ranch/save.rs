//! The ranch, saved: string ids, every field `default`, each left out while
//! it is empty. An animal of a kind this content lacks is kept as an orphan.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;

use crate::content::Content;
use crate::ids::{AnimalId, SpeciesId, TraitId};
use crate::save::dto::{Loader, SavePart, TimerDto};
use crate::state::is_default;

use super::{Animal, DEN, Litter, Pen, Ranch, Seen, beside, breed};

/// Young on their way, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LitterDto {
    /// The moment they are born.
    pub due: u64,
    /// How many are still to come.
    pub young: u8,
    /// The father's genes.
    pub genes: [u8; 3],
    /// The father's coat.
    pub coat: u8,
    /// The father's traits, by id.
    pub traits: Vec<String>,
    /// How long they will take to grow up.
    pub grows: u32,
}

/// An animal, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimalDto {
    /// Its number.
    pub id: u32,
    /// Its kind's id.
    pub species: String,
    /// Its pen; none in the den.
    pub pen: Option<u8>,
    /// Its name's place in the list.
    pub name: u8,
    /// Whether it is a female.
    pub female: bool,
    /// Its coat.
    pub coat: u8,
    /// Its yield, fineness and vigor.
    pub genes: [u8; 3],
    /// Its traits, by id.
    pub traits: Vec<String>,
    /// The moment it is grown.
    pub grown: u64,
    /// Its condition, and the moment that is of.
    pub condition: (u64, u64),
    /// What its stores hold.
    pub stores: [u64; 2],
    /// The young it carries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carrying: Option<LitterDto>,
    /// Whether the player keeps it.
    pub keep: bool,
    /// Its strikes, in quarters.
    pub bond: u32,
}

/// The ranch, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RanchDto {
    /// Its luck, as it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rng: Option<SimRng>,
    /// The pens.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pens: Vec<Pen>,
    /// The animals.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub animals: Vec<AnimalDto>,
    /// The next animal's number.
    #[serde(skip_serializing_if = "is_default")]
    pub next: u32,
    /// The trust won, by kind.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub trust: BTreeMap<String, u32>,
    /// How many were bought, by kind.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bought: BTreeMap<String, u32>,
    /// The herd book, by kind.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub book: BTreeMap<String, Seen>,
    /// The beast that goes along.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<u32>,
    /// Its next strike.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike: Option<TimerDto>,
    /// The animal in harness.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<u32>,
}

fn trait_names(content: &Content, traits: &[TraitId]) -> Vec<String> {
    let names = traits.iter().map(|&t| content.traits.names.name(t));
    names.map(str::to_owned).collect()
}

fn traits_back(content: &Content, names: &[String]) -> Vec<TraitId> {
    // One this content no longer has is gone with what it did.
    names
        .iter()
        .filter_map(|name| content.traits.names.get(name))
        .collect()
}

fn animal_dto(content: &Content, id: AnimalId, a: &Animal) -> AnimalDto {
    AnimalDto {
        id: id.0,
        species: content.species.names.name(a.species).to_owned(),
        pen: (a.home != DEN).then_some(a.home),
        name: a.name,
        female: a.female,
        coat: a.coat,
        genes: a.genes,
        traits: trait_names(content, &a.traits),
        grown: a.grown,
        condition: a.condition,
        stores: a.stores,
        carrying: a.carrying.as_ref().map(|l| LitterDto {
            due: l.due,
            young: l.young,
            genes: l.genes,
            coat: l.coat,
            traits: trait_names(content, &l.traits),
            grows: l.grows,
        }),
        keep: a.keep,
        bond: a.bond,
    }
}

impl SavePart for Ranch {
    type Dto = RanchDto;

    fn to_dto(&self, content: &Content) -> RanchDto {
        let name = |s: &SpeciesId| content.species.names.name(*s).to_owned();
        let counts =
            |all: &BTreeMap<SpeciesId, u32>| all.iter().map(|(s, n)| (name(s), *n)).collect();
        RanchDto {
            rng: self.rng.clone(),
            pens: self.pens.clone(),
            animals: self
                .animals
                .iter()
                .map(|(id, a)| animal_dto(content, *id, a))
                .collect(),
            next: self.next,
            trust: counts(&self.trust),
            bought: counts(&self.bought),
            book: self.book.iter().map(|(s, b)| (name(s), *b)).collect(),
            beside: self.beside.map(|id| id.0),
            strike: self.beside.map(|_| TimerDto::of(self.strike)),
            harness: self.harness.map(|id| id.0),
        }
    }

    fn from_dto(dto: RanchDto, load: &mut Loader<'_>) -> Ranch {
        let content = load.content;
        let find = |name: &str| content.species.names.get(name);
        let mut ranch = Ranch {
            rng: dto.rng,
            pens: dto.pens,
            next: dto.next,
            ..Ranch::default()
        };
        for row in dto.animals {
            let id = AnimalId(row.id);
            // Never hand out a number an animal has, here or kept aside.
            ranch.next = ranch.next.max(row.id.saturating_add(1));
            let pen = |p: u8| usize::from(p) < ranch.pens.len();
            let home = row.pen.unwrap_or(DEN);
            let Some(species) = find(&row.species).filter(|_| home == DEN || pen(home)) else {
                load.orphan(format!("animal:{}", row.id), &row);
                continue;
            };
            let animal = Animal {
                species,
                home,
                name: row.name,
                female: row.female,
                coat: row.coat,
                genes: row.genes,
                traits: traits_back(content, &row.traits),
                grown: row.grown,
                condition: row.condition,
                stores: row.stores,
                carrying: row.carrying.map(|l| Litter {
                    due: l.due,
                    young: l.young,
                    genes: l.genes,
                    coat: l.coat,
                    traits: traits_back(content, &l.traits),
                    grows: l.grows,
                }),
                keep: row.keep,
                bond: row.bond,
            };
            ranch.animals.insert(id, animal);
        }
        for (name, n) in dto.trust {
            match find(&name) {
                Some(s) => drop(ranch.trust.insert(s, n)),
                None => load.orphan(format!("trust:{name}"), &n),
            }
        }
        for (name, n) in dto.bought {
            match find(&name) {
                Some(s) => drop(ranch.bought.insert(s, n)),
                None => load.orphan(format!("bought:{name}"), &n),
            }
        }
        for (name, line) in dto.book {
            match find(&name) {
                Some(s) => drop(ranch.book.insert(s, line)),
                None => load.orphan(format!("book:{name}"), &line),
            }
        }
        breed::rename(content, &mut ranch);
        let has = |id: &AnimalId| ranch.animals.contains_key(id);
        ranch.harness = dto.harness.map(AnimalId).filter(has);
        ranch.beside = dto.beside.map(AnimalId).filter(has);
        let strike = dto.strike.filter(|s| s.length > 0);
        match (ranch.beside, strike) {
            (Some(_), Some(strike)) => ranch.strike = strike.countdown(),
            (Some(id), None) => ranch.strike = beside::first_strike(content, &ranch.animals[&id]),
            (None, _) => {}
        }
        ranch
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read.
pub(crate) fn adopt(dto: &mut RanchDto, kind: &str, id: &str, text: &str) -> bool {
    let number = || ron::from_str::<u32>(text).ok();
    let into = |map: &mut BTreeMap<String, u32>| {
        number().is_some_and(|n| {
            map.entry(id.to_owned()).or_insert(n);
            true
        })
    };
    match kind {
        "animal" => ron::from_str::<AnimalDto>(text).is_ok_and(|row| {
            let free = dto.animals.iter().all(|a| a.id != row.id);
            if free {
                dto.animals.push(row);
            }
            free
        }),
        "trust" => into(&mut dto.trust),
        "bought" => into(&mut dto.bought),
        "book" => ron::from_str::<Seen>(text).is_ok_and(|line| {
            dto.book.entry(id.to_owned()).or_insert(line);
            true
        }),
        _ => false,
    }
}
