//! Something the player needs, and the way to where it is had (ticket 0615):
//! the one view of it for every page. A page that shows a material, a tool, a
//! station or a level that is asked for builds a [`NeedView`] and paints it
//! with `Kit::need` or `Kit::need_line`, and has nothing more to do: the hit
//! says what is wanted, and the shell goes to its source ([`go`]) and says so
//! in the hint row ([`hint`]).
//!
//! What is held enough of leads there too. Where any of a kind will do, the
//! hit opens the list of what may be used instead ([`super::allow`]), and each
//! thing there leads to its source.

use rules::allow::Taker;
use rules::combat::{CombatEvent, REFUSED_NO_WEAPON, STOPPED_NO_WEAPON};
use rules::content::Content;
use rules::content::kinds::action::{Input, Req};
use rules::content::kinds::item::{CureKind, ItemDef};
use rules::event::{Event, StopReason};
use rules::farm::FarmEvent;
use rules::ids::{InstanceId, ItemId, ProjectId, SkillId, TagId, ToolKind};
use rules::in_use::Thing;
use rules::medicine::MedicineEvent;
use rules::projects::{self, ProjectEvent};
use rules::refusal::Refusal;
use rules::state::{Pick, Rarity, StackKey};
use rules::{ActionId, Holding, Sim, body};
use serde::Serialize;

use super::{
    Place, allow, collection, homestead, in_use, item_name, kit_list, locked_away, one_of, picks,
    plainest, source, tool_name, tool_pick, ware,
};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, ModalOpen, PageRef};
use crate::shell::toasts::tier_of;
use crate::text::Text;
use crate::view::IconRef;

/// What is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Want {
    /// An item.
    Item(ItemId),
    /// Any of what has a tag, for who takes it.
    Tag(TagId, Taker),
    /// A tool of a kind.
    Tool(ToolKind),
    /// A station, or a project.
    Station(ProjectId),
    /// A level of a skill.
    Skill(SkillId),
    /// Any cure of a kind.
    Cure(CureKind),
    /// Anything to eat.
    Food,
    /// Anything to fight with.
    Weapon,
    /// The best gear of a kind that can be made now.
    Better(Gear),
    /// What lies in bundles, to break up: work takes nothing out of them.
    Bundle(StackKey),
    /// Something held, to look at: what is in use.
    Thing(Holding),
    /// The tool of some work, to look at: its row on the Tools page, also of one
    /// that is fought with too.
    Kit(InstanceId),
    /// Another tool of a kind for the work of a skill, of those held; and which
    /// of its work this is, by how the metals help it (`rules::gear::Samples`).
    Pick(ToolKind, SkillId, u8),
    /// What this work is done on, which the player picks of its entry
    /// ([`super::one_of`]).
    OneOf(ActionId),
    /// Something to burn at a station that needs a fire: any log, or what is
    /// picked for it.
    Fuel(ProjectId),
}

/// The `NEED` items of single things begin here, those of stacks at half of it.
const SINGLE: u32 = 1 << 30;
const STACK: u32 = 1 << 29;
/// Those of bundles have this besides.
const BUNDLE: u32 = 1 << 27;
/// And those of the tools of work here.
const KIT: u32 = 1 << 31;

/// Gear there is better of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gear {
    /// Armor.
    Armor,
    /// A weapon.
    Weapon,
    /// A shield.
    Shield,
}

/// The kinds of gear, in the order of their hits.
const GEAR: [Gear; 3] = [Gear::Armor, Gear::Weapon, Gear::Shield];

impl Gear {
    /// Whether `def` is some of it.
    fn is(self, def: &ItemDef) -> bool {
        def.tool.is_none()
            && def.equip.as_ref().is_some_and(|e| match self {
                Gear::Armor => e.armour.is_some(),
                Gear::Weapon => e.weapon.is_some(),
                Gear::Shield => e.shield.is_some(),
            })
    }
}

/// The kinds of cure, in the order of their hits.
const CURES: [CureKind; 3] = [CureKind::Dressing, CureKind::Salve, CureKind::Tonic];

impl Want {
    /// The `NEED` items of each kind of want: its id is the rest.
    const EACH: u32 = 1 << 16;
    /// The kinds of the tags start here, and there are fewer than so many.
    const TAGS: u32 = 16;
    const MOST_TAGS: u32 = 1 << 12;

