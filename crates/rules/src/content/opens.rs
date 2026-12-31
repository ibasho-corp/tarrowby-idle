//! From which level each thing can be had (ticket 0747), and the work that opens
//! before something it needs: a part, a kind of one, its tool, its station, or a
//! piece of what it builds. A rule of the content ([`super::validate`]):
//! `docs/design/skills.md` §4 says what is compared.
//!
//! The other side (ticket 0763) is [`waits`], how long after its parts each thing
//! opens, and [`ladders`], the levels at which a skill has something new.

use std::collections::{BTreeMap, BTreeSet};

use super::Content;
use super::givers::Giver;
use super::kinds::action::{ActionDef, ActionKind, Input, Need, Req};
use super::kinds::crop::CropDef;
use crate::ids::{ActionId, CropId, ItemId, ProjectId, SkillId, ToolKind};
use crate::units::Pts;

/// What nothing gives.
const NEVER: Pts = Pts(u32::MAX);

/// What opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opener {
    /// A piece of work.
    Work(ActionId),
    /// A crop.
    Crop(CropId),
}

/// Something that opens before what it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Early {
    /// What does.
    pub by: Opener,
    /// The level it opens at.
    pub at: Pts,
    /// What it needs: an item, a tag, a tool or a station.
    pub part: String,
    /// The level that can first be had at.
    pub part_at: Pts,
}

/// How long something opens after the last of what it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wait {
    /// What does.
    pub by: Opener,
    /// The level it opens at.
    pub at: Pts,
    /// What it needs that is there last: an item, a tag, a tool or a station.
    pub part: String,
    /// The level that can first be had at.
    pub part_at: Pts,
}

/// The level every skill starts at.
const FIRST: Pts = Pts::points(1);

/// The highest level `reqs` ask, of any skill or of `of` alone.
fn asks(reqs: &[Req], of: Option<SkillId>) -> Pts {
    let levels = reqs.iter().filter_map(|r| match r {
        Req::Skill(skill, level) if of.is_none_or(|own| own == *skill) => Some(*level),
        _ => None,
    });
    levels.fold(FIRST, Pts::max)
}

/// The level of its own skill `def` asks.
pub(super) fn own(def: &ActionDef) -> Pts {
    asks(&def.requires, Some(def.skill))
}

/// The levels everything opens at, whole chains reckoned with: work opens with the
/// last of what it needs.
struct Opens<'a> {
    content: &'a Content,
    items: Vec<Pts>,
    stations: Vec<Pts>,
}

