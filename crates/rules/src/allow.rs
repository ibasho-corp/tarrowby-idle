//! What work that takes any of a kind may use (ticket 0660,
//! `docs/design/quality.md` §4): the one rule every system that picks a
//! material by itself reads.
//!
//! An input by a tag takes any item with that tag, but those the player
//! switched off: what is off is never used, live or away. A choice is the
//! [`Taker`]'s own, a recipe's or a trough's, until the player makes one
//! for every taker of the tag; then that one holds, and each own choice
//! waits under it. **Fuel** has only the one for all.
//!
//! Everything is on until the player says, but what the content marks as only
//! used when asked for (`ItemDef::asked`): charcoal is a fuel nobody wants
//! smelted away by accident.
//!
//! Which units of what may be used go first is another thing: the action's
//! [`Pick`]. A rare unit is never taken by itself, whatever is on.
//!
//! What the player names asks nothing here: the fuel of each hearth
//! (`fires`), the cures of the bag (`medicine`), the meals the character may
//! eat (`body`), a seed by its crop and a cutting by its wood, the things a new
//! dish is tried with (`kitchen`), and rare units, picked one by one
//! (`rarity::pass`).
//!
//! **Whoever matches an item against a tag to use it up asks [`Rule`].** The
//! test `whoever_takes_any_of_a_kind_asks_the_rule` names the files that may
//! read an item's tags without it, and why.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::action::{ActionKind, Input};
use crate::ids::{ActionId, ItemId, TagId};
use crate::improve;
use crate::refusal::Refusal;
use crate::roads;
use crate::save::dto::Loader;
use crate::sim::Sim;
use crate::state::{Bank, Pick, PlaySettings, Rarity, World};
use crate::work::plan::lacking_in;

/// The tag of what fills a trough.
// check-text: not player text, a tag
const HAY: &str = "hay";
/// The tag of what a bow shoots.
// check-text: not player text, a tag
const ARROW: &str = "arrow";

/// Who takes any of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Taker {
    /// Nobody by name: only a choice for every taker counts.
    Any,
    /// A piece of work: a recipe, a load, an upgrade, a cast of bait.
    Action(ActionId),
    /// One more field or bed.
    Plot,
    /// A pen, built or widened.
    Pen,
    /// Work on the soil.
    Compost,
    /// The troughs.
    Trough,
    /// The bow a fight opens with.
    Bow,
    /// Who looks after the fires at home: it shows the choice of fuel, for each
    /// hearth has a fuel of its own, and takes the logs a station that needs a fire
    /// burns unasked.
    Hearth,
}