    /// The item of its `NEED` hit.
    pub fn hit(self) -> u32 {
        let (kind, id) = match self {
            Want::Thing(Holding::Instance(id)) => return SINGLE | id.0,
            Want::Kit(id) => return KIT | id.0,
            Want::Bundle(key) => return BUNDLE | Want::Thing(Holding::Stack(key)).hit(),
            Want::Thing(Holding::Stack(key)) => {
                let rarity = u32::from(tier_of(key.rarity));
                return STACK | u32::from(key.tier) << 18 | rarity << 16 | u32::from(key.item.0);
            }
            Want::Item(id) => (0, id.0),
            // Every tag has a kind of its own, over the others.
            Want::Tag(tag, by) => (Self::TAGS + u32::from(tag.0), by.code()),
            Want::Tool(id) => (2, id.0),
            Want::Station(id) => (3, id.0),
            Want::Skill(id) => (4, id.0),
            Want::Cure(kind) => {
                let at = CURES.iter().position(|k| *k == kind).unwrap_or(0);
                (5, u16::try_from(at).unwrap_or(0))
            }
            Want::Food => (6, 0),
            Want::Weapon => (7, 0),
            Want::Better(gear) => {
                let at = GEAR.iter().position(|g| *g == gear).unwrap_or(0);
                (8, u16::try_from(at).unwrap_or(0))
            }
            Want::Pick(kind, skill, nth) => {
                let kind = u16::from(nth) << 14 | kind.0 << 8 | skill.0;
                (9, kind)
            }
            Want::Fuel(p) => (10, p.0),
            Want::OneOf(action) => (11, action.0),
        };
        kind * Self::EACH + u32::from(id)
    }

    /// What the `NEED` item `hit` wants.
    pub fn from_hit(hit: u32) -> Option<Want> {
        let id = u16::try_from(hit % Self::EACH).ok()?;
        if let Some(id) = hit.checked_sub(KIT) {
            return (id < SINGLE).then_some(Want::Kit(InstanceId(id)));
        }
        if hit >= SINGLE {
            let id = InstanceId(hit - SINGLE);
            return (hit < SINGLE * 2).then_some(Want::Thing(Holding::Instance(id)));
        }
        if hit >= STACK {
            let key = StackKey {
                item: ItemId(id),
                rarity: match hit >> 16 & 3 {
                    0 => Rarity::Common,
                    1 => Rarity::Rare,
                    2 => Rarity::Supreme,
                    _ => Rarity::Fantastic,
                },
                tier: u8::try_from((hit & !(STACK | BUNDLE)) >> 18).ok()?,
            };
            return Some(if hit & BUNDLE == 0 {
                Want::Thing(Holding::Stack(key))
            } else {
                Want::Bundle(key)
            });
        }
        Some(match hit / Self::EACH {
            0 => Want::Item(ItemId(id)),
            2 => Want::Tool(ToolKind(id)),
            3 => Want::Station(ProjectId(id)),
            4 => Want::Skill(SkillId(id)),
            5 => Want::Cure(*CURES.get(usize::from(id))?),
            6 => Want::Food,
            7 => Want::Weapon,
            8 => Want::Better(*GEAR.get(usize::from(id))?),
            9 => {
                let nth = u8::try_from(id >> 14).ok()?;
                Want::Pick(ToolKind(id >> 8 & 0x3f), SkillId(id & 0xff), nth)
            }
            10 => Want::Fuel(ProjectId(id)),
            11 => Want::OneOf(ActionId(id)),
            kind => {
                let tag = kind.checked_sub(Self::TAGS);
                let tag = u16::try_from(tag.filter(|tag| *tag < Self::MOST_TAGS)?).ok()?;
                Want::Tag(TagId(tag), Taker::from_code(id))
            }
        })
    }

    /// What `input` asks for, taken by `by`.
    pub fn of_input(input: &Input, by: Taker) -> Want {
        match input {
            Input::Item { item, .. } => Want::Item(*item),
            Input::Tag { tag, .. } => Want::Tag(*tag, by),
        }
    }