impl<'a> Opens<'a> {
    fn of(content: &'a Content) -> Opens<'a> {
        let mut opens = Opens {
            content,
            items: vec![NEVER; content.items.len().into()],
            stations: vec![NEVER; content.projects.len().into()],
        };
        let start = &content.tuning.start;
        for item in (start.bank.iter().map(|b| b.0))
            .chain(start.tools.iter().chain(&start.worn).map(|t| t.0))
        {
            opens.items[usize::from(item.0)] = FIRST;
        }
        for station in &start.stations {
            opens.stations[usize::from(station.0)] = FIRST;
        }
        // Levels only ever fall, so it ends.
        while opens.pass() {}
        opens
    }

    /// Reckons every item and station once more; whether one opens earlier now.
    fn pass(&mut self) -> bool {
        let mut fell = false;
        for (item, all) in &self.content.givers {
            let least = all.iter().map(|g| self.giver(g.by)).min();
            let old = self.items[usize::from(item.0)];
            if let Some(least) = least.filter(|l| *l < old) {
                self.items[usize::from(item.0)] = least;
                fell = true;
            }
        }
        for (_, def) in self.content.actions.iter() {
            let Some(built) = def.project else { continue };
            let level = self.work(def);
            let of = self.content.projects.get(built).station.as_ref();
            for p in [Some(built), of.map(|s| s.of)].into_iter().flatten() {
                let old = &mut self.stations[usize::from(p.0)];
                fell |= level < *old;
                *old = level.min(*old);
            }
        }
        fell
    }

    fn item(&self, item: ItemId) -> Pts {
        self.items[usize::from(item.0)]
    }

    fn station(&self, station: ProjectId) -> Pts {
        self.stations[usize::from(station.0)]
    }

    fn tool(&self, kind: ToolKind) -> Pts {
        let items = self.content.items.iter();
        let of_kind = items.filter(|(_, i)| i.tool.as_ref().is_some_and(|t| t.kind == kind));
        of_kind.map(|(id, _)| self.item(id)).min().unwrap_or(NEVER)
    }

    fn giver(&self, by: Giver) -> Pts {
        let content = self.content;
        match by {
            Giver::Work { action, .. } | Giver::Tree(action) => {
                self.work(content.actions.get(action))
            }
            Giver::Crop(crop) => {
                let def = content.crops.get(crop);
                self.crop(def).max(self.item(def.plant))
            }
            Giver::Offer(shop, n) => asks(
                &content.shops.get(shop).offers[usize::from(n)].requires,
                None,
            ),
            Giver::Foe(area, _) => asks(&content.areas.get(area).requires, None),
            Giver::Beast(area, foe) => {
                let def = content.areas.get(area);
                let from = def.beasts.iter().find(|(id, _)| *id == foe);
                asks(&def.requires, None).max(from.map_or(NEVER, |(_, level)| *level))
            }
            // Luck, not a way to get a part.
            Giver::Casket(_) => NEVER,
        }
    }

    /// The level `def` opens at with all it needs at hand.
    fn work(&self, def: &ActionDef) -> Pts {
        let needs = self.needs(def).into_iter().map(|(_, level, _)| level);
        needs.fold(self.level(def), Pts::max)
    }

    /// The level `def` says it opens at: that of its animals too, and an upgrade's is
    /// that of the station it is for.
    fn level(&self, def: &ActionDef) -> Pts {
        let content = self.content;
        let animals = def.herd.iter().flat_map(|h| h.of.iter().chain(&h.tames));
        let animals = animals.map(|s| content.species.get(*s).level).min();
        let level = asks(&def.requires, None).max(animals.unwrap_or(FIRST));
        let Some((upgraded, _)) = def.upgrades else {
            return level;
        };
        let builds = content.actions.iter().map(|(_, a)| a);
        let builds = builds.filter(|a| a.project == Some(upgraded));
        let built = builds.map(|a| asks(&a.requires, None)).min();
        level.max(built.unwrap_or(FIRST))
    }

    /// The level `crop` is grown from: no earlier than there are fields, or beds.
    fn crop(&self, crop: &CropDef) -> Pts {
        let farm = &self.content.tuning.farm;
        let plots = if crop.garden {
            &farm.beds
        } else {
            &farm.fields
        };
        let work = plots.work.map(|w| self.level(self.content.actions.get(w)));
        crop.level.max(work.unwrap_or(FIRST))
    }

    /// What `def` needs: its name, the level it can be had at, and the items that do.
    fn needs(&self, def: &ActionDef) -> Vec<(String, Pts, Vec<ItemId>)> {
        let content = self.content;
        let mut out = Vec::new();
        let pieces = def
            .project
            .iter()
            .flat_map(|p| &content.projects.get(*p).parts);
        // What only speeds work up isn't needed for it, and what a fight leaves is there to
        // be cut up whatever it was: Butchery opens with the first corpse.
        let needed = def.without.is_none() && def.kind != ActionKind::Butcher;
        let own = def.inputs.iter().filter(|_| needed);
        for input in own.chain(pieces.flat_map(|p| &p.inputs)) {
            let (name, items) = match input {
                Input::Item { item, .. } => (&*content.items.get(*item).id, vec![*item]),
                Input::Tag { tag, .. } => {
                    let items = content.items_with_tag.get(tag);
                    (content.tags.name(*tag), items.cloned().unwrap_or_default())
                }
            };
            let level = items.iter().map(|i| self.item(*i)).min();
            out.push((name.to_owned(), level.unwrap_or(NEVER), items));
        }
        if let Some(tool) = def.tool.as_ref().filter(|t| t.need == Need::Required) {
            let name = content.tool_kinds.name(tool.kind);
            out.push((name.to_owned(), self.tool(tool.kind), Vec::new()));
        }
        let asked = def.requires.iter().filter_map(|r| match r {
            Req::Station(p) => Some(*p),
            _ => None,
        });
        for station in asked.chain(def.station) {
            let name = content.projects.get(station).id.clone();
            out.push((name, self.station(station), Vec::new()));
        }
        for req in &def.requires {
            if let Req::Item(item) = req {
                let name = content.items.get(*item).id.clone();
                out.push((name, self.item(*item), vec![*item]));
            }
        }
        out
    }

    /// The level of `skill` that gives one of `items` first, where work of that skill
    /// is the only way to one.
    fn same_skill(&self, skill: SkillId, items: &[ItemId]) -> Option<Pts> {
        let mut least: Option<Pts> = None;
        for item in items {
            if self.item(*item) == FIRST {
                return None;
            }
            for gives in self.content.givers.get(item).into_iter().flatten() {
                match gives.by {
                    Giver::Casket(_) => {}
                    Giver::Work { action, .. } | Giver::Tree(action) => {
                        let def = self.content.actions.get(action);
                        if def.skill != skill {
                            return None;
                        }
                        least = Some(least.map_or(own(def), |l| l.min(own(def))));
                    }
                    _ => return None,
                }
            }
        }
        least
    }
}

/// Everything of `content` that opens before what it needs. What nothing gives at all
/// is another check's.
#[must_use]
pub fn early(content: &Content) -> Vec<Early> {
    let opens = Opens::of(content);
    let mut out = Vec::new();
    for (id, def) in content.actions.iter() {
        // An upgrade asks for its station, not for a level of its own.
        let own = if def.upgrades.is_some() {
            opens.level(def)
        } else {
            own(def)
        };
        for (part, level, items) in opens.needs(def) {
            let same = opens.same_skill(def.skill, &items).filter(|l| *l > own);
            let (at, part_at) = match same {
                Some(level) => (own, level),
                None => (opens.level(def), level),
            };
            let by = Opener::Work(id);
            out.push(Early {
                by,
                at,
                part,
                part_at,
            });
        }
    }
    for (id, crop) in content.crops.iter() {
        out.push(Early {
            by: Opener::Crop(id),
            at: opens.crop(crop),
            part: content.items.get(crop.plant).id.clone(),
            part_at: opens.item(crop.plant),
        });
    }
    out.retain(|e| e.part_at > e.at && e.part_at != NEVER);
    out
}

/// How long after the last of its parts, whole chains reckoned with, each thing of
/// `content` opens that is made of something. An animal it is for counts as one of them.
/// Gathering (a better tree, a deeper water, bigger game) is paced by its skill
/// ([`ladders`]), and the upgrade of a station opens with the station.
#[must_use]
pub fn waits(content: &Content) -> Vec<Wait> {
    let opens = Opens::of(content);
    let mut out = Vec::new();
    let made = |def: &ActionDef| {
        !def.inputs.is_empty() && def.kind != ActionKind::Gather || def.project.is_some()
    };
    let all = content.actions.iter().filter(|(_, d)| d.upgrades.is_none());
    for (id, def) in all.filter(|(_, d)| made(d)) {
        let animals = def.herd.iter().flat_map(|h| h.of.iter().chain(&h.tames));
        let animals = animals.map(|s| content.species.get(*s));
        let animal = animals.min_by_key(|s| s.level);
        let animal = animal.map(|s| (s.id.clone(), s.level));
        let needs = opens.needs(def).into_iter();
        let needs = needs.map(|(part, level, _)| (part, level)).chain(animal);
        let there = needs.filter(|(_, level)| *level != NEVER);
        if let Some((part, part_at)) = there.max_by_key(|(_, level)| *level) {
            out.push(Wait {
                by: Opener::Work(id),
                at: opens.level(def),
                part,
                part_at,
            });
        }
    }
    for (id, crop) in content.crops.iter() {
        out.push(Wait {
            by: Opener::Crop(id),
            at: opens.crop(crop),
            part: content.items.get(crop.plant).id.clone(),
            part_at: opens.item(crop.plant),
        });
    }
    out.retain(|wait| wait.part_at != NEVER);
    out
}

/// The levels at which each skill has something new of its own: work, a crop or an animal.
#[must_use]
pub fn ladders(content: &Content) -> BTreeMap<SkillId, BTreeSet<Pts>> {
    let mut out: BTreeMap<SkillId, BTreeSet<Pts>> = BTreeMap::new();
    let mut add = |skill, level| {
        out.entry(skill).or_default().insert(FIRST.max(level));
    };
    for (_, def) in content.actions.iter() {
        add(def.skill, own(def));
        let animals = def.herd.iter().flat_map(|h| h.of.iter().chain(&h.tames));
        for animal in animals {
            add(def.skill, content.species.get(*animal).level);
        }
    }
    let farm = &content.tuning.farm;
    for (_, crop) in content.crops.iter() {
        let plots = if crop.garden {
            &farm.beds
        } else {
            &farm.fields
        };
        if let Some(work) = plots.work {
            add(content.actions.get(work).skill, crop.level);
        }
    }
    out
}