impl Taker {
    /// Those that are no action, with the names they are saved by.
    // check-text: not player text, ids
    const OTHERS: [(Taker, &'static str); 7] = [
        (Taker::Any, "any"),
        (Taker::Plot, "plot"),
        (Taker::Pen, "pen"),
        (Taker::Compost, "compost"),
        (Taker::Trough, "trough"),
        (Taker::Bow, "bow"),
        (Taker::Hearth, "hearth"),
    ];

    /// It as one number: an action's own, the others from the top.
    #[must_use]
    pub fn code(self) -> u16 {
        if let Taker::Action(action) = self {
            return action.0;
        }
        let at = Self::OTHERS.iter().position(|(t, _)| *t == self);
        u16::MAX - u16::try_from(at.unwrap_or(0)).unwrap_or(0)
    }

    /// The taker of the number `code`.
    #[must_use]
    pub fn from_code(code: u16) -> Taker {
        let other = Self::OTHERS.get(usize::from(u16::MAX - code));
        other.map_or(Taker::Action(ActionId(code)), |(taker, _)| *taker)
    }

    /// Its name in a save.
    // check-text: not player text, ids
    fn name(self, content: &Content) -> String {
        if let Taker::Action(action) = self {
            return format!("action:{}", content.actions.names.name(action));
        }
        let own = Self::OTHERS.iter().find(|(t, _)| *t == self);
        own.map_or_else(String::new, |(_, name)| (*name).to_owned())
    }

    /// The taker a save calls `name`.
    fn named(name: &str, load: &mut Loader<'_>) -> Option<Taker> {
        if let Some(action) = name.strip_prefix("action:") {
            return load.action(action).map(Taker::Action);
        }
        let own = Self::OTHERS.iter().find(|(_, n)| *n == name);
        own.map(|(taker, _)| *taker)
    }

    /// Whether it takes any of `tag` for something.
    #[must_use]
    pub fn takes(self, content: &Content, tag: TagId) -> bool {
        let asks = |inputs: &[Input]| {
            let mut inputs = inputs.iter();
            inputs.any(|i| matches!(i, Input::Tag { tag: own, .. } if *own == tag))
        };
        match self {
            Taker::Any => for_all(content, tag),
            Taker::Hearth => for_all(content, tag) || crate::fires::basic(content) == Some(tag),
            Taker::Action(action) => {
                if action.0 >= content.actions.len() {
                    return false;
                }
                let def = content.actions.get(action);
                let parts = def.project.map(|p| &content.projects.get(p).parts);
                asks(&def.inputs)
                    || parts.into_iter().flatten().any(|part| asks(&part.inputs))
                    || (def.kind == ActionKind::Improve
                        && improve::every_material(content, action).contains(&tag))
            }
            Taker::Plot => {
                let farm = &content.tuning.farm;
                let mut more = farm.fields.more.iter().chain(&farm.beds.more);
                more.any(|more| asks(&more.inputs))
            }
            Taker::Pen => {
                let built = content.tuning.ranch.built_of;
                built.is_some_and(|(planks, _, shafts)| tag == planks || tag == shafts)
            }
            Taker::Compost => content.tuning.farm.compost.is_some_and(|(t, _)| t == tag),
            Taker::Trough => hay(content) == Some(tag),
            Taker::Bow => arrow(content) == Some(tag),
        }
    }
}

/// The tag of what fills a trough, if the content has any.
#[must_use]
pub fn hay(content: &Content) -> Option<TagId> {
    content.tags.get(HAY)
}

/// The tag of what a bow shoots, if the content has any.
#[must_use]
pub fn arrow(content: &Content) -> Option<TagId> {
    content.tags.get(ARROW)
}

/// Whether the choice of `tag` is one for the whole game: fuel's.
#[must_use]
pub fn for_all(content: &Content, tag: TagId) -> bool {
    content.tags.name(tag) == content.tuning.fires.tag
}

/// Every item that fits `tag`.
#[must_use]
pub fn fits(content: &Content, tag: TagId) -> &[ItemId] {
    content.items_with_tag.get(&tag).map_or(&[], |all| all)
}

/// What the player switched on or off of a tag, where it isn't so by itself.
type Said = BTreeMap<ItemId, bool>;

/// What the player said may be used.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    /// For every taker of a tag, over what each has of its own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    all: BTreeMap<TagId, Said>,
    /// Each taker's own, by its [`Taker::code`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    own: BTreeMap<u16, BTreeMap<TagId, Said>>,
}

impl Choices {
    /// Whether nothing was ever said.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.own.is_empty()
    }

    /// What holds for `taker` of `tag`, if anything was said.
    fn of(&self, taker: Taker, tag: TagId) -> Option<&Said> {
        let own = || self.own.get(&taker.code())?.get(&tag);
        self.all.get(&tag).or_else(own)
    }
}

/// What `taker` may use of `tag`.
#[derive(Clone, Copy, Debug)]
pub struct Rule<'a> {
    content: &'a Content,
    /// Who takes it.
    pub taker: Taker,
    /// Any of what.
    pub tag: TagId,
    said: Option<&'a Said>,
}

impl<'a> Rule<'a> {
    /// The rule for `taker` of `tag` as `settings` have it.
    #[must_use]
    pub fn new(
        content: &'a Content,
        settings: &'a PlaySettings,
        (taker, tag): (Taker, TagId),
    ) -> Rule<'a> {
        let said = settings.allow.of(taker, tag);
        Rule {
            content,
            taker,
            tag,
            said,
        }
    }

    /// Whether `item` is on until the player says otherwise.
    #[must_use]
    pub fn at_first(&self, item: ItemId) -> bool {
        !self.content.items.get(item).asked.contains(&self.tag)
    }

    /// Whether `item` fits, switched on or not.
    #[must_use]
    pub fn fits(&self, item: ItemId) -> bool {
        self.content.items.get(item).tags.contains(&self.tag)
    }

    /// Whether `item` may be used.
    #[must_use]
    pub fn may(&self, item: ItemId) -> bool {
        let said = self.said.and_then(|said| said.get(&item).copied());
        self.fits(item) && said.unwrap_or_else(|| self.at_first(item))
    }

    /// Whether the player changed anything of it.
    #[must_use]
    pub fn chosen(&self) -> bool {
        self.said.is_some_and(|said| !said.is_empty())
    }

    /// Whether `item` may be used, and nothing else.
    #[must_use]
    pub fn only(&self, item: ItemId) -> bool {
        let mut all = fits(self.content, self.tag).iter();
        self.may(item) && all.all(|&other| other == item || !self.may(other))
    }

    /// Whether nothing may be used.
    #[must_use]
    pub fn all_off(&self) -> bool {
        !fits(self.content, self.tag).iter().any(|&i| self.may(i))
    }

    /// Why there is too little: what `pick` may take of what is on ran out. Of
    /// what is off, the one `bank` holds most of is named, and what the player
    /// switched off before what is off by itself. Where the player said nothing and
    /// locked what is on, the lock is why.
    #[must_use]
    pub fn lacking(&self, bank: &Bank, pick: Pick) -> Refusal {
        let off = fits(self.content, self.tag).iter();
        let off = off.copied().filter(|&item| !self.may(item));
        let held = off.map(|item| (free(bank, item, pick), item));
        let most = held
            .filter(|(n, _)| *n > 0)
            .max_by_key(|&(n, item)| (self.at_first(item), n, std::cmp::Reverse(item)));
        let locked = |&item: &ItemId| {
            let mut stacks = bank.stacks_of(item);
            self.may(item) && stacks.any(|(key, s)| key.is_plain() && s.locked)
        };
        let locked = || fits(self.content, self.tag).iter().any(locked);
        let off = match most {
            _ if self.all_off() => Off::All,
            _ if !self.chosen() && locked() => {
                return lacking_in(Refusal::NoneOf(self.tag), pick);
            }
            Some((_, item)) => Off::Held(item),
            None if self.chosen() => Off::Others,
            None => return lacking_in(Refusal::NoneOf(self.tag), pick),
        };
        Refusal::NoneAllowed(self.taker, self.tag, off)
    }
}