    /// What `refusal` is for want of; none for what nothing brings, as a full
    /// bank.
    pub fn of(refusal: &Refusal) -> Option<Want> {
        Some(match refusal {
            Refusal::NoInputs(item)
            | Refusal::NoInputsIn(item, _)
            | Refusal::Locked(Req::Item(item)) => Want::Item(*item),
            Refusal::NoneOf(tag) | Refusal::NoneIn(tag, _) | Refusal::NoFuel(tag, None) => {
                Want::Tag(*tag, Taker::Any)
            }
            Refusal::NoneAllowed(by, tag, _) => Want::Tag(*tag, *by),
            Refusal::NoFuel(tag, Some(_)) => Want::Tag(*tag, Taker::Hearth),
            Refusal::NoTool(kind) => Want::Tool(*kind),
            Refusal::NoStation(p) | Refusal::Locked(Req::Station(p)) => Want::Station(*p),
            Refusal::Locked(Req::Skill(skill, _)) => Want::Skill(*skill),
            Refusal::Rule(REFUSED_NO_WEAPON) => Want::Weapon,
            _ => return None,
        })
    }

    /// What the work that stopped because of `why` was out of.
    pub fn of_stop(why: &StopReason) -> Option<Want> {
        Some(match why {
            StopReason::OutOfInputs(item) | StopReason::OutOfInputsIn(item, _) => Want::Item(*item),
            StopReason::OutOfAny(tag)
            | StopReason::OutOfAnyIn(tag, _)
            | StopReason::OutOfFuel(tag, None) => Want::Tag(*tag, Taker::Any),
            StopReason::NoneAllowed(by, tag, _) => Want::Tag(*tag, *by),
            StopReason::OutOfFuel(tag, Some(_)) => Want::Tag(*tag, Taker::Hearth),
            StopReason::NoTool(kind) => Want::Tool(*kind),
            StopReason::Rule(key) if key == STOPPED_NO_WEAPON => Want::Weapon,
            _ => return None,
        })
    }

    /// What `event` says there is no more of: a notice of it leads there.
    pub fn of_event(sim: &Sim, event: &Event) -> Option<Want> {
        let content = &sim.content;
        Some(match event {
            Event::Stopped { why } | Event::WentWithout { why, .. } => return Want::of_stop(why),
            Event::CantRestore { item, tag } => {
                return Want::of(&allow::none_to_restore(sim, *item, *tag));
            }
            Event::MealOver { .. } if body::next_food(sim).is_none() => Want::Food,
            Event::Medicine(MedicineEvent::Out { item, .. })
            | Event::Combat(CombatEvent::NoTraps { item }) => Want::Item(*item),
            // To the one it used.
            Event::WareUsed { item } => match ware::used(sim, *item) {
                Some(what) => Want::Thing(what),
                None => Want::Item(*item),
            },
            Event::Combat(CombatEvent::NoArrows { .. }) => return Want::arrows(content),
            Event::Farm(FarmEvent::NoSeed { crop, .. }) => {
                Want::Item(content.crops.get(*crop).plant)
            }
            Event::Project(ProjectEvent::Out { fuel, .. }) => Want::Item(*fuel),
            Event::Project(ProjectEvent::Dry { action, .. }) => {
                return Want::of(&projects::loadable(sim, *action).err()?);
            }
            _ => return None,
        })
    }

    /// Any arrow.
    pub fn arrows(content: &Content) -> Option<Want> {
        rules::allow::arrow(content).map(|tag| Want::Tag(tag, Taker::Bow))
    }

    /// Any trap.
    pub fn traps(content: &Content) -> Option<Want> {
        // check-text: not player text, a tag's id
        let tag = content.tags.get("trap")?;
        Some(Want::Tag(tag, Taker::Any))
    }

