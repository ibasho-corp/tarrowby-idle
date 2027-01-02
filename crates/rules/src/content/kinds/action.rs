//! Actions: what a skill's cards and recipes do, with their requirements,
//! tools, inputs and outputs. Declared by ticket 0201; filled by ticket
//! 0203 (gathering and making; effects and daily limits come with their
//! systems).

use serde::Deserialize;

use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::casket::{RawVein, VeinDef, resolve_vein};
use crate::ids::{
    ActionId, ImproveId, ItemId, LootId, ProjectId, SkillId, SpeciesId, TagId, ToolKind, TrackId,
};
use crate::units::{Chance, Dec, Mult, Pts, Ql, Steps, Worth};

/// What sets a limit to the quality of what a `Make` brings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum QlBy {
    /// The skill, and what it uses.
    #[default]
    Skill,
    /// What it uses alone, however low the skill: a patient's thanks
    /// (`docs/design/combat.md` §6).
    Inputs,
}

/// What an action does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum ActionKind {
    /// Takes from the land: outputs, finds or both. It may use bait.
    #[default]
    Gather,
    /// Turns inputs into outputs.
    Make,
    /// Raises an item's quality.
    Improve,
    /// Puts power on an item.
    Enchant,
    /// Rests.
    Rest,
    /// Cuts up a corpse.
    Butcher,
    /// Adds to a project.
    Build,
    /// Looks after plots or animals.
    Tend,
    /// Prays.
    Pray,
    /// Meditates.
    Meditate,
    /// Practises a skill.
    Practice,
    /// Goes on by itself for hours in a station's room, beside whatever the
    /// character does: put in by a load, never started (`crate::projects`).
    Burn,
    /// Looks for a vein of what another action mines (`crate::veins`).
    Prospect,
    /// A wood that can be planted in the grove, never started (`crate::grove`).
    Grow,
}

/// A requirement as content writes it: `Skill("woodcutting", "5")`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawReq {
    /// A skill at this level or above.
    Skill(String, Dec<Pts>),
    /// A station.
    Station(String),
    /// A track at this level or above.
    Track(String, u8),
    /// An item owned.
    Item(String),
    /// A bought upgrade.
    Upgrade(String),
}

/// A requirement to start an action, enter an area or buy an offer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Req {
    /// A skill at this level or above.
    Skill(SkillId, Pts),
    /// A built station.
    Station(ProjectId),
    /// A track at this level or above.
    Track(TrackId, u8),
    /// An item owned.
    Item(ItemId),
    /// A bought upgrade, by its content id.
    Upgrade(String),
}

/// Whether an action needs its tool, or only goes better with one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Need {
    /// It can't start without one.
    #[default]
    Required,
    /// It goes better with one.
    Helps,
}

/// A tool an action uses, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawToolUse {
    /// The kind of tool.
    pub kind: String,
    /// Whether it is required.
    #[serde(default)]
    pub need: Need,
}

/// A tool an action uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolUse {
    /// The kind of tool.
    pub kind: ToolKind,
    /// Whether it is required.
    pub need: Need,
}

fn one() -> u32 {
    1
}

fn yes() -> bool {
    true
}

/// An input as content writes it: `Item(item: "log", count: 1)`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawInput {
    /// One item.
    Item {
        /// The item.
        item: String,
        /// How many (1 if not written).
        #[serde(default = "one")]
        count: u32,
        /// The lowest quality taken.
        #[serde(default)]
        min_ql: Option<Dec<Ql>>,
    },
    /// Any item with a tag.
    Tag {
        /// The tag.
        tag: String,
        /// How many (1 if not written).
        #[serde(default = "one")]
        count: u32,
        /// The lowest quality taken.
        #[serde(default)]
        min_ql: Option<Dec<Ql>>,
    },
}

/// What an action consumes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// One item.
    Item {
        /// The item.
        item: ItemId,
        /// How many.
        count: u32,
        /// The lowest quality taken.
        min_ql: Option<Ql>,
    },
    /// Any item with a tag.
    Tag {
        /// The tag.
        tag: TagId,
        /// How many.
        count: u32,
        /// The lowest quality taken.
        min_ql: Option<Ql>,
    },
}