/// What of a kind the player switched off, where what is on ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Off {
    /// All of it.
    All,
    /// This, which the bank holds.
    Held(ItemId),
    /// Some, of which the bank holds none.
    Others,
}

/// How many units and single things of `item` in `bank` work may take as `pick`
/// says: none that is locked or rare.
#[must_use]
pub fn free(bank: &Bank, item: ItemId, pick: Pick) -> u64 {
    let stacks = bank.stacks_of(item);
    let stacks = stacks.filter(|(key, s)| key.is_plain() && !s.locked);
    let units: u64 = stacks.map(|(_, s)| s.count_of(pick)).sum();
    let fits = |ql: crate::units::Ql| !matches!(pick, Pick::Only(only) if only != ql.band());
    let singles = bank.instances.of_with(item);
    let singles = singles.filter(|(_, i, _)| !i.locked && i.rarity == Rarity::Common && fits(i.ql));
    units.saturating_add(singles.map(|(_, _, n)| n).sum())
}

/// The rule for `taker` of `tag` in `world`.
#[must_use]
pub fn rule<'a>(content: &'a Content, world: &'a World, taker: Taker, tag: TagId) -> Rule<'a> {
    Rule::new(content, &world.settings, (taker, tag))
}

/// Whether one choice for every taker of `tag` holds.
#[must_use]
pub fn everywhere(content: &Content, world: &World, tag: TagId) -> bool {
    for_all(content, tag) || world.settings.allow.all.contains_key(&tag)
}

/// What the player asks of a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Allow {
    /// This item may be used, or not.
    Item(ItemId, bool),
    /// This item may be used, and nothing else: in one go, so that work under way
    /// is never without.
    Only(ItemId),
    /// Nothing may.
    Nothing,
    /// As it was before the player said anything.
    AtFirst,
    /// What holds for this taker holds for every one of the tag; or each has
    /// its own again.
    Everywhere(bool),
}

/// Changes what `taker` may use of `tag`: `Unknown` for a taker that takes none
/// of it, and for an item that doesn't fit.
pub(crate) fn apply(
    sim: &mut Sim,
    (taker, tag): (Taker, TagId),
    what: Allow,
) -> Result<(), Refusal> {
    let content = std::sync::Arc::clone(&sim.content);
    let known = content.items_with_tag.contains_key(&tag) && taker.takes(&content, tag);
    let fuel = for_all(&content, tag);
    let fits_it = match what {
        Allow::Item(item, _) | Allow::Only(item) => fits(&content, tag).contains(&item),
        Allow::Everywhere(_) => !fuel,
        Allow::Nothing | Allow::AtFirst => true,
    };
    if !known || !fits_it {
        return Err(Refusal::Unknown);
    }
    let was = rule(&content, &sim.world, taker, tag);
    let first = |item: ItemId| was.at_first(item);
    let mut said = was.said.cloned().unwrap_or_default();
    let choices = &sim.world.settings.allow;
    let mut for_every = fuel || choices.all.contains_key(&tag);
    match what {
        Allow::Item(item, on) if on == first(item) => {
            said.remove(&item);
        }
        Allow::Item(item, on) => {
            said.insert(item, on);
        }
        Allow::Only(only) => {
            let all = fits(&content, tag).iter();
            let changed = all.filter(|&&item| first(item) != (item == only));
            said = changed.map(|&item| (item, item == only)).collect();
        }
        Allow::Nothing => {
            let on = fits(&content, tag).iter().filter(|&&item| first(item));
            said = on.map(|&item| (item, false)).collect();
        }
        Allow::AtFirst => said.clear(),
        Allow::Everywhere(true) => for_every = true,
        Allow::Everywhere(false) => {
            // Each taker's own waited under it.
            sim.world.settings.allow.all.remove(&tag);
            return Ok(());
        }
    }
    let choices = &mut sim.world.settings.allow;
    if for_every {
        if fuel && said.is_empty() {
            choices.all.remove(&tag);
        } else {
            choices.all.insert(tag, said);
        }
        return Ok(());
    }
    // Work goes from one road to the next: they share it.
    let same = match taker {
        Taker::Action(action) => roads::same_grade(&content, action),
        _ => Vec::new(),
    };
    let same = same.into_iter().map(Taker::Action).chain([taker]);
    for code in same.map(Taker::code).collect::<BTreeSet<u16>>() {
        choices.put(code, tag, said.clone());
    }
    Ok(())
}