    /// The items that will do.
    pub fn items(self, content: &Content) -> Vec<ItemId> {
        match self {
            Want::Item(item) => vec![item],
            Want::OneOf(action) => one_of::material(content, action).into_iter().collect(),
            Want::Tag(tag, _) => rules::allow::fits(content, tag).to_vec(),
            Want::Tool(kind) | Want::Pick(kind, ..) => {
                let all = content.items.iter();
                let own = all.filter(|(_, d)| d.tool.as_ref().is_some_and(|t| t.kind == kind));
                own.map(|(id, _)| id).collect()
            }
            Want::Cure(kind) => {
                let all = content.items.iter();
                let own = all.filter(|(_, d)| d.cure.as_ref().is_some_and(|c| c.kind == kind));
                own.map(|(id, _)| id).collect()
            }
            Want::Food => {
                let all = content.items.iter();
                let own = all.filter(|(_, d)| d.food.is_some());
                own.map(|(id, _)| id).collect()
            }
            Want::Weapon => {
                // A hatchet will do, but nobody looks for one to fight with.
                let own = content.items.iter();
                let own = own.filter(|(_, d)| Gear::Weapon.is(d));
                own.map(|(id, _)| id).collect()
            }
            Want::Better(gear) => {
                let own = content.items.iter().filter(|(_, d)| gear.is(d));
                own.map(|(id, _)| id).collect()
            }
            Want::Bundle(key) => vec![key.item],
            Want::Fuel(_) => rules::fires::basic(content)
                .map_or_default(|log| rules::allow::fits(content, log).to_vec()),
            Want::Station(_) | Want::Skill(_) | Want::Thing(_) | Want::Kit(_) => Vec::new(),
        }
    }

    /// Its id, for tools and tests (`item.nails`).
    // check-text: not a data name, ids
    pub fn id(self, content: &Content) -> String {
        match self {
            Want::Thing(Holding::Stack(key)) => {
                format!("used.{}", content.items.get(key.item).id)
            }
            Want::Bundle(key) => format!("item.{}", content.items.get(key.item).id),
            Want::Thing(Holding::Instance(id)) | Want::Kit(id) => format!("used.{}", id.0),
            Want::Item(id) => format!("item.{}", content.items.get(id).id),
            Want::Tag(id, _) => format!("tag.{}", content.tags.name(id)),
            Want::Tool(id) | Want::Pick(id, ..) => {
                format!("tool.{}", content.tool_kinds.name(id))
            }
            Want::Station(id) => format!("project.{}", content.projects.get(id).id),
            Want::Skill(id) => format!("skill.{}", content.skills.get(id).id),
            Want::Cure(kind) => format!("bag.{}", rules::medicine::name(kind)),
            Want::Food => "need.food".to_owned(),
            Want::Weapon => "need.weapon".to_owned(),
            Want::Fuel(_) => "need.fuel".to_owned(),
            Want::OneOf(action) => one_of::material(content, action)
                .map_or_default(|item| Want::Item(item).id(content)),
            Want::Better(Gear::Armor) => "need.better_armor".to_owned(),
            Want::Better(Gear::Weapon) => "need.better_weapon".to_owned(),
            Want::Better(Gear::Shield) => "need.better_shield".to_owned(),
        }
    }

    /// What it is called.
    // check-text: not a data name, text keys
    pub fn name(self, content: &Content, text: &Text<'_>) -> String {
        match self {
            Want::Item(item) => item_name(content, item, text),
            Want::OneOf(action) => one_of::material(content, action)
                .map_or_default(|item| item_name(content, item, text)),
            Want::Tool(kind) | Want::Pick(kind, ..) => tool_name(content, kind, text),
            _ => text.get(&self.id(content)),
        }
    }

    /// Its icon: of what is held of it, else of the plainest.
    fn icon(self, sim: &Sim) -> IconRef {
        let content = &sim.content;
        let icon = match self {
            Want::Station(p) => return homestead::icon_of(content, p),
            Want::Skill(skill) => Some(super::skill_icon(content, skill).to_owned()),
            _ => {
                let items = self.allowed(sim);
                let mut held = items.iter().copied();
                let held = held.find(|&i| items.len() > 1 && picks::held(sim, i, Pick::Best) > 0);
                let item = held.or_else(|| plainest(content, &items));
                item.map(|i| content.items.get(i).icon.clone())
            }
        };
        icon.map_or_default(IconRef::new)
    }

    /// The items that will do and may be used: of any of a kind those that are
    /// switched on, or all of them if none is.
    fn allowed(self, sim: &Sim) -> Vec<ItemId> {
        let all = self.items(&sim.content);
        let Want::Tag(tag, by) = self else {
            return all;
        };
        let rule = rules::allow::rule(&sim.content, &sim.world, by, tag);
        let on: Vec<ItemId> = all.iter().copied().filter(|&i| rule.may(i)).collect();
        if on.is_empty() { all } else { on }
    }

