//! What is in use (ticket 0651): the one answer for all the game picks for the
//! player by itself, read by the pages, the bank, the notices and the report of
//! a time away. No page works it out: it asks [`InUse`].
//!
//! ```text
//! role      what fills it                                   picked by
//! Tool      the best of its kind, a metal that helps any
//!           of the work counted                             gear::best_tool
//! ToolFor   the same for a skill with a pick of its own, or
//!           whose work is better done with another          gear::best_tool
//! Weapon    what the hand holds, else the best owned        gear::weapon
//! Shield    the same                                        gear::shield
//! Bow       the one that does most, while there are arrows  combat::volley::bow
//! Arrow     the one that does most                          combat::volley::arrow
//! Trap      the kind the player set                         combat::trap::next
//! Worn      what the slot holds                             the player, or gear::take_up
//! Clothes   of each work, what helps it most in its slot    wardrobe::worn
//! Bed       the best bed                                    buffs::bed
//! Home      the best of its spot, eight chests              home::stand
//! Cure      the best the medicine bag may use               medicine::next
//! Ware      the one that adds most, locked or rare too      work::ware::pick
//! ```
//!
//! A new thing the game picks by itself gets a [`Role`] here, and with it its
//! mark in the bank, its words and its notice.
//!
//! When something comes in or gets better and takes the place of another, that is
//! said once ([`Event::TookOver`]): what was in use is worked out again as if it
//! had not come. So nothing is said of the first of its kind, of a thing in use
//! that gets better, nor of one that takes over because the other wore down.
//! What stacks (arrows, cures, wares, things at home) comes over and over: it is told
//! of the first time there is any of it.

use std::cell::{OnceCell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::combat::{trap, volley};
use crate::command::Holding;
use crate::content::kinds::item::CureKind;
use crate::content::{Content, RenameKind};
use crate::event::{Event, Sink};
use crate::gear::{Rack, Work};
use crate::home::AtHome;
use crate::ids::{ActionId, InstanceId, ItemId, SkillId, SlotId, ToolKind};
use crate::rarity;
use crate::sim::Sim;
use crate::state::{Activity, ImproveStep, Instance, Rarity, World};
use crate::units::Ql;
use crate::work::ware;
use crate::{buffs, farm, gear, home, medicine, wardrobe};

/// What one thing is used for at a time, or a few.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role {
    /// Work with a tool of this kind, but for the skills that have a tool of
    /// their own ([`Role::ToolFor`]).
    Tool(ToolKind),
    /// This skill's work with a tool of this kind, where the player picked one
    /// for it alone, or some of it uses another than [`Role::Tool`]'s: there a metal
    /// counts that helps any work, here only one that helps the skill's.
    ToolFor(ToolKind, SkillId),
    /// The weapon swung in fights.
    Weapon,
    /// The shield of fights.
    Shield,
    /// The bow fights open with.
    Bow,
    /// The arrow it shoots.
    Arrow,
    /// The trap set for the foes that come.
    Trap,
    /// What is worn in this slot: armor and jewelry.
    Worn(SlotId),
    /// The clothes worn in this one of [`wardrobe::SLOTS`] for a skill's work.
    Clothes(u8, SkillId),
    /// The bed.
    Bed,
    /// A spot at home.
    Home(String),
    /// The medicine bag's cure of this kind.
    Cure(CureKind),
    /// Work that is better with this ware.
    Ware(ItemId),
}