fn one_one() -> (u32, u32) {
    (1, 1)
}

/// An output as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawOutput {
    /// The item.
    pub item: String,
    /// The fewest and most made ((1, 1) if not written).
    #[serde(default = "one_one")]
    pub count: (u32, u32),
    /// The chance it is made at all (certain if not written).
    #[serde(default)]
    pub chance: Option<Dec<Chance>>,
}

/// What an action makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The item.
    pub item: ItemId,
    /// The fewest and most made.
    pub count: (u32, u32),
    /// The chance it is made at all.
    pub chance: Chance,
}

/// What an action has to do with the ranch's animals, as content writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RawHerd {
    /// The kinds of animal it is for (none written: any of the pens).
    pub of: Vec<String>,
    /// How many grown ones it asks for (1 if not written; those that give
    /// `store`, where that is written).
    pub need: Option<u16>,
    /// The condition a success gives the animal of them that is worst off.
    pub tends: u8,
    /// The product a success brings in from the fullest store of them.
    pub store: Option<String>,
    /// Whether each attempt only empties the fullest store there is.
    pub rounds: bool,
    /// The kind whose trust a success wins.
    pub tames: Option<String>,
}

/// What an action has to do with the ranch's animals.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HerdDef {
    /// The kinds of animal it is for (none: any of the pens).
    pub of: Vec<SpeciesId>,
    /// How many grown ones it asks for.
    pub need: u16,
    /// The condition a success gives the animal that is worst off.
    pub tends: u8,
    /// The product a success brings in from the fullest store.
    pub store: Option<ItemId>,
    /// Whether each attempt only empties the fullest store there is.
    pub rounds: bool,
    /// The kind whose trust a success wins.
    pub tames: Option<SpeciesId>,
}

/// What a rock face uncovers, as content writes it (`crate::veins`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFace {
    /// The chance of a vein at each success, before any help.
    pub chance: Dec<Chance>,
    /// What each attempt without one adds.
    pub creep: Dec<Chance>,
    /// The chance of the first vein of an ore never found yet.
    pub first: Dec<Chance>,
    /// What each attempt without one adds until then.
    pub first_creep: Dec<Chance>,
}

impl RawFace {
    const fn built(&self) -> FaceDef {
        FaceDef {
            chance: self.chance.0,
            creep: self.creep.0,
            first: self.first.0,
            first_creep: self.first_creep.0,
        }
    }
}

/// What a rock face uncovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceDef {
    /// The chance of a vein at each success, before any help.
    pub chance: Chance,
    /// What each attempt without one adds.
    pub creep: Chance,
    /// The chance of the first vein of an ore never found yet.
    pub first: Chance,
    /// What each attempt without one adds until then.
    pub first_creep: Chance,
}

/// The tree a `Grow` row is, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTree {
    /// The log it is felled for.
    pub log: String,
    /// The heart of an old one that was well tended.
    #[serde(default)]
    pub heart: Option<String>,
    /// The sure material an ancient one may give too, and how much age brings one.
    #[serde(default)]
    pub clear: Option<(String, Dec<Steps>)>,
    /// How long it takes to be grown; three times that and it is old, six times and ancient.
    pub grows: Dec<Steps>,
}

/// The tree a `Grow` row is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeDef {
    /// The log it is felled for.
    pub log: ItemId,
    /// The heart of an old one that was well tended.
    pub heart: Option<ItemId>,
    /// The sure material an ancient one may give too, and how much age brings one.
    pub clear: Option<(ItemId, Steps)>,
    /// How long it takes to be grown, in steps (1 or more).
    pub grows: u32,
}