    /// Whether a click on it opens the list of what may be used: any of a kind
    /// will do, there is more than one of it, and the player can say which.
    pub fn choice(self, sim: &Sim) -> Option<(Taker, TagId)> {
        let Want::Tag(tag, by) = self else {
            return None;
        };
        let more = || by.takes(&sim.content, tag) && allow::told(sim, tag).len() > 1;
        (by != Taker::Any && more()).then_some((by, tag))
    }

    /// The bundles that what is wanted lies in, those with the most of it. Only what
    /// is common: nothing takes a rare one unasked.
    fn bundled(self, sim: &Sim) -> Option<StackKey> {
        let bank = &sim.world.bank;
        let wanted = matches!(
            self,
            Want::Item(_)
                | Want::Tag(..)
                | Want::Tool(_)
                | Want::Pick(..)
                | Want::Cure(_)
                | Want::Food
                | Want::Weapon
        );
        if !wanted || bank.bundles.is_empty() {
            return None;
        }
        let items = self.allowed(sim);
        let keys = bank.bundles.keys();
        let keys = keys.filter(|key| key.rarity == Rarity::Common && items.contains(&key.item));
        keys.copied().max_by_key(|key| bank.bundled(*key).1)
    }

    /// It as something that is missing: the bundles it lies in, if it does. The
    /// one place that says so, for every page and notice.
    #[must_use]
    pub fn lacking(self, sim: &Sim) -> Want {
        self.bundled(sim).map_or(self, Want::Bundle)
    }

    /// It as something there is too little of: where nothing is switched off that
    /// would help, a click goes to where it is had and not to the list.
    pub(super) fn to_get(self, sim: &Sim) -> Want {
        let Want::Tag(tag, by) = self else {
            return self;
        };
        let rule = rules::allow::rule(&sim.content, &sim.world, by, tag);
        match rule.lacking(&sim.world.bank, Pick::Best) {
            Refusal::NoneOf(_) => Want::Tag(tag, Taker::Any),
            _ => self,
        }
    }

    /// Whether the player said which of it may be used.
    fn chosen(self, sim: &Sim) -> bool {
        let of = self.choice(sim);
        of.is_some_and(|(by, tag)| rules::allow::rule(&sim.content, &sim.world, by, tag).chosen())
    }

    /// Whether it is kept in the pantry, not the bank: a kind is where the
    /// plainest of it is.
    fn in_pantry(self, content: &Content) -> bool {
        plainest(content, &self.items(content)).is_some_and(|item| content.in_pantry(item))
    }

    /// How many of it `pick` may take: none of what is locked or switched off.
    pub fn held(self, sim: &Sim, pick: Pick) -> u64 {
        if let Want::Tag(tag, by) = self {
            return allow::held(sim, (by, tag), pick);
        }
        let items = self.items(&sim.content);
        items.iter().map(|&item| picks::held(sim, item, pick)).sum()
    }

    /// Where it is had.
    pub fn source(self, sim: &Sim) -> Option<Place> {
        match self {
            Want::Item(_) | Want::Tag(..) => {
                let items = self.allowed(sim);
                // It is there, but nothing may use it: it is unlocked there.
                let kept = |refusal| locked_away(sim, &refusal);
                let kept = match self {
                    // A locked ware is used too.
                    Want::Item(item) if sim.content.wares.contains(&item) => None,
                    Want::Item(item) => kept(Refusal::NoInputs(item)),
                    Want::Tag(tag, _) => kept(Refusal::NoneOf(tag)),
                    _ => None,
                };
                if let Some(item) = kept.filter(|_| self.held(sim, Pick::Best) == 0) {
                    let pantry = sim.content.in_pantry(item);
                    let page = if pantry {
                        PageRef::Pantry
                    } else {
                        PageRef::Bank
                    };
                    return Some(Place {
                        page: page.id().to_owned(),
                        ..Place::default()
                    });
                }
                source(sim, &items)
            }
            Want::OneOf(action) => Want::Item(one_of::material(&sim.content, action)?).source(sim),
            Want::Food => source::meal(sim).or_else(|| source(sim, &self.items(&sim.content))),
            Want::Tool(_) | Want::Pick(..) | Want::Cure(_) | Want::Weapon | Want::Fuel(_) => {
                source(sim, &self.items(&sim.content))
            }
            Want::Better(gear) => {
                let items = self.items(&sim.content);
                source::finest(sim, &items, gear == Gear::Weapon).or_else(|| source(sim, &items))
            }
            Want::Station(p) => homestead::place_of(&sim.content, p),
            Want::Bundle(key) => {
                let page = if sim.content.in_pantry(key.item) {
                    PageRef::Pantry
                } else {
                    PageRef::Bank
                };
                sim.world.bank.bundles.get(&key)?;
                Some(Place {
                    page: page.id().to_owned(),
                    ..Place::default()
                })
            }
            Want::Kit(id) => Some(Place {
                page: kit_list::row_of(sim, id)?.0.id().to_owned(),
                ..Place::default()
            }),
            Want::Skill(skill) => collection::work_of(sim, skill),
            Want::Thing(what) => {
                Thing::of(&sim.world, what)?;
                Some(Place {
                    page: in_use::way(sim, what).0.id().to_owned(),
                    ..Place::default()
                })
            }
        }
    }
}