impl Role {
    /// Its id, for saves and tests (`tool.felling`).
    // check-text: not player text, stored words
    #[must_use]
    pub fn id(&self, content: &Content) -> String {
        match self {
            Role::Tool(kind) => format!("tool.{}", content.tool_kinds.name(*kind)),
            Role::ToolFor(kind, skill) => {
                let kind = content.tool_kinds.name(*kind);
                format!("tool_for.{kind}.{}", content.skills.get(*skill).id)
            }
            Role::Weapon => "weapon".to_owned(),
            Role::Shield => "shield".to_owned(),
            Role::Bow => "bow".to_owned(),
            Role::Arrow => "arrow".to_owned(),
            Role::Trap => "trap".to_owned(),
            Role::Worn(slot) => format!("worn.{}", content.slots.name(*slot)),
            Role::Clothes(at, skill) => {
                format!("clothes.{at}.{}", content.skills.get(*skill).id)
            }
            Role::Bed => "bed".to_owned(),
            Role::Home(spot) => format!("home.{spot}"),
            Role::Cure(kind) => format!("cure.{}", medicine::name(*kind)),
            Role::Ware(item) => format!("ware.{}", content.items.get(*item).id),
        }
    }

    /// The role with the id `id`, if this content has it: of a skill or an item that was
    /// renamed too.
    // check-text: not player text, stored words
    #[must_use]
    pub fn from_id(content: &Content, id: &str) -> Option<Role> {
        let (kind, of) = id.split_once('.').unwrap_or((id, ""));
        let skill = |id: &str| {
            let skills = &content.skills;
            let now = || skills.find(content.renames.get(RenameKind::Skill, id)?);
            skills.find(id).or_else(now).map(|(id, _)| id)
        };
        Some(match kind {
            "tool" => Role::Tool(content.tool_kinds.get(of)?),
            "tool_for" => {
                let (kind, of) = of.split_once('.')?;
                Role::ToolFor(content.tool_kinds.get(kind)?, skill(of)?)
            }
            "weapon" => Role::Weapon,
            "shield" => Role::Shield,
            "bow" => Role::Bow,
            "arrow" => Role::Arrow,
            "trap" => Role::Trap,
            "worn" => Role::Worn(content.slots.get(of)?),
            "clothes" => {
                let (at, of) = of.split_once('.')?;
                Role::Clothes(at.parse().ok()?, skill(of)?)
            }
            "bed" => Role::Bed,
            "home" => Role::Home(of.to_owned()),
            "cure" => {
                let all = [CureKind::Dressing, CureKind::Salve, CureKind::Tonic];
                Role::Cure(all.into_iter().find(|k| medicine::name(*k) == of)?)
            }
            "ware" => {
                let items = &content.items;
                let now = || items.find(content.renames.get(RenameKind::Item, of)?);
                Role::Ware(items.find(of).or_else(now)?.0)
            }
            _ => return None,
        })
    }
}

/// The roles `item` could fill, its main one first. What the player picked a tool for
/// alone ([`Role::ToolFor`]) is the world's to know: [`InUse`] adds it.
#[must_use]
pub fn roles(content: &Content, item: ItemId) -> Vec<Role> {
    let def = content.items.get(item);
    let mut all = Vec::new();
    // One of a kind no work takes yet is in no use.
    let tool = def.tool.as_ref().map(|t| Role::Tool(t.kind));
    all.extend(tool.filter(|role| !works(content, role).is_empty()));
    if let Some(equip) = &def.equip {
        if let Some((at, skills)) = wardrobe::works(content, item) {
            all.extend(skills.into_iter().map(|skill| Role::Clothes(at, skill)));
        } else if equip.weapon.is_some() {
            all.push(Role::Weapon);
        } else if equip.shield.is_some() {
            all.push(Role::Shield);
        } else {
            all.push(Role::Worn(equip.slot));
            all.extend(equip.also.map(Role::Worn));
        }
    }
    if let Some(shoots) = &def.shoots {
        all.push(if shoots.draw.is_some() {
            Role::Bow
        } else {
            Role::Arrow
        });
    }
    all.extend(def.trap.map(|_| Role::Trap));
    if buffs::is_bed(content, item) {
        all.push(Role::Bed);
    }
    all.extend(def.home.as_ref().map(|h| Role::Home(h.spot.clone())));
    all.extend(def.cure.as_ref().map(|c| Role::Cure(c.kind)));
    all.extend(content.wares.contains(&item).then_some(Role::Ware(item)));
    all
}