/// An action as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawAction {
    /// Its id (a template's, with `{m}`, before expansion).
    pub id: String,
    /// The materials a template row is written over (after expansion, its
    /// copy's one material).
    #[serde(default)]
    pub over: Vec<String>,
    /// The skill it uses and raises.
    pub skill: String,
    /// What it does.
    pub kind: ActionKind,
    /// The page tab it shows on.
    #[serde(default)]
    pub tab: Option<String>,
    /// How long one attempt takes at the start.
    pub time: Dec<Steps>,
    /// How short an attempt can get (`time` if not written).
    #[serde(default)]
    pub min_time: Option<Dec<Steps>>,
    /// Its difficulty.
    pub difficulty: Dec<Pts>,
    /// What it needs before it starts.
    #[serde(default)]
    pub requires: Vec<RawReq>,
    /// The tool it uses.
    #[serde(default)]
    pub tool: Option<RawToolUse>,
    /// The station it needs.
    #[serde(default)]
    pub station: Option<String>,
    /// What it consumes.
    #[serde(default)]
    pub inputs: Vec<RawInput>,
    /// For gathering that its `inputs` only speed up: how many times as long an
    /// attempt takes without them (if not written, it needs them).
    #[serde(default)]
    pub without: Option<Dec<Mult>>,
    /// The item it is better with, which it keeps ([`crate::work::ware`]).
    #[serde(default)]
    pub ware: Option<String>,
    /// The entry of the page's list it shares with the same work on other
    /// materials (`planks`): the player says there which one.
    #[serde(default)]
    pub one_of: Option<String>,
    /// The share of the inputs a failure consumes, each floored (if not
    /// written, half for a `Make` and all for the others).
    #[serde(default)]
    pub fail_consumes: Option<Dec<Mult>>,
    /// What it makes.
    #[serde(default)]
    pub outputs: Vec<RawOutput>,
    /// For a `Make` that is done for coins: the fewest and most a success pays
    /// at quality 50 (`crate::work::pay`).
    #[serde(default)]
    pub pays: Option<(Dec<Worth>, Dec<Worth>)>,
    /// A loot table rolled on success.
    #[serde(default)]
    pub extra: Option<String>,
    /// A gathering source's highest quality.
    #[serde(default)]
    pub source_cap: Option<Dec<Ql>>,
    /// The spread of quality made, as shares of the target ((0.6, 1) if
    /// not written).
    #[serde(default)]
    pub ql_spread: Option<(Dec<Mult>, Dec<Mult>)>,
    /// What sets a limit to the quality made (the skill and the inputs, if not written).
    #[serde(default)]
    pub ql_by: QlBy,
    /// Skill gained per ten seconds of attempt.
    pub base_gain: Dec<Pts>,
    /// The share of gain a failure gives, over the skill's.
    #[serde(default)]
    pub fail_gain: Option<Dec<Mult>>,
    /// Whether a lucky moment can come to it and make what it brings rare
    /// (yes if not written).
    #[serde(default = "yes")]
    pub rarity: bool,
    /// Whether it always succeeds.
    #[serde(default)]
    pub never_fails: bool,
    /// Whether it is hidden until found (`crate::kitchen`).
    #[serde(default)]
    pub hidden: bool,
    /// Its own icon id, over its first output's.
    #[serde(default)]
    pub icon: Option<String>,
    /// For a `Build`: the project each success sets a piece of. What it takes
    /// is the project's, piece by piece, and a miss uses nothing.
    #[serde(default)]
    pub project: Option<String>,
    /// For an `Improve`: the grade of a station it upgrades, and the profile of its passes.
    /// Its `inputs` are what a step that uses them takes.
    #[serde(default)]
    pub upgrades: Option<(String, String)>,
    /// What it has to do with the ranch's animals.
    #[serde(default)]
    pub herd: Option<RawHerd>,
    /// For a rock face: what it uncovers.
    #[serde(default)]
    pub face: Option<RawFace>,
    /// For ore: the veins it is mined from.
    #[serde(default)]
    pub vein: Option<RawVein>,
    /// For a `Prospect`: the action that mines what it looks for.
    #[serde(default)]
    pub seeks: Option<String>,
    /// For a `Grow`: the tree it is.
    #[serde(default)]
    pub tree: Option<RawTree>,
    /// For a trail: how many signs it has, the item at its end and how many of it
    /// (`crate::trail`).
    #[serde(default)]
    pub trail: Option<(u32, String, u32)>,
}