/// Something needed: what, how much of it there is, and where it is had.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct NeedView {
    /// What is wanted, by its id (`item.nails`, `tag.log`, `tool.saw`).
    pub want: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many it takes and how many there are (`Needs 24 · 2 in bank`), or
    /// how many it takes.
    pub count: String,
    /// Its first half, for a narrow column (`Needs 24`); empty where a page
    /// counts in its own way.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub takes: String,
    /// How many it takes before its name, for a row (`24 × Iron nails`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub amount: String,
    /// Its second half (`2 in bank`, `2 in pantry`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub has: String,
    /// Whether that is too few.
    pub short: bool,
    /// The count and the page it is had on (`Needs 24 · 2 in bank ·
    /// from Smithing`).
    pub full: String,
    /// The name of the page it is had on; empty where nothing gives it.
    pub from: String,
    /// Where it is had: a click goes there.
    pub source: Option<Place>,
    /// Whether a click opens the list of what may be used instead.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub choice: bool,
    /// Whether the player said there what may be used.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
    /// The item of its `NEED` hit.
    #[serde(skip)]
    pub hit: u32,
}

impl NeedView {
    /// Whether it lies in a bundle: a click shows that.
    pub fn bundled(&self) -> bool {
        matches!(Want::from_hit(self.hit), Some(Want::Bundle(_)))
    }

    /// Whether a click on it does anything.
    pub fn leads(&self) -> bool {
        self.choice || self.source.is_some()
    }

    /// The same called `name`, where a page has its own words for it.
    #[must_use]
    pub fn called(mut self, name: String) -> NeedView {
        self.name = name;
        self
    }

    /// The same counted as `words`, where a page counts in its own way.
    #[must_use]
    pub fn said(mut self, words: String, text: &Text<'_>) -> NeedView {
        self.full = if self.bundled() {
            text.ctx().text_with("need.in_bundle", &[("count", &words)])
        } else if self.from.is_empty() {
            words.clone()
        } else {
            let words = [("count", &words as _), ("page", &self.from as _)];
            text.ctx().text_with("need.from", &words)
        };
        self.count = words;
        self
    }
}

/// `want`, `short` or not, in words of its own.
pub fn plain(sim: &Sim, want: Want, short: bool, text: &Text<'_>) -> NeedView {
    // What it is called stays, wherever it is had.
    let asked = want;
    let want = if short {
        want.to_get(sim).lacking(sim)
    } else {
        want
    };
    let bundled = matches!(want, Want::Bundle(_));
    let content = &sim.content;
    let source = want.source(sim);
    let from = source.as_ref();
    let from = from.map_or_default(|place| place_name(place, text));
    // check-text: not player text, text keys
    let full = match (short, from.is_empty()) {
        _ if bundled => text.get("bench.in_bundle"),
        (false, _) => String::new(),
        (true, true) => text.get("bench.missing"),
        (true, false) => text.ctx().text_with("bench.source", &[("page", &from)]),
    };
    NeedView {
        want: asked.id(content),
        icon: asked.icon(sim),
        name: asked.name(content, text),
        count: String::new(),
        takes: String::new(),
        amount: String::new(),
        has: String::new(),
        short,
        full,
        from,
        source,
        choice: want.choice(sim).is_some() || matches!(want, Want::Fuel(_) | Want::OneOf(_)),
        chosen: want.chosen(sim),
        hit: want.hit(),
    }
}