/// How what is used stands beside a thing that isn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Than {
    /// The game picked it as the better one.
    Better,
    /// It is as good, and was there first.
    AsGood,
    /// The slot holds it, or the player picked it, better or not.
    Chosen,
    /// It is used up first, then this.
    First,
}

/// Something else that is used in a thing's place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    /// For what.
    pub role: Role,
    /// What is used.
    pub what: Holding,
    /// How it stands beside the thing.
    pub than: Than,
}

/// Whether a thing is in use, for what, and what is used in its place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// What it is used for; nothing for one that isn't.
    pub used: Vec<Role>,
    /// For what else it could be used, what is.
    pub others: Vec<Other>,
}

impl Answer {
    /// What is used in its place, while it is in no use at all.
    #[must_use]
    pub fn instead(&self) -> Option<&Other> {
        self.others.first().filter(|_| self.used.is_empty())
    }
}

/// What is in use in a world. It works out each role once, when it is first
/// asked for.
pub struct InUse<'a> {
    content: &'a Content,
    world: &'a World,
    filled: RefCell<BTreeMap<Role, Rc<Vec<Holding>>>>,
    roles: RefCell<BTreeMap<ItemId, Rc<Vec<Role>>>>,
    own: RefCell<BTreeMap<ToolKind, Rc<Vec<SkillId>>>>,
    // What several roles are filled from, gathered once.
    racks: RefCell<BTreeMap<ToolKind, Rc<Rack<'a>>>>,
    worn: RefCell<BTreeMap<SkillId, BTreeSet<(u8, InstanceId)>>>,
    home: OnceCell<BTreeMap<&'a str, Vec<AtHome<'a>>>>,
}

impl<'a> InUse<'a> {
    /// That of `sim`'s world.
    #[must_use]
    pub fn of(sim: &'a Sim) -> InUse<'a> {
        InUse::new(&sim.content, &sim.world)
    }

    /// That of `world`.
    #[must_use]
    pub const fn new(content: &'a Content, world: &'a World) -> InUse<'a> {
        InUse {
            content,
            world,
            filled: RefCell::new(BTreeMap::new()),
            roles: RefCell::new(BTreeMap::new()),
            own: RefCell::new(BTreeMap::new()),
            racks: RefCell::new(BTreeMap::new()),
            worn: RefCell::new(BTreeMap::new()),
            home: OnceCell::new(),
        }
    }

    /// What fills `role`: one thing, or none; up to eight chests, or the tools of
    /// a skill whose work is not all best done with one.
    #[must_use]
    pub fn filling(&self, role: &Role) -> Rc<Vec<Holding>> {
        if let Some(there) = self.filled.borrow().get(role) {
            return there.clone();
        }
        let there = Rc::new(self.fill(role));
        self.filled.borrow_mut().insert(role.clone(), there.clone());
        there
    }