/// An action, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDef {
    /// Its id.
    pub id: String,
    /// The skill it uses and raises.
    pub skill: SkillId,
    /// What it does.
    pub kind: ActionKind,
    /// The page tab it shows on.
    pub tab: Option<String>,
    /// How long one attempt takes at the start, in steps (1 or more).
    pub time: u32,
    /// How short an attempt can get, in steps (1 or more, at most `time`).
    pub min_time: u32,
    /// Its difficulty.
    pub difficulty: Pts,
    /// What it needs before it starts.
    pub requires: Vec<Req>,
    /// The tool it uses.
    pub tool: Option<ToolUse>,
    /// The station it needs.
    pub station: Option<ProjectId>,
    /// What it consumes.
    pub inputs: Vec<Input>,
    /// How many times as long an attempt takes without the inputs, where they only
    /// speed it up: work begun with them goes on without when they run out
    /// ([`crate::state::Work::without`]).
    pub without: Option<Mult>,
    /// The item it is better with, which it keeps ([`crate::work::ware`]).
    pub ware: Option<ItemId>,
    /// The entry of the page's list it shares with the same work on other
    /// materials (`planks`). No rule asks for it.
    pub one_of: Option<String>,
    /// The share of the inputs a failure consumes.
    pub fail_consumes: Mult,
    /// What it makes.
    pub outputs: Vec<Output>,
    /// The fewest and most a success pays at quality 50.
    pub pays: Option<(Worth, Worth)>,
    /// A loot table rolled on success.
    pub extra: Option<LootId>,
    /// A gathering source's highest quality.
    pub source_cap: Option<Ql>,
    /// The spread of quality made, as shares of the target.
    pub ql_spread: (Mult, Mult),
    /// What sets a limit to the quality made.
    pub ql_by: QlBy,
    /// Skill gained per ten seconds of attempt.
    pub base_gain: Pts,
    /// The share of gain a failure gives, over the skill's.
    pub fail_gain: Option<Mult>,
    /// Whether a lucky moment can come to it and make what it brings rare.
    pub rarity: bool,
    /// Whether it always succeeds.
    pub never_fails: bool,
    /// Whether it is hidden until found.
    pub hidden: bool,
    /// Its own icon id.
    pub icon: Option<String>,
    /// For a `Build`: the project it sets pieces of.
    pub project: Option<ProjectId>,
    /// For an `Improve`: the grade of a station it upgrades, and by which profile.
    pub upgrades: Option<(ProjectId, ImproveId)>,
    /// What it has to do with the ranch's animals.
    pub herd: Option<HerdDef>,
    /// For a rock face: what it uncovers.
    pub face: Option<FaceDef>,
    /// For ore: the veins it is mined from.
    pub vein: Option<VeinDef>,
    /// For a `Prospect`: the action that mines what it looks for.
    pub seeks: Option<ActionId>,
    /// For a `Grow`: the tree it is.
    pub tree: Option<TreeDef>,
    /// For a trail: how many signs it has, the item at its end and how many of it (each 1
    /// or more).
    pub trail: Option<(u32, ItemId, u32)>,
}

impl ActionDef {
    /// Every item a success can give: its outputs, then what its `extra`
    /// table holds, then what lies at the end of its trail.
    pub fn gives<'a>(&'a self, content: &'a Content) -> impl Iterator<Item = ItemId> + 'a {
        let finds = self.extra.map(|t| content.loot.get(t));
        let rows = finds
            .into_iter()
            .flat_map(|t| t.always.iter().chain(&t.entries));
        self.outputs
            .iter()
            .map(|o| o.item)
            .chain(rows.map(|r| r.item))
            .chain(self.trail.map(|(_, leaves, _)| leaves))
    }

    /// Whether an attempt uses up `item`, by itself or as one of a kind.
    #[must_use]
    pub fn uses_up(&self, content: &Content, item: ItemId) -> bool {
        self.units_of(content, item) > 0
    }