/// `n` of `want`, of which `held` are there: what it takes first, then what
/// there is and where that lies.
pub fn counted(
    sim: &Sim,
    want: Want,
    (held, n): (u64, u64),
    text: &Text<'_>,
    fmt: &Fmt,
) -> NeedView {
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let ctx = text.ctx();
    let takes = ctx.text_with("need.takes", &[("n", &count(n))]);
    // check-text: not a data name, text keys
    let room = text.get(if want.in_pantry(&sim.content) {
        "bench.room.pantry"
    } else {
        "bench.room.bank"
    });
    let has = [("held", &count(held) as _), ("room", &room as _)];
    let has = ctx.text_with("bench.held", &has);
    let words = [("takes", &takes as _), ("has", &has as _)];
    let words = ctx.text_with("need.count", &words);
    let need = plain(sim, want, held < n, text).said(words, text);
    // check-text: not a data name, the view's words in the player's language
    let name = &need.name;
    let amount = [("n", &count(n) as _), ("name", &name as _)];
    NeedView {
        amount: ctx.text_with("need.amount", &amount),
        takes,
        has,
        ..need
    }
}

/// `n` of `want` for work that goes on a `load` at a time, of which `held`
/// are there: too little only when not even the next load can be had.
pub fn by_loads(
    sim: &Sim,
    want: Want,
    (held, n, load): (u64, u64, u64),
    text: &Text<'_>,
    fmt: &Fmt,
) -> NeedView {
    let mut need = counted(sim, want, (held, n), text, fmt);
    need.short = held < load.min(n);
    need
}

/// `n` of `want`, of what the bank and the pantry have.
pub fn need(sim: &Sim, want: Want, n: u64, text: &Text<'_>, fmt: &Fmt) -> NeedView {
    counted(sim, want, (want.held(sim, Pick::Best), n), text, fmt)
}

/// What `refusal` is for want of: a line that says why something can't be
/// done leads to what ends it.
pub fn lack(sim: &Sim, refusal: &Refusal, text: &Text<'_>) -> Option<NeedView> {
    let need = plain(sim, Want::of(refusal)?, true, text);
    need.leads().then_some(need)
}

/// The same for work of the skill `own`: none for a level of that skill, which
/// the work beside it raises.
pub fn lack_of(sim: &Sim, refusal: &Refusal, own: SkillId, text: &Text<'_>) -> Option<NeedView> {
    let raised = matches!(refusal, Refusal::Locked(Req::Skill(skill, _)) if *skill == own);
    (!raised).then(|| lack(sim, refusal, text)).flatten()
}

/// The name of the page `place` is on.
pub fn place_name(place: &Place, text: &Text<'_>) -> String {
    text.get(&format!("page.{}", place.page))
}

/// What a click on the `NEED` item `hit` asks for.
pub fn go(sim: &Sim, hit: u32) -> Option<Intent> {
    way(sim, Want::from_hit(hit)?)
}

/// What a click on `want` asks for: the list of what may be used, or where it
/// is had.
pub fn way(sim: &Sim, want: Want) -> Option<Intent> {
    if let Want::Thing(what) = want {
        return Some(Intent::Thing(what));
    }
    if let Want::Bundle(key) = want {
        return Some(Intent::Bundles(key));
    }
    if let Want::Kit(id) = want {
        return Some(Intent::Kit(id));
    }
    if let Want::Pick(kind, skill, nth) = want {
        let open = tool_pick::at_head(sim, (kind, skill, nth))?;
        return Some(Intent::Modal(ModalOpen::Tool(open)));
    }
    if let Want::Fuel(p) = want {
        return Some(Intent::Modal(ModalOpen::Fuel(p)));
    }
    if let Want::OneOf(action) = want {
        return Some(Intent::Modal(ModalOpen::OneOf(action)));
    }
    if let Some((by, tag)) = want.choice(sim) {
        return Some(Intent::Modal(ModalOpen::Allow(by, tag)));
    }
    Some(super::workbench::visit(&want.source(sim)?))
}