    /// What fills `role`.
    fn fill(&self, role: &Role) -> Vec<Holding> {
        let (content, world) = (self.content, self.world);
        let one = |id: Option<InstanceId>| id.map(Holding::Instance).into_iter().collect();
        let bow = || volley::bow(content, world).filter(|_| !world.settings.no_bow);
        match role {
            Role::Tool(kind) => one(self.rack(*kind).used(world, Work::All).map(|t| t.0)),
            Role::ToolFor(kind, skill) => {
                // The best for any of its work first, then what some of it uses instead.
                let rack = self.rack(*kind);
                let mut all = Vec::new();
                let pieces = gear::sampled(content, *kind, Work::Of(*skill)).into_iter();
                for work in std::iter::once(Work::Of(*skill)).chain(pieces.map(Work::At)) {
                    let used = rack.used(world, work);
                    let used = used.map(|(id, _)| Holding::Instance(id));
                    all.extend(used.filter(|used| !all.contains(used)));
                }
                all
            }
            Role::Weapon => one(gear::weapon(content, world).map(|t| t.0)),
            Role::Shield => one(gear::shield(content, world).map(|t| t.0)),
            // With no arrow left it stays in the bag.
            Role::Bow => one(volley::kept_up(content, world)),
            Role::Arrow => {
                let arrow = bow().and_then(|_| volley::arrow(content, world));
                arrow.map(Holding::Stack).into_iter().collect()
            }
            Role::Trap => {
                let set = trap::next(world);
                set.map(|(key, _)| Holding::Stack(key))
                    .into_iter()
                    .collect()
            }
            Role::Worn(slot) => {
                let worn = world.equipped.get(slot).copied();
                one(worn.filter(|id| world.bank.instances.contains_key(id)))
            }
            Role::Clothes(at, skill) => {
                let mut worn = self.worn.borrow_mut();
                let worn = worn.entry(*skill);
                let worn = worn.or_insert_with(|| wardrobe::worn_for(content, world, *skill));
                let there = worn.iter().filter(|(own, _)| own == at);
                there.map(|&(_, id)| Holding::Instance(id)).collect()
            }
            Role::Bed => one(buffs::bed(content, world).map(|t| t.0)),
            Role::Home(spot) => {
                let all = self.home.get_or_init(|| home::stand(content, &world.bank));
                let there = all.get(spot.as_str()).into_iter().flatten();
                there.map(|thing| thing.what).collect()
            }
            Role::Cure(kind) => {
                let next = medicine::next(content, world, *kind);
                next.map(|(key, _)| Holding::Stack(key))
                    .into_iter()
                    .collect()
            }
            Role::Ware(item) => {
                let used = ware::pick(content, &world.bank, *item);
                used.map(|ware| Holding::Stack(ware.key))
                    .into_iter()
                    .collect()
            }
        }
    }