    /// How many units of `item` it can use up: the counts of the inputs it fits, summed.
    #[must_use]
    pub fn units_of(&self, content: &Content, item: ItemId) -> u32 {
        let counts = self.inputs.iter().map(|input| match input {
            Input::Item {
                item: own, count, ..
            } if *own == item => *count,
            Input::Tag { tag, count, .. } if content.items.get(item).tags.contains(tag) => *count,
            _ => 0,
        });
        counts.fold(0, u32::saturating_add)
    }

    /// Whether what it brings is all in its `extra` table: a walk or a
    /// cast, which finds one thing or another.
    #[must_use]
    pub const fn only_finds(&self) -> bool {
        self.outputs.is_empty() && self.extra.is_some()
    }

    /// Whether it is gathering that never runs out of itself: it brings things in,
    /// needs nothing for them (bait only helps: `without`), and what it brings isn't
    /// waiting in an animal's store. Work that ends by itself goes back to it
    /// (`crate::work::ended`). A vein runs out, but its rock doesn't.
    #[must_use]
    pub fn gathers(&self) -> bool {
        let brings = !self.outputs.is_empty()
            || self.extra.is_some()
            || self.seeks.is_some()
            || self.trail.is_some();
        let stored = self.herd.as_ref().is_some_and(|h| h.store.is_some());
        matches!(self.kind, ActionKind::Gather | ActionKind::Prospect)
            && brings
            && (self.inputs.is_empty() || self.without.is_some())
            && !stored
    }

    /// Whether it goes on with a full bank, what has no room going to the hold
    /// ([`crate::hold`]): gathering. A craft uses things up, so it stops, and a corpse
    /// waits.
    #[must_use]
    pub fn gathers_on(&self) -> bool {
        self.kind == ActionKind::Gather || self.only_finds()
    }

    /// Whether what it brings waits where it is while the hold is full too: ore in its
    /// vein, and what an animal gave.
    #[must_use]
    pub fn leaves(&self) -> bool {
        self.vein.is_some() || self.herd.is_some()
    }
}

/// The default spread of quality made: 60% to 100% of the target.
pub const QL_SPREAD: (Mult, Mult) = (Mult(6_000), Mult::ONE);

fn steps(d: Dec<Steps>) -> u32 {
    u32::try_from(d.0.0).unwrap_or(u32::MAX)
}

/// Built inputs.
pub fn resolve_inputs(raw: &[RawInput], at: &Origin, cx: &mut Cx) -> Vec<Input> {
    raw.iter()
        .map(|i| match i {
            RawInput::Item {
                item,
                count,
                min_ql,
            } => Input::Item {
                item: cx.item(at, item),
                count: *count,
                min_ql: min_ql.map(|q| q.0),
            },
            RawInput::Tag { tag, count, min_ql } => Input::Tag {
                tag: cx.tag(at, tag),
                count: *count,
                min_ql: min_ql.map(|q| q.0),
            },
        })
        .collect()
}

/// Built ties to the ranch's animals.
fn resolve_herd(raw: &RawHerd, at: &Origin, cx: &mut Cx) -> HerdDef {
    let asks = u16::from(raw.tames.is_none() && !raw.rounds);
    HerdDef {
        of: raw.of.iter().map(|s| cx.species(at, s)).collect(),
        need: raw.need.unwrap_or(asks),
        tends: raw.tends,
        store: cx.opt(at, raw.store.as_ref(), Cx::item),
        rounds: raw.rounds,
        tames: cx.opt(at, raw.tames.as_ref(), Cx::species),
    }
}

/// Checks that a hidden recipe can be found by its ingredients: a `Make` of
/// few enough, no item or kind of item twice (two of one kind would share the
/// stack chosen for it).
fn check_hidden(raw: &RawAction, at: &Origin, cx: &mut Cx) {
    if raw.hidden {
        let mut names: Vec<_> = (raw.inputs.iter())
            .map(|input| match input {
                RawInput::Item { item, .. } => (false, item),
                RawInput::Tag { tag, .. } => (true, tag),
            })
            .collect();
        names.sort_unstable();
        let twice = names.windows(2).any(|two| two[0] == two[1]);
        let most = crate::kitchen::SLOTS;
        if raw.kind != ActionKind::Make || raw.inputs.len() > most || twice {
            cx.error(
                at,
                Some("hidden"),
                format!(
                    "action `{}` is hidden, so it is found by its ingredients: \
                     it must be a `Make` of at most {most} different inputs",
                    raw.id
                ),
            );
        }
    }
}