impl Choices {
    /// Keeps `said` as the own choice of the taker `code` for `tag`; nothing
    /// said is nothing kept.
    fn put(&mut self, code: u16, tag: TagId, said: Said) {
        let own = self.own.entry(code).or_default();
        if said.is_empty() {
            own.remove(&tag);
        } else {
            own.insert(tag, said);
        }
        if own.is_empty() {
            self.own.remove(&code);
        }
    }
}

/// What holds for one taker of a tag, saved by ids.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AllowDto {
    /// Who; empty for every taker.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub taker: String,
    /// The tag.
    pub tag: String,
    /// What was switched on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// What was switched off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
}

/// `choices`, saved.
pub(crate) fn save(choices: &Choices, content: &Content) -> Vec<AllowDto> {
    let row = |taker: String, tag: TagId, said: &Said| {
        let of = |on: bool| {
            let those = said.iter().filter(|(_, is)| **is == on);
            let those = those.map(|(item, _)| content.items.names.name(*item).to_owned());
            those.collect()
        };
        AllowDto {
            taker,
            tag: content.tags.name(tag).to_owned(),
            on: of(true),
            off: of(false),
        }
    };
    let all = choices.all.iter();
    let all = all.map(|(tag, said)| row(String::new(), *tag, said));
    let own = choices.own.iter().flat_map(|(code, tags)| {
        let taker = Taker::from_code(*code).name(content);
        tags.iter()
            .map(move |(tag, said)| row(taker.clone(), *tag, said))
    });
    all.chain(own).collect()
}

/// The choices back. A taker, a tag or an item this content lacks, or that no
/// longer go together, is dropped.
pub(crate) fn load(rows: Vec<AllowDto>, load: &mut Loader<'_>) -> Choices {
    let content = load.content;
    let mut choices = Choices::default();
    for row in rows {
        let taker = if row.taker.is_empty() {
            None
        } else {
            let Some(taker) = Taker::named(&row.taker, load) else {
                continue;
            };
            Some(taker)
        };
        let Some(tag) = load.tag(&row.tag) else {
            continue;
        };
        let odd = |taker: Taker| for_all(content, tag) || !taker.takes(content, tag);
        if taker.is_some_and(odd) {
            continue;
        }
        let mut said = Said::new();
        for (names, on) in [(&row.on, true), (&row.off, false)] {
            for item in names.iter().filter_map(|name| load.item(name)) {
                let def = content.items.get(item);
                if def.tags.contains(&tag) && def.asked.contains(&tag) == on {
                    said.insert(item, on);
                }
            }
        }
        match taker {
            Some(taker) => choices.put(taker.code(), tag, said),
            None if for_all(content, tag) && said.is_empty() => {}
            None => {
                choices.all.insert(tag, said);
            }
        }
    }
    choices
}

/// Why work stopped for want of what may be used, in the one text a stop is
/// saved as: the taker, the tag, and what is off.
// check-text: not player text, ids
pub(crate) fn stop_save(content: &Content, (taker, tag): (Taker, TagId), off: Off) -> String {
    let off = match off {
        Off::All => "all",
        Off::Held(item) => content.items.names.name(item),
        Off::Others => "",
    };
    format!("{}|{}|{off}", taker.name(content), content.tags.name(tag))
}

/// The same back; an item this content lacks is some other.
pub(crate) fn stop_load(text: &str, load: &mut Loader<'_>) -> Option<(Taker, TagId, Off)> {
    let mut parts = text.split('|');
    let (taker, tag, off) = (parts.next()?, parts.next()?, parts.next()?);
    let off = match off {
        "all" => Off::All,
        item => load.item(item).map_or(Off::Others, Off::Held),
    };
    Some((Taker::named(taker, load)?, load.tag(tag)?, off))
}