    /// The tools of `kind`.
    fn rack(&self, kind: ToolKind) -> Rc<Rack<'a>> {
        let mut racks = self.racks.borrow_mut();
        let rack = racks.entry(kind);
        rack.or_insert_with(|| Rc::new(Rack::of(self.content, &self.world.bank, kind)))
            .clone()
    }

    /// The roles of the item of `what`, if it is there.
    fn roles_of(&self, what: Holding) -> Rc<Vec<Role>> {
        let Some(thing) = Thing::of(self.world, what) else {
            return Rc::default();
        };
        self.roles_of_item(thing.item)
    }

    /// The roles of `item`.
    fn roles_of_item(&self, item: ItemId) -> Rc<Vec<Role>> {
        let mut known = self.roles.borrow_mut();
        let own = known.entry(item);
        own.or_insert_with(|| Rc::new(self.with_picks(item)))
            .clone()
    }

    /// [`roles`] of `item`, with those of the skills that have a pick of their own.
    fn with_picks(&self, item: ItemId) -> Vec<Role> {
        let mut all = self.content.uses.roles[usize::from(item.0)].clone();
        if let Some(tool) = &self.content.items.get(item).tool {
            let at = all.iter().position(|role| *role == Role::Tool(tool.kind));
            if let Some(at) = at {
                all.splice(at..=at, self.tools(tool.kind));
            }
        }
        all
    }

    /// The skills with a tool of `kind` of their own: picked, or another than all
    /// work uses.
    fn own(&self, kind: ToolKind) -> Rc<Vec<SkillId>> {
        if let Some(there) = self.own.borrow().get(&kind) {
            return there.clone();
        }
        let picks = &self.world.settings.tools;
        let all = self.filling(&Role::Tool(kind));
        let skills = self.content.uses.tool_skills.get(&kind);
        let mut own = skills.cloned().unwrap_or_default();
        own.retain(|&skill| {
            picks.own(kind, skill).is_some() || self.filling(&Role::ToolFor(kind, skill)) != all
        });
        own.sort_unstable();
        let own = Rc::new(own);
        self.own.borrow_mut().insert(kind, own.clone());
        own
    }

    /// The roles of a tool of `kind`: for all work, unless every skill has one of
    /// its own, then for each skill that has.
    #[must_use]
    pub fn tools(&self, kind: ToolKind) -> Vec<Role> {
        let own = self.own(kind);
        let own = own.iter().map(|&skill| Role::ToolFor(kind, skill));
        let own: Vec<Role> = own.collect();
        let all = Role::Tool(kind);
        let every = own.is_empty() || !self.works(&all).is_empty();
        every.then_some(all).into_iter().chain(own).collect()
    }

    /// The skills whose work `role` is for in this world: [`works`], without
    /// those that have a tool of their own.
    #[must_use]
    pub fn works(&self, role: &Role) -> Vec<SkillId> {
        let mut all = works(self.content, role);
        if let Role::Tool(kind) = role {
            let own = self.own(*kind);
            all.retain(|skill| !own.contains(skill));
        }
        all
    }

    /// The tool of `kind` that `work` uses: a piece of work, or most of a skill's.
    #[must_use]
    pub fn tool(&self, kind: ToolKind, work: impl Into<Work>) -> Option<Holding> {
        let used = self.rack(kind).used(self.world, work.into());
        used.map(|(id, _)| Holding::Instance(id))
    }

    /// Whether `what` is in use for anything.
    #[must_use]
    pub fn uses(&self, what: Holding) -> bool {
        let roles = self.roles_of(what);
        roles.iter().any(|role| self.filling(role).contains(&what))
    }

    /// How many of the things alike that `what` stands for are in use: more than one
    /// only of chests, which count together.
    #[must_use]
    pub fn taken(&self, what: Holding) -> u64 {
        let item = Thing::of(self.world, what).map(|thing| thing.item);
        let all = item.map(|item| self.all_taken(item));
        all.and_then(|all| all.get(&what).copied()).unwrap_or(0)
    }

    /// [`InUse::taken`] of everything that is in use as `item` may be.
    #[must_use]
    pub fn all_taken(&self, item: ItemId) -> BTreeMap<Holding, u64> {
        let mut most = BTreeMap::new();
        for role in self.roles_of_item(item).iter() {
            let mut all: BTreeMap<Holding, u64> = BTreeMap::new();
            for &own in self.filling(role).iter() {
                *all.entry(own).or_default() += 1;
            }
            for (own, n) in all {
                let most = most.entry(own).or_default();
                *most = n.max(*most);
            }
        }
        most
    }

    /// What there is to know of `what`.
    #[must_use]
    pub fn about(&self, what: Holding) -> Answer {
        let mut answer = Answer::default();
        for role in self.roles_of(what).iter() {
            let there = self.filling(role);
            if there.contains(&what) {
                answer.used.push(role.clone());
            } else if let Some(&other) = match role {
                Role::ToolFor(..) => there.first(),
                _ => there.last(),
            } {
                answer.others.push(Other {
                    role: role.clone(),
                    what: other,
                    than: self.than(role, what, other),
                });
            }
        }
        answer
    }

    /// How `other`, which fills `role`, stands beside `what`.
    fn than(&self, role: &Role, what: Holding, other: Holding) -> Than {
        let worn = |id| self.world.equipped.values().any(|&on| on == id);
        let item = |what| Thing::of(self.world, what).map(|t| t.item);
        // The item picked for the role, while it is used and `what` is another.
        let picked = |kind, skill| {
            let pick = self.world.settings.tools.item(kind, skill);
            pick.is_some() && pick == item(other) && pick != item(what)
        };
        match (role, other) {
            (Role::Arrow | Role::Cure(_), _) => return Than::First,
            (Role::Worn(_) | Role::Trap, _) => return Than::Chosen,
            (Role::Tool(kind), _) if picked(*kind, None) => return Than::Chosen,
            (Role::ToolFor(kind, s), _) if picked(*kind, Some(*s)) => return Than::Chosen,
            (Role::Weapon | Role::Shield, Holding::Instance(id)) if worn(id) => {
                return Than::Chosen;
            }
            _ => {}
        }
        let held = |what| match what {
            Holding::Instance(id) => self.world.bank.instances.get(&id),
            Holding::Stack(_) => None,
        };
        let both = held(what).zip(held(other));
        let same = both.is_some_and(|(a, b)| as_good(self.content, role, a, b));
        if same { Than::AsGood } else { Than::Better }
    }
}