/// A `Build` alone sets pieces of a project, and a `Prospect` alone has something
/// it `seeks`.
fn check_kind(raw: &RawAction, at: &Origin, cx: &mut Cx) {
    if raw.project.is_some() && (raw.kind != ActionKind::Build || !raw.inputs.is_empty()) {
        cx.error(
            at,
            Some("project"),
            format!(
                "action `{}` sets pieces of a project: it must be a `Build` with no \
                 `inputs`, which are the project's",
                raw.id
            ),
        );
    }
    if raw.upgrades.is_some() && (raw.kind != ActionKind::Improve || raw.inputs.is_empty()) {
        cx.error(
            at,
            Some("upgrades"),
            format!(
                "action `{}` upgrades a station: it must be an `Improve` with `inputs`",
                raw.id
            ),
        );
    }
    if raw.ql_by == QlBy::Inputs && (raw.kind != ActionKind::Make || raw.inputs.is_empty()) {
        cx.error(
            at,
            Some("ql_by"),
            format!(
                "action `{}` has the quality of its inputs: it must be a `Make` with some",
                raw.id
            ),
        );
    }
    if raw.seeks.is_some() != (raw.kind == ActionKind::Prospect) {
        cx.error(
            at,
            Some("seeks"),
            format!(
                "action `{}`: a `Prospect`, and nothing else, `seeks`",
                raw.id
            ),
        );
    }
}

/// How much longer gathering takes without what only speeds it up.
fn without(raw: &RawAction, at: &Origin, cx: &mut Cx) -> Option<Mult> {
    let times = raw.without?.0;
    if raw.kind != ActionKind::Gather || raw.inputs.is_empty() || times < Mult::ONE {
        cx.error(
            at,
            Some("without"),
            format!(
                "action `{}` goes on `without` its inputs: it must be a `Gather` that has \
                 some, and take at least as long",
                raw.id
            ),
        );
    }
    Some(times)
}

/// What a `Make` done for coins pays.
fn pays(raw: &RawAction, at: &Origin, cx: &mut Cx) -> Option<(Worth, Worth)> {
    let (least, most) = raw.pays?;
    if raw.kind != ActionKind::Make || !raw.outputs.is_empty() || raw.extra.is_some() {
        cx.error(
            at,
            Some("pays"),
            format!(
                "action `{}` pays coins: it must be a `Make` that gives nothing else",
                raw.id
            ),
        );
    }
    let (least, most) = cx.range(at, "pays", (least.0.0, most.0.0));
    Some((Worth(least), Worth(most)))
}

/// The tree of a `Grow` row, and an error for a row that is half of one.
fn tree(raw: &RawAction, at: &Origin, cx: &mut Cx) -> Option<TreeDef> {
    let grows = raw.kind == ActionKind::Grow;
    if grows != raw.tree.is_some() || (grows && raw.inputs.len() != 1) {
        cx.error(
            at,
            Some("tree"),
            format!(
                "action `{}`: a `Grow` has a `tree` and one input, its cutting, and nothing else has",
                raw.id
            ),
        );
    }
    let tree = raw.tree.as_ref()?;
    Some(TreeDef {
        log: cx.item(at, &tree.log),
        heart: cx.opt(at, tree.heart.as_ref(), Cx::item),
        clear: tree
            .clear
            .as_ref()
            .map(|(item, wait)| (cx.item(at, item), wait.0)),
        grows: tree.grows.0.clamp_u32().max(1),
    })
}