/// What a notice calls the click on `way`: the page it goes to, or what the list
/// it opens is for.
pub fn way_name(way: &Intent, text: &Text<'_>) -> String {
    match way {
        Intent::Go(place) => place_name(place, text),
        Intent::Open(page) => text.get(&format!("page.{}", page.id())),
        // Only things that aren't food are led to so.
        Intent::Thing(Holding::Stack(_)) => text.get("page.bank"),
        Intent::Bundles(_) => text.get("need.see_bundle"),
        _ => text.get("away.choose"),
    }
}

/// The hint of the `NEED` item `hit` (`Nails: click to go to Smithing`).
pub fn hint(sim: &Sim, hit: u32, text: &Text<'_>) -> Option<String> {
    let want = Want::from_hit(hit)?;
    if let Want::Thing(what) = want {
        return in_use::hint(sim, what, text);
    }
    if let Want::Kit(id) = want {
        return in_use::kit_hint(sim, id, text);
    }
    if let Want::Pick(kind, skill, nth) = want {
        return in_use::pick_hint(sim, (kind, skill, nth), text);
    }
    if matches!(want, Want::Fuel(_)) {
        return Some(text.get("hint.fuel"));
    }
    if matches!(want, Want::OneOf(_)) {
        let name = want.name(&sim.content, text);
        return Some(text.ctx().text_with("hint.one_of", &[("what", &name)]));
    }
    if want.choice(sim).is_some() {
        let name = want.name(&sim.content, text);
        // check-text: not a data name, text keys
        let key = if want.chosen(sim) {
            "hint.chosen"
        } else {
            "hint.choose"
        };
        return Some(text.ctx().text_with(key, &[("what", &name)]));
    }
    let page = place_name(&want.source(sim)?, text);
    let name = want.name(&sim.content, text);
    let name = match want {
        Want::Item(item) => ware::hint(sim, item, text).unwrap_or(name),
        _ => name,
    };
    if matches!(want, Want::Bundle(_)) {
        return Some(text.ctx().text_with("hint.bundle", &[("what", &name)]));
    }
    let words = [("what", &name as _), ("page", &page as _)];
    Some(text.ctx().text_with("hint.need", &words))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is needed comes first, then what there is and where it lies: the
    /// pantry's things are not said to be in the bank.
    #[test]
    fn what_is_needed_comes_before_what_there_is() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let content = &ctx.game.own;
        let sim = Sim::new(content.clone(), 1);
        let text = Text::over(&ctx, &content.text);
        let fmt = Fmt::of(&ctx);
        for (pantry, has) in [(false, "14.9K in bank"), (true, "14.9K in pantry")] {
            let mut all = content.items.iter().map(|(id, _)| id);
            let Some(item) = all.find(|&id| content.in_pantry(id) == pantry) else {
                continue;
            };
            let need = counted(&sim, Want::Item(item), (14_948, 103), &text, &fmt);
            assert_eq!((&*need.takes, &*need.has), ("Needs 103", has));
            assert_eq!(need.count, format!("Needs 103 · {has}"));
            assert!(!need.short);
        }
    }

    #[test]
    fn a_hit_says_what_is_wanted() {
        for want in [
            Want::Item(ItemId(7)),
            Want::Tag(TagId(0), Taker::Any),
            Want::Tag(TagId(90), Taker::Action(rules::ActionId(700))),
            Want::Tag(TagId(4), Taker::Bow),
            Want::Tool(ToolKind(3)),
            Want::Station(ProjectId(60)),
            Want::Skill(SkillId(u16::MAX)),
            Want::Cure(CureKind::Tonic),
            Want::Food,
            Want::Weapon,
            Want::Better(Gear::Shield),
            Want::Pick(ToolKind(25), SkillId(130), 3),
            Want::Fuel(ProjectId(60)),
            Want::OneOf(ActionId(700)),
            Want::Thing(Holding::Instance(InstanceId(70_000))),
            Want::Kit(InstanceId(70_000)),
            Want::Thing(Holding::Stack(StackKey {
                item: ItemId(900),
                rarity: Rarity::Supreme,
                tier: 1,
            })),
            Want::Bundle(StackKey {
                item: ItemId(900),
                rarity: Rarity::Rare,
                tier: 2,
            }),
        ] {
            assert_eq!(Want::from_hit(want.hit()), Some(want));
        }
        assert_eq!(Want::from_hit(u32::MAX), None);
    }
}