/// Whether `action` is done with a tool of `kind`: its own, or for the
/// farm's work one some crop is harvested with.
#[must_use]
pub fn works_with(content: &Content, action: ActionId, kind: ToolKind) -> bool {
    let own = content.actions.get(action).tool.as_ref();
    own.is_some_and(|t| t.kind == kind) || farm::harvests_with(content, action, kind)
}

/// The skills whose work `role` is for: for a tool, all whose work takes one, or
/// whose upgrading does, for a ware all whose work is better with it, those with
/// the most such work first.
#[must_use]
pub fn works(content: &Content, role: &Role) -> Vec<SkillId> {
    let tool = match role {
        Role::Tool(kind) => Some(*kind),
        Role::Ware(_) => None,
        Role::Clothes(_, skill) | Role::ToolFor(_, skill) => return vec![*skill],
        _ => return Vec::new(),
    };
    let with = content.actions.iter().filter(|(id, def)| match role {
        Role::Ware(item) => def.ware == Some(*item),
        _ => tool.is_some_and(|kind| works_with(content, *id, kind)),
    });
    let mut skills: BTreeMap<SkillId, usize> = BTreeMap::new();
    for (_, def) in with {
        *skills.entry(def.skill).or_default() += 1;
    }
    let improved = content.items.iter().filter_map(|(_, item)| item.improve);
    let improved = improved.filter(|_| tool.is_some());
    for (profile, skill) in improved {
        let mut steps = content.improve.get(profile).steps.iter();
        if steps.any(|s| tool.is_some_and(|kind| s.uses == ImproveStep::Tool(kind))) {
            skills.entry(skill).or_default();
        }
    }
    let mut skills: Vec<(SkillId, usize)> = skills.into_iter().collect();
    skills.sort_by_key(|&(skill, n)| (Reverse(n), skill));
    skills.into_iter().map(|(skill, _)| skill).collect()
}

/// Whether `a` and `b` are as good as each other for `role`.
fn as_good(content: &Content, role: &Role, a: &Instance, b: &Instance) -> bool {
    let job = match role {
        Role::Tool(_) => Some(Work::All),
        Role::ToolFor(_, skill) => Some(Work::Of(*skill)),
        _ => None,
    };
    let ranked = matches!(role, Role::Weapon | Role::Shield | Role::Bed);
    let ranked = ranked || job.is_some();
    let rank = |i| match job {
        Some(job) => gear::tool_rank(content, i, job),
        None => rarity::rank(content, i),
    };
    let alike = (a.item, a.ql, a.rarity) == (b.item, b.ql, b.rarity);
    alike || (ranked && rank(a) == rank(b))
}

/// Whether the player has another of the item of `new`, which is `id`, that is as good or
/// better, each taken as it is once repaired.
pub(crate) fn has_as_good(
    content: &Content,
    world: &World,
    id: InstanceId,
    new: &Instance,
) -> bool {
    let whole = |i: &Instance| {
        let whole = Instance {
            ql: i.best,
            ..i.clone()
        };
        rarity::rank(content, &whole)
    };
    let least = whole(new);
    let mut all = world.bank.instances.of_with(new.item);
    all.any(|(other, i, _)| other != id && whole(i) >= least)
}