/// The trail of a row, which uses nothing and brings only small finds on the way.
fn trail(raw: &RawAction, at: &Origin, cx: &mut Cx) -> Option<(u32, ItemId, u32)> {
    let (signs, leaves, count) = raw.trail.as_ref()?;
    let gathers = raw.kind == ActionKind::Gather && raw.inputs.is_empty();
    if !gathers || !raw.outputs.is_empty() || raw.vein.is_some() || *signs.min(count) == 0 {
        cx.error(
            at,
            Some("trail"),
            format!(
                "action `{}` is a `trail`: it must be a `Gather` with a sign or more, one \
                 item or more at its end, and no `inputs`, `outputs` or `vein`",
                raw.id
            ),
        );
    }
    Some(((*signs).max(1), cx.item(at, leaves), (*count).max(1)))
}

/// Builds `raw`; checks its times, counts and that a `Make` consumes
/// something.
pub fn resolve(raw: &RawAction, at: &Origin, cx: &mut Cx) -> ActionDef {
    let time = steps(raw.time);
    let min_time = raw.min_time.map_or(time, steps);
    if min_time > time {
        cx.error(
            at,
            Some("min_time"),
            format!("action `{}`: `min_time` is longer than `time`", raw.id),
        );
    }
    if raw.kind == ActionKind::Make && raw.inputs.is_empty() {
        cx.error(
            at,
            None,
            format!(
                "action `{}` makes something from nothing: give it `inputs`",
                raw.id
            ),
        );
    }
    check_hidden(raw, at, cx);
    let inputs = resolve_inputs(&raw.inputs, at, cx);
    let outputs = raw
        .outputs
        .iter()
        .map(|o| Output {
            item: cx.item(at, &o.item),
            count: cx.range(at, "count", o.count),
            chance: Cx::or(o.chance.as_ref(), Chance::ONE),
        })
        .collect();
    let tool = raw.tool.as_ref().map(|t| ToolUse {
        kind: cx.tool_kind(at, &t.kind),
        need: t.need,
    });
    let spread = raw.ql_spread.map_or(QL_SPREAD, |(a, b)| (a.0, b.0));
    if raw.kind == ActionKind::Burn && (raw.station.is_none() || raw.inputs.is_empty()) {
        cx.error(
            at,
            None,
            format!(
                "action `{}` goes on by itself: give it a `station` and `inputs`",
                raw.id
            ),
        );
    }
    check_kind(raw, at, cx);
    let lost = match raw.kind {
        _ if raw.project.is_some() => Mult::ZERO,
        ActionKind::Make => Mult(Mult::SCALE / 2),
        _ => Mult::ONE,
    };
    ActionDef {
        id: raw.id.clone(),
        skill: cx.skill(at, &raw.skill),
        kind: raw.kind,
        tab: raw.tab.clone(),
        time,
        min_time,
        difficulty: raw.difficulty.0,
        requires: cx.reqs(at, &raw.requires),
        tool,
        station: cx.opt(at, raw.station.as_ref(), Cx::project),
        inputs,
        without: without(raw, at, cx),
        ware: cx.opt(at, raw.ware.as_ref(), Cx::item),
        one_of: raw.one_of.clone(),
        fail_consumes: Cx::or(raw.fail_consumes.as_ref(), lost),
        outputs,
        extra: cx.opt(at, raw.extra.as_ref(), Cx::loot),
        source_cap: raw.source_cap.map(|q| q.0),
        ql_spread: cx.range(at, "ql_spread", spread),
        ql_by: raw.ql_by,
        base_gain: raw.base_gain.0,
        fail_gain: raw.fail_gain.map(|m| m.0),
        rarity: raw.rarity,
        never_fails: raw.never_fails,
        hidden: raw.hidden,
        icon: raw.icon.clone(),
        project: cx.opt(at, raw.project.as_ref(), Cx::project),
        upgrades: raw
            .upgrades
            .as_ref()
            .map(|(p, profile)| (cx.project(at, p), cx.improve(at, profile))),
        herd: raw.herd.as_ref().map(|h| resolve_herd(h, at, cx)),
        face: raw.face.as_ref().map(RawFace::built),
        vein: raw.vein.as_ref().map(|v| resolve_vein(v, at, cx)),
        seeks: cx.opt(at, raw.seeks.as_ref(), Cx::action),
        pays: pays(raw, at, cx),
        tree: tree(raw, at, cx),
        trail: trail(raw, at, cx),
    }
}