/// A thing as a notice names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    /// Which one.
    pub what: Holding,
    /// Its item.
    pub item: ItemId,
    /// Its rarity.
    pub rarity: Rarity,
    /// Its quality then.
    pub ql: Ql,
}

impl Thing {
    /// `what` of `world`, if it is there.
    #[must_use]
    pub fn of(world: &World, what: Holding) -> Option<Thing> {
        let (item, rarity, ql) = match what {
            Holding::Instance(id) => {
                let held = world.bank.instances.get(&id)?;
                (held.item, held.rarity, held.ql)
            }
            Holding::Stack(key) => (key.item, key.rarity, world.bank.stack(key)?.ql()),
        };
        Some(Thing {
            what,
            item,
            rarity,
            ql,
        })
    }
}

/// What came in or got better: which thing, and how it was before, if it was
/// there.
type Came = Vec<(Holding, Option<Instance>)>;

/// Says what of all that `came` took the place of something else in `sim`'s
/// world.
fn tell(sim: &mut Sim, came: &Came, sink: &mut dyn Sink) {
    let content = sim.content.clone();
    let now = InUse::of(sim);
    // Few things that come in are used at once: only those are looked at.
    let mut taken: Vec<(Holding, Role, Rc<Vec<Holding>>)> = Vec::new();
    for &(what, _) in came {
        for role in now.roles_of(what).iter() {
            let there = now.filling(role);
            if there.contains(&what) {
                taken.push((what, role.clone(), there));
            }
        }
    }
    drop(now);
    if taken.is_empty() {
        return;
    }
    // The bank as if none of it had come.
    let bank = sim.world.bank.clone();
    for (what, was) in came {
        match (what, was) {
            (Holding::Instance(id), Some(was)) => {
                sim.world.bank.instances.insert(*id, was.clone());
            }
            (Holding::Instance(id), None) => {
                sim.world.bank.instances.remove_many(*id, u64::MAX);
            }
            (Holding::Stack(key), _) => {
                sim.world.bank.stacks.remove(key);
            }
        }
    }
    let mut events = Vec::new();
    let mut told: BTreeSet<Holding> = BTreeSet::new();
    let mut gone: BTreeSet<(Role, Holding)> = BTreeSet::new();
    let before = InUse::new(&content, &sim.world);
    for (what, role, there) in taken {
        let was = before.filling(&role);
        if told.contains(&what) || was.contains(&what) {
            continue;
        }
        let mut out = was.iter().copied().filter(|old| !there.contains(old));
        let Some(old) = out.find(|&old| !gone.contains(&(role.clone(), old))) else {
            continue;
        };
        gone.insert((role.clone(), old));
        told.insert(what);
        events.push((role, old, what));
    }
    drop(before);
    sim.world.bank = bank;
    for (role, from, to) in events {
        // One that is no better takes no place that is told of: of alike things the
        // one in use changes its number when they are counted.
        let held = |what| match what {
            Holding::Instance(id) => sim.world.bank.instances.get(&id),
            Holding::Stack(_) => None,
        };
        let both = held(from).zip(held(to));
        if both.is_some_and(|(from, to)| as_good(&content, &role, from, to)) {
            continue;
        }
        let of = |what| {
            let mut thing = Thing::of(&sim.world, what)?;
            if let Holding::Instance(id) = what {
                thing.what = Holding::Instance(sim.world.counted_as(id));
            }
            Some(thing)
        };
        // What it was made of is gone: it took the place of nothing.
        if let (Some(from), Some(to)) = (of(from), of(to)) {
            sink.push(Event::TookOver { role, from, to });
        }
    }
}

/// Whether the units of `item` are told of when they are first there: they are
/// used up, stand at home, or are wares.
fn told_once(content: &Content, item: ItemId) -> bool {
    let def = content.items.get(item);
    def.stack && def.home.is_some()
        || def.cure.is_some()
        || def.shoots.as_ref().is_some_and(|s| s.draw.is_none())
        || content.wares.contains(&item)
}

/// Says what took the place of something else by a command: `sim` is the world
/// after it, `before` the one it was given to.
pub(crate) fn after_command(before: &World, sim: &mut Sim, sink: &mut dyn Sink) {
    let mut came: Came = Vec::new();
    let singles = &sim.world.bank.instances;
    for (id, held) in singles.since(&before.bank.instances) {
        let was = before.bank.instances.get(&id);
        // A plain copy that something happened to was there before.
        let was = was.or_else(|| before.bank.instances.get(&singles.taken_from(id)?));
        if was.is_none_or(|was| (was.ql, was.rarity) < (held.ql, held.rarity)) {
            came.push((Holding::Instance(id), was.cloned()));
        }
    }
    for &key in sim.world.bank.stacks.keys() {
        let known = before.records.things.contains_key(&key.item) || before.bank.owns(key.item);
        if !known && told_once(&sim.content, key.item) {
            came.push((Holding::Stack(key), None));
        }
    }
    if !came.is_empty() {
        tell(sim, &came, sink);
    }
}

/// The sink of the time loop: it hands on all it hears, and notes what of it
/// may take over.
pub(crate) struct Ears<'a> {
    to: &'a mut dyn Sink,
    /// The stacks that got units of what is told of once, and how many.
    got: BTreeMap<crate::state::StackKey, u64>,
    /// The number of the next single thing, as the pass began.
    next: u32,
    /// The thing worked on, as it was then.
    worked: Option<(InstanceId, Instance)>,
    content: std::sync::Arc<Content>,
}

impl<'a> Ears<'a> {
    /// The ears of a loop over `sim` that tells `to`.
    pub(crate) fn new(sim: &Sim, to: &'a mut dyn Sink) -> Ears<'a> {
        Ears {
            to,
            got: BTreeMap::new(),
            next: 0,
            worked: None,
            content: sim.content.clone(),
        }
    }

    /// A pass of the loop begins.
    pub(crate) fn begin(&mut self, sim: &Sim) {
        self.got.clear();
        self.next = sim.world.next_instance;
        let target = match &sim.world.activity {
            Activity::Working(work) => work.target,
            _ => None,
        };
        let held = target.and_then(|id| Some((id, sim.world.bank.instances.get(&id)?.clone())));
        self.worked = held;
    }

    /// It is over: says what took the place of something else.
    pub(crate) fn end(&mut self, sim: &mut Sim) {
        let new = InstanceId(self.next)..;
        let singles = &sim.world.bank.instances;
        let new = singles.own().range(new);
        // A plain copy taken into use was there before.
        let new = new.filter(|&(&id, _)| singles.taken_from(id).is_none());
        let mut came: Came = new.map(|(&id, _)| (Holding::Instance(id), None)).collect();
        if let Some((id, was)) = self.worked.take() {
            let held = sim.world.bank.instances.get(&id);
            if held.is_some_and(|i| (was.ql, was.rarity) < (i.ql, i.rarity)) {
                came.push((Holding::Instance(id), Some(was)));
            }
        }
        for (key, n) in &self.got {
            let had = sim.world.records.things.get(&key.item);
            if had.is_some_and(|had| had.count <= *n) {
                came.push((Holding::Stack(*key), None));
            }
        }
        if !came.is_empty() {
            tell(sim, &came, self.to);
        }
    }
}

impl Sink for Ears<'_> {
    fn push(&mut self, e: Event) {
        if let Event::Got { key, count, .. } = &e
            && told_once(&self.content, key.item)
        {
            let n = self.got.entry(*key).or_default();
            *n = n.saturating_add(*count);
        }
        self.to.push(e);
    }

    fn now(&mut self, now: crate::units::Steps) {
        self.to.now(now);
    }
}
