//! Bots: personas and measures for pacing (`docs/architecture.md` §14).
//!
//! A [`Persona`] is a kind of player: when it plays, when it is away, and
//! what it wants. [`play`] plays one from a seed through the same commands
//! a player has and answers a [`Report`]: when each thing first happened,
//! on two clocks (the wall, and the time spent at the screen), what the
//! time went to, and the longest stretch with nothing new.
//!
//! A bot looks up every half minute. Busy, it waits; idle, it picks the
//! next job, about ten minutes of it. It plans one step at a time: for a
//! pickaxe it lacks a head, for the head a lump, for the lump some ore, so
//! it mines. It knows only what a screen shows (plans, prices, the bank).
//!
//! A recipe it doesn't know is like one it does: the kitchen's hints lead to
//! any of them for nothing, so it gets what one takes and cooks it once
//! ([`Bot::cook`]); from then on it starts it. It leaves for the night on
//! something it knows, which goes on.
//!
//! At every look it sees to its homestead ([`Bot::tend`]): a free room of a
//! kiln or a yard gets the load it has most for, and each hearth the hottest
//! fuel it holds plenty of. For what burns by itself it gets what goes in,
//! loads it and does other work until it is done. Work that needs a station
//! leads to building one, and the crafter and the casual build a better one
//! now and then ([`Bot::raise`]).
//!
//! What it uses is kept up as it works while there is material; one worn well
//! past that is brought back to its best, with what that takes got first
//! ([`Bot::upkeep`]). The crafter spends one job in six on
//! the worst tool it uses, with material for a few passes ([`Bot::upgrade`]).
//!
//! What goes on by itself for hours (hides in a pit, herbs in a jar) it puts
//! in when there is enough of it to be worth it ([`Bot::fill`]), and what only
//! that gives comes later: it gets what goes in, and does other things
//! meanwhile. Armour better than what it wears it puts on ([`Bot::dress`]).
//!
//! A free place in the grove it plants with the hardest wood it has a cutting
//! of, and sees to what is due there ([`Bot::grove`]). A goblin camp it is in it
//! clears before it does anything else, and opens the chests. One job in five goes to
//! the easiest project not finished ([`Bot::project`]).
//!
//! On its farm it has each field planned for the season, plants the bed's plant
//! worth most an hour, buys what seed lacks, makes one more plot when that is
//! cheap for it, and does a round once five jobs are due or it leaves
//! ([`Bot::farm`]).
//!
//! A new player follows the guide first ([`guide`]): a persona with one does its
//! goals in order before what it likes.
//!
//! Away time is played as `Advance`s up to the offline cap: away equals
//! live (ADR-0004), and a live sink says when each thing happened.

pub mod guide;

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::sync::Arc;

use shuyi_core::TurnRules;

use crate::allow::{self, Taker};
use crate::bank_cmd::{self, BankCmd};
use crate::buffs;
use crate::bundle;
use crate::combat::{self, CombatEvent, FightCmd};
use crate::command::{Command, Holding};
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input, Need, Req, ToolUse};
use crate::content::kinds::area::AreaDef;
use crate::content::kinds::item::ItemDef;
use crate::content::kinds::material::MaterialClass;
use crate::content::kinds::shop::Give;
use crate::content::pantry::CORPSE;
use crate::event::{Event, Sink, StopReason};
use crate::farm::{self, FarmCmd, FarmEvent};
use crate::fires;
use crate::gear;
use crate::grove::{self, GroveCmd, GroveEvent};
use crate::hunt::camps::{self, CampCmd, CampEvent};
use crate::ids::{
    ActionId, CreatureId, CropId, InstanceId, ItemId, ProjectId, SkillId, TagId, ToolKind,
};
use crate::improve;
use crate::in_use::InUse;
use crate::kitchen::{self, KitchenCmd, Vessel};
use crate::loot;
use crate::medicine::{self, MedicineEvent};
use crate::pets::PetEvent;
use crate::projects::{self, ProjectCmd, ProjectEvent};
use crate::ranch;
use crate::rarity::{self, How, sure};
use crate::refusal::Refusal;
use crate::roads::RoadEvent;
use crate::settings::SettingCmd;
use crate::shop::ShopCmd;
use crate::sim::Sim;
use crate::state::{Activity, Bank, ImproveStep, Pick, Rarity, StackKey, Until};
use crate::trade;
use crate::units::{Chance, Coins, Pts, Ql, Steps, Worth};
use crate::veins;
use crate::wardrobe;
use crate::work;

pub use guide::Lesson;

/// How often a bot at the screen looks up.
const LOOK: u64 = Steps::secs(30).0;
/// How long a job a bot at the screen picks lasts, at most.
const TASK: u64 = Steps::secs(600).0;
/// The most attempts of one job, at the screen: "mine 30 ore".
const BATCH: u64 = 30;
/// How often the activity is sampled for the time shares.
const SLICE: u64 = Steps::secs(10).0;
/// A tool that lost this much is worn: it wasn't kept up at work.
const WORN: Ql = Ql(3 * Ql::SCALE);
/// The passes one job of upgrading is.
const PASSES: u32 = 10;
/// How far below the limit a tool is worth upgrading.
const ROOM: Ql = Ql(8 * Ql::SCALE);
/// The units of a fuel worth lighting a fire with.
const PLENTY: u64 = 20;
/// The most plots it looks after as it leaves.
const PLOTS: usize = 16;
/// How deep a chain a bot plans (a tool from its ore is five, plate of the
/// last steel eleven, a bite dressed with salt twelve).
const DEPTH: u8 = 12;
/// The odds in percent at which a great beast is tried.
const ODDS: u8 = 65;
/// How long a great beast may take to beat, to be tried: four hours.
const BEAST: u64 = 4 * 3_600 * Steps::PER_SECOND;
/// The tool qualities worth a mark.
const TOOL_QL: [u32; 4] = [20, 40, 60, 80];

/// A kind of player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Persona {
    /// Its name in reports and targets.
    pub name: String,
    /// Its day, from the first launch: seconds at the screen, then seconds
    /// away, repeated.
    pub day: Vec<(u64, u64)>,
    /// What it wants.
    pub style: Style,
    /// What the guide has it do first, in order.
    pub guide: Vec<Lesson>,
}

/// What a persona wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Trains one skill on its best action, and leaves it only for what
    /// the action needs.
    Focused(SkillId),
    /// Makes each finished good in turn, from the raw materials up.
    Chain,
    /// Tries whatever is new, then a bit of everything, fights included.
    Casual,
    /// Fights the hardest creature it is up to, day and night.
    Fighter,
}

impl Persona {
    /// Six hours a day at the screen, on one skill.
    #[must_use]
    pub fn focused(name: String, skill: SkillId) -> Persona {
        Persona {
            name,
            day: vec![(4 * 3_600, 8 * 3_600), (2 * 3_600, 10 * 3_600)],
            style: Style::Focused(skill),
            guide: Vec::new(),
        }
    }

    /// Three hours a day at the screen, on crafts.
    #[must_use]
    pub fn chain() -> Persona {
        Persona {
            name: "chain".to_owned(),
            day: vec![(2 * 3_600, 10 * 3_600), (3_600, 11 * 3_600)],
            style: Style::Chain,
            guide: Vec::new(),
        }
    }

    /// Three hours a day at the screen, on fights.
    #[must_use]
    pub fn fighter() -> Persona {
        Persona {
            name: "fighter".to_owned(),
            style: Style::Fighter,
            ..Persona::chain()
        }
    }

    /// Four half-hour visits a day, 22 hours away.
    #[must_use]
    pub fn casual() -> Persona {
        let visit = 1_800;
        Persona {
            name: "casual".to_owned(),
            day: vec![
                (visit, 12_600),
                (visit, 16_200),
                (visit, 12_600),
                (visit, 37_800),
            ],
            style: Style::Casual,
            guide: Vec::new(),
        }
    }
}

/// A moment on both clocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beat {
    /// Since the first launch, away time beyond the cap counted.
    pub wall: Steps,
    /// Spent at the screen.
    pub played: Steps,
}

/// What the time went to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shares {
    /// Working or fighting.
    pub busy: u64,
    /// Doing nothing (or dead).
    pub idle: u64,
}

/// The world as a window ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// When.
    pub at: Beat,
    /// Every skill's points.
    pub skills: Vec<Pts>,
    /// Money.
    pub coins: Coins,
}

/// A stretch with nothing new, measured at the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dull {
    /// How long, at the screen.
    pub played: Steps,
    /// When it began.
    pub from: Beat,
    /// The last new thing before it (or `start`).
    pub after: String,
    /// The new thing that ended it (or `end`: the window ended first).
    pub until: String,
}

/// What one bot's play measured.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// When each thing first happened: `whole` (any whole point),
    /// `skill.<id>.<level>`, `open.<action>`, `got.<item>`, `made_tool`,
    /// `tool_ql.<ql>`, `upgraded`, `kill`, `kill.<creature>`, `area.<id>`,
    /// `corpse`, `settled`, `stuck`
    /// (nothing left it could do, or the game refused what it chose),
    /// `stretch` (the first of a road), `road.<id>.<stretches>` (a grade done),
    /// `learned.<action>`, `built.<project>`, `burnt` (a load done), `rare`,
    /// `masterwork`, `fabled`, `pet` and `pet.<skill>`.
    pub firsts: BTreeMap<String, Beat>,
    /// The new things in order: an action opened, an item first got, a
    /// creature first killed, a skill's tens, a tool's quality.
    pub news: Vec<(Beat, String)>,
    /// Every whole point crossed.
    pub wholes: Vec<Beat>,
    /// The time at the screen.
    pub live: Shares,
    /// The away time simulated.
    pub away: Shares,
    /// How often the activity stopped by itself, by why (a job done as
    /// planned not counted).
    pub stops: BTreeMap<&'static str, u32>,
    /// The world at each window's end.
    pub checkpoints: Vec<Checkpoint>,
    /// What its lucky moments came to.
    pub luck: Luck,
}

/// What a bot's lucky moments came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Luck {
    /// Rare, Masterwork and Fabled things found.
    pub found: [u32; 3],
    /// Moments lost to a failure.
    pub lost: u32,
}

impl Report {
    /// The longest stretch at the screen with nothing new, of window `i`
    /// (from the checkpoint before it to its own).
    #[must_use]
    pub fn dullest(&self, i: usize) -> Option<Dull> {
        let to = self.checkpoints.get(i)?.at;
        let from = i
            .checked_sub(1)
            .and_then(|p| self.checkpoints.get(p))
            .map_or(Beat::default(), |c| c.at);
        let (mut last, mut name) = (from, "start");
        let mut worst: Option<Dull> = None;
        let inside = self
            .news
            .iter()
            .filter(|(b, _)| b.wall > from.wall && b.wall <= to.wall)
            .map(|(b, n)| (*b, n.as_str()));
        for (beat, next) in inside.chain([(to, "end")]) {
            let played = Steps(beat.played.0.saturating_sub(last.played.0));
            if worst.as_ref().is_none_or(|w| played > w.played) {
                worst = Some(Dull {
                    played,
                    from: last,
                    after: name.to_owned(),
                    until: next.to_owned(),
                });
            }
            (last, name) = (beat, next);
        }
        worst
    }
}

/// The value at `percent` of `sorted` (nearest rank); `None` when empty.
#[must_use]
pub fn quantile<T: Copy>(sorted: &[T], percent: usize) -> Option<T> {
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// Plays `persona` on `content` from `seed` until the last of `windows`
/// (ascending, since the first launch), with a checkpoint at each.
#[must_use]
pub fn play(content: &Arc<Content>, persona: &Persona, seed: u64, windows: &[Steps]) -> Report {
    let sim = Sim::new(Arc::clone(content), seed);
    let locked = content
        .actions
        .iter()
        .filter(|&(a, d)| runs(d) && !d.hidden && !sim.unlocked(a))
        .map(|(a, _)| a)
        .collect();
    let mut log = Log {
        content: Arc::clone(content),
        report: Report::default(),
        made: BTreeMap::new(),
        now: Beat::default(),
        clock: Steps::default(),
        live: true,
        back: false,
    };
    for item in content
        .items
        .names
        .ids()
        .filter(|&i| sim.world.bank.owns(i))
    {
        // What a new world starts with is no news.
        let key = format!("got.{}", content.items.names.name(item));
        log.report.firsts.insert(key, Beat::default());
    }
    let mut bot = Bot {
        sim,
        log,
        style: persona.style,
        guide: persona.guide.clone(),
        lesson: 0,
        windows: windows.to_vec(),
        locked,
        turn: 0,
        jobs: 0,
        fights: 0,
        since: Steps::default(),
    };
    let legs = persona.day.iter().filter(|(at, away)| at + away > 0);
    for &(at_screen, away) in legs.cycle() {
        if bot.over() {
            break;
        }
        bot.visit(Steps::secs(at_screen).0);
        bot.leave(Steps::secs(away).0);
    }
    bot.log.report
}

/// Whether work of `def` takes `item`.
fn takes(content: &Content, def: &ActionDef, item: ItemId) -> bool {
    def.inputs.iter().any(|input| fits(content, input, item))
}

/// Whether `item` can be what `input` asks for.
fn fits(content: &Content, input: &Input, item: ItemId) -> bool {
    match *input {
        Input::Item { item: own, .. } => own == item,
        Input::Tag { tag, .. } => content.items.get(item).tags.contains(&tag),
    }
}

/// Whether `item` is of no use but to be sold: nothing is made, built or upgraded with
/// it, sown or fed, and nobody eats, wears, burns or shoots it.
fn only_sells(content: &Content, item: ItemId) -> bool {
    let def = content.items.get(item);
    let by_itself = def.food.is_some()
        || def.cure.is_some()
        || def.draught.is_some()
        || def.shoots.is_some()
        || def.trap.is_some()
        || def.fuel.is_some()
        || def.home.is_some()
        || def.equip.is_some()
        || def.tool.is_some();
    let asked = |tag: &TagId| def.tags.contains(tag);
    let upgrades = content.improve.iter().any(|(_, p)| {
        let mut steps = p.steps.iter();
        let step = steps.any(|s| matches!(&s.uses, ImproveStep::Material(tag) if asked(tag)));
        step || asked(&p.restore)
    });
    let mut parts = content.projects.iter().flat_map(|(_, p)| &p.parts);
    let ranch = &content.tuning.ranch;
    let pens = ranch
        .built_of
        .is_some_and(|(planks, nails, shafts)| asked(&planks) || nails == item || asked(&shafts));
    let used = by_itself
        || content.in_pantry(item)
        || upgrades
        || pens
        || content.actions.iter().any(|(_, d)| takes(content, d, item))
        || parts.any(|part| part.inputs.iter().any(|i| fits(content, i, item)))
        || content.crops.iter().any(|(_, crop)| crop.plant == item)
        || ranch.feeds.iter().any(|(feed, _)| *feed == item);
    !used
}

/// Whether the rules run `def` yet, as work to go on with.
fn runs(def: &ActionDef) -> bool {
    let herd = def.herd.as_ref().is_some_and(|h| !h.rounds);
    herd || matches!(
        def.kind,
        ActionKind::Gather
            | ActionKind::Make
            | ActionKind::Build
            | ActionKind::Burn
            | ActionKind::Butcher
            | ActionKind::Practice
    )
}

/// Whether the rules run `def` yet and it makes `item`. A trail is followed for the sure
/// material at its end, never for ordinary hides or the small finds on the way.
fn gives(content: &Content, def: &ActionDef, item: ItemId) -> bool {
    if let Some((_, leaves, _)) = def.trail {
        return leaves == item && sure::is_sure(content, item);
    }
    runs(def) && def.gives(content).any(|i| i == item)
}

/// The sink: turns events into marks, on both clocks.
struct Log {
    content: Arc<Content>,
    report: Report,
    /// Instances made, by item.
    made: BTreeMap<ItemId, u32>,
    /// The time of the events coming in.
    now: Beat,
    /// Simulated time at `now`.
    clock: Steps,
    /// Whether the bot is at the screen.
    live: bool,
    /// Whether the job it set going ended, and it went back to gathering.
    back: bool,
}

impl Log {
    fn mark(&mut self, key: String, news: bool) {
        if self.report.firsts.contains_key(&key) {
            return;
        }
        if news {
            self.report.news.push((self.now, key.clone()));
        }
        self.report.firsts.insert(key, self.now);
    }

    /// Work stopped by itself.
    fn stopped(&mut self, why: &StopReason) {
        if let Some(why) = stop_word(why) {
            *self.report.stops.entry(why).or_insert(0) += 1;
        }
    }

    /// A tool has quality `ql`.
    fn tool_ql(&mut self, ql: Ql) {
        for at in TOOL_QL.into_iter().filter(|at| ql.0 >= at * Ql::SCALE) {
            self.mark(format!("tool_ql.{at}"), true);
        }
    }

    /// Fighting reached `level`: the places that opens.
    fn places(&mut self, level: u8) {
        let content = Arc::clone(&self.content);
        let opened = |def: &&AreaDef| !def.requires.is_empty() && def.level().whole() == level;
        for def in content.areas.iter().map(|(_, def)| def).filter(opened) {
            self.mark(format!("area.{}", def.id), true);
        }
    }

    /// Something happened with a goblin camp.
    fn camp(&mut self, event: &CampEvent) {
        match *event {
            CampEvent::Found { .. } => self.mark("camp.found".to_owned(), true),
            CampEvent::Cleared { grade, .. } => {
                self.mark("camp.cleared".to_owned(), true);
                let grade = self.content.prefixes.names.name(grade);
                self.mark(format!("cleared.{grade}"), true);
            }
            CampEvent::GivenUp { .. } => self.mark("camp.given_up".to_owned(), false),
            CampEvent::Prize { .. } => self.mark("camp.prize".to_owned(), true),
        }
    }

    fn got(&mut self, item: ItemId) {
        let key = format!("got.{}", self.content.items.names.name(item));
        self.mark(key, true);
    }
}

impl Sink for Log {
    fn now(&mut self, now: Steps) {
        let passed = now.0.saturating_sub(self.clock.0);
        self.clock = now;
        self.now.wall = self.now.wall.plus(passed);
        if self.live {
            self.now.played = self.now.played.plus(passed);
        }
    }

    fn push(&mut self, e: Event) {
        match e {
            Event::Whole { skill, level } => {
                self.report.wholes.push(self.now);
                if Some(skill) == self.content.tuning.combat.fighting {
                    self.places(level);
                }
                self.mark("whole".to_owned(), false);
                let name = self.content.skills.names.name(skill);
                self.mark(format!("skill.{name}.{level}"), level.is_multiple_of(10));
            }
            Event::Got { key, .. } => {
                let corpse = self.content.tags.get(CORPSE);
                if corpse.is_some_and(|t| self.content.items.get(key.item).tags.contains(&t)) {
                    self.mark("corpse".to_owned(), false);
                }
                self.got(key.item);
            }
            Event::Bought { item, .. } => self.got(item),
            Event::Made { item, ql, .. } => {
                *self.made.entry(item).or_insert(0) += 1;
                self.got(item);
                let content = &self.content;
                // Only what an action makes counts, no drop.
                if content.items.get(item).tool.is_some()
                    && content.actions.iter().any(|(_, d)| gives(content, d, item))
                {
                    self.mark("made_tool".to_owned(), false);
                    self.tool_ql(ql);
                }
            }
            Event::Improved { item, from, ql, .. } if from != ql => {
                self.mark("upgraded".to_owned(), false);
                if self.content.items.get(item).tool.is_some() {
                    self.tool_ql(ql);
                }
            }
            Event::Learned { action } => {
                let key = format!("learned.{}", self.content.actions.names.name(action));
                self.mark(key, true);
            }
            Event::Road(RoadEvent::Stretch { road, stretches }) => {
                self.mark("stretch".to_owned(), true);
                let def = self.content.roads.get(road);
                // One that ends a grade.
                let ends = def.at(stretches).is_none_or(|(_, own)| own == 0);
                if ends {
                    let key = format!("road.{}.{stretches}", def.id);
                    self.mark(key, true);
                }
            }
            Event::Combat(CombatEvent::Killed { creature, .. }) => {
                self.mark("kill".to_owned(), false);
                let key = format!("kill.{}", self.content.creatures.names.name(creature));
                self.mark(key, true);
            }
            Event::Pet(PetEvent::Joined { skill, .. }) => {
                self.mark("pet".to_owned(), false);
                let key = format!("pet.{}", self.content.skills.names.name(skill));
                self.mark(key, true);
            }
            Event::Project(ProjectEvent::Built { project, .. }) => {
                let key = format!("built.{}", self.content.projects.names.name(project));
                self.mark(key, true);
            }
            Event::Project(ProjectEvent::Burnt { .. }) => self.mark("burnt".to_owned(), true),
            Event::Combat(CombatEvent::Settled { .. }) => self.mark("settled".to_owned(), false),
            Event::Camp(event) => self.camp(&event),
            Event::Medicine(MedicineEvent::Used { kind, .. }) => {
                self.mark(format!("used.{}", medicine::name(kind)), false);
            }
            Event::Farm(FarmEvent::Harvest { crop, .. }) => {
                let key = format!("harvest.{}", self.content.crops.names.name(crop));
                self.mark(key, true);
            }
            Event::Farm(FarmEvent::Cleared { .. }) => self.mark("cleared".to_owned(), true),
            Event::Grove(GroveEvent::Felled { old, .. }) => {
                self.mark(
                    if old { "felled.old" } else { "felled.grown" }.to_owned(),
                    false,
                );
            }
            Event::Rarity {
                tier,
                how: How::Luck,
                ..
            } => {
                if let Some(at) = rarity::place(tier) {
                    self.report.luck.found[at] += 1;
                }
                self.mark(
                    ["", "rare", "masterwork", "fabled"][tier as usize].to_owned(),
                    true,
                );
            }
            Event::LuckLost { .. } => self.report.luck.lost += 1,
            Event::Stopped { why } => self.stopped(&why),
            Event::WentBack { .. } => self.back = true,
            _ => {}
        }
    }
}

/// What the report counts a stop as; none for work that did what was asked.
const fn stop_word(why: &StopReason) -> Option<&'static str> {
    Some(match why {
        StopReason::UntilMet => return None,
        StopReason::OutOfInputs(_)
        | StopReason::OutOfAny(_)
        | StopReason::OutOfInputsIn(..)
        | StopReason::OutOfAnyIn(..)
        | StopReason::NoneAllowed(..) => "out_of_inputs",
        StopReason::OutOfFuel(..) => "out_of_fuel",
        StopReason::NoTool(_) => "no_tool",
        StopReason::BankFull => "bank_full",
        StopReason::Died => "died",
        StopReason::Rule(_) => "rule",
    })
}

/// A bot at play.
struct Bot {
    sim: Sim,
    log: Log,
    style: Style,
    /// What the guide has it do first.
    guide: Vec<Lesson>,
    /// The goal of it that it is at.
    lesson: usize,
    windows: Vec<Steps>,
    /// Actions not open yet.
    locked: Vec<ActionId>,
    /// Jobs picked at the screen so far, the first tries of an action not
    /// counted.
    turn: u32,
    /// Every job picked so far.
    jobs: u32,
    /// Fights picked so far.
    fights: u32,
    /// When the present job was picked (simulated time).
    since: Steps,
}

impl Bot {
    /// Whether the last window has ended.
    fn over(&self) -> bool {
        self.log.report.checkpoints.len() >= self.windows.len()
    }

    /// Checkpoints for the windows that have ended.
    fn check_windows(&mut self) {
        while let Some(&end) = self.windows.get(self.log.report.checkpoints.len()) {
            if self.log.now.wall < end {
                break;
            }
            self.log.report.checkpoints.push(Checkpoint {
                at: self.log.now,
                skills: self.sim.world.skills.clone(),
                coins: self.sim.world.coins,
            });
        }
    }

    /// `steps` pass, sampled each `SLICE`.
    fn pass(&mut self, mut steps: u64) {
        while steps > 0 && !self.over() {
            let slice = steps.min(SLICE);
            steps -= slice;
            let advance = Command::Advance {
                steps: Steps(slice).clamp_u32(),
            };
            // `Advance` is refused only during an away run: never here.
            let _ = self.sim.apply_to(&advance, &mut self.log);
            let shares = if self.log.live {
                &mut self.log.report.live
            } else {
                &mut self.log.report.away
            };
            match self.sim.world.activity {
                Activity::Working(_) | Activity::Fighting(_) => shares.busy += slice,
                Activity::Idle | Activity::Dead { .. } => shares.idle += slice,
            }
            let sim = &self.sim;
            let (open, locked) = self.locked.iter().partition(|&&a| sim.unlocked(a));
            self.locked = locked;
            let open: Vec<ActionId> = open;
            for action in open {
                let key = format!("open.{}", self.sim.content.actions.names.name(action));
                self.log.mark(key, true);
            }
            self.check_windows();
        }
    }

    /// `steps` at the screen.
    fn visit(&mut self, mut steps: u64) {
        self.log.live = true;
        // The night's work is over.
        let endless =
            matches!(&self.sim.world.activity, Activity::Working(w) if w.until == Until::Forever);
        let focused = matches!(self.style, Style::Focused(_));
        if self.astray() || endless && !focused {
            let _ = self.sim.apply_to(&Command::Stop, &mut self.log);
        }
        while steps > 0 && !self.over() {
            let look = steps.min(LOOK);
            self.see_to_home(false);
            if self.idle() {
                self.pick(TASK, BATCH);
            }
            self.pass(look);
            steps -= look;
        }
    }

    /// `steps` away: a round of the grove, then a long job, for one who trains a
    /// skill that skill's, for a fighter a fight, for the rest work that can't
    /// run out ([`Bot::night`]); then as much of it as the cap credits.
    fn leave(&mut self, steps: u64) {
        if self.over() {
            return;
        }
        let credited = steps.min(Steps::secs(crate::away::cap_seconds(&self.sim)).0);
        self.see_to_home(true);
        if !matches!(self.sim.world.activity, Activity::Dead { .. }) {
            let grows = !matches!(self.style, Style::Focused(_) | Style::Fighter);
            match self.night().filter(|_| grows) {
                Some(night) => {
                    let _ = self.sim.apply_to(&night, &mut self.log);
                    // The farm or the grove first: an errand goes back to the night's work.
                    for _ in 0..=grove::PLACES_MOST + 2 * PLOTS {
                        let step = self.farm(1).or_else(|| self.grove());
                        let Some(step) = step else {
                            break;
                        };
                        let round = matches!(step, Command::Start { .. });
                        if self.sim.apply_to(&step, &mut self.log).is_err() || round {
                            break;
                        }
                    }
                    self.since = self.sim.world.now;
                    self.log.back = false;
                }
                None => self.pick(credited, u64::MAX),
            }
        }
        self.log.live = false;
        self.pass(credited);
        if !self.over() {
            self.log.now.wall = self.log.now.wall.plus(steps - credited);
            self.check_windows();
        }
    }

    /// Work that uses nothing up and goes on for ever, of the lowest skill that
    /// has some: the hardest of it.
    fn night(&self) -> Option<Command> {
        let content = &self.sim.content;
        let endless = content.actions.iter().filter(|(_, d)| {
            let gathers = d.kind == ActionKind::Gather && d.trail.is_none();
            gathers && d.inputs.is_empty() && d.vein.is_none()
        });
        let open =
            endless.filter(|&(a, _)| work::startable(&self.sim, a, None, Until::Forever).is_ok());
        let (_, _, action) = open
            .map(|(a, d)| (self.sim.world.skill(d.skill), Reverse(d.difficulty), a))
            .min()?;
        Some(Command::Start {
            action,
            target: None,
            until: Until::Forever,
        })
    }

    /// Loads what is free and lights what is cold ([`Bot::tend`]); it takes no
    /// time.
    fn see_to_home(&mut self, leaving: bool) {
        for _ in 0..8 {
            let Some(command) = self.tend(leaving) else {
                return;
            };
            if self.sim.apply_to(&command, &mut self.log).is_err() {
                return;
            }
        }
    }

    /// A load for a free room: of the work open there, the one it has most
    /// units for, half a room of them at least unless it is `leaving`; else
    /// the hottest fuel it holds plenty of, for a hearth that burns none or a
    /// colder one.
    fn tend(&self, leaving: bool) -> Option<Command> {
        let (content, world) = (&self.sim.content, &self.sim.world);
        let burns = content.actions.iter();
        let burns = burns.filter(|(a, d)| {
            let again = d.kind == ActionKind::Burn && projects::goes_again(content, *a);
            again && projects::loadable(&self.sim, *a).is_ok()
        });
        let units = burns.map(|(a, d)| (projects::most_units(&self.sim, a), d.difficulty, a));
        if let Some((units, _, action)) = units.max() {
            let at = content.actions.get(action).station;
            let room = at.and_then(|p| projects::station(content, world, p));
            let room = room.map_or(0, |s| s.room);
            if leaving || units * 2 >= room {
                let load = ProjectCmd::Load { action, units: 0 };
                return Some(Command::Project(load));
            }
        }
        let held = content.items.names.ids().filter_map(|item| {
            let def = content.items.get(item);
            // Tar burns as a log does, and is worth more.
            if def.fuel.is_none() && !def.asked.is_empty() {
                return None;
            }
            let (heat, _) = fires::fuel(content, item)?;
            (self.have(item) >= PLENTY).then_some((heat, item))
        });
        let (heat, best) = held.max()?;
        let hearths = content.projects.names.ids();
        let mut hearths = hearths.filter(|&p| fires::hearth(content, world, p).is_some());
        let cold = hearths.find(|p| {
            let fire = world.projects.fires.get(p);
            let feed = fire.filter(|f| !f.out).and_then(|f| f.feed);
            let now = feed.and_then(|f| fires::fuel(content, f));
            now.is_none_or(|(now, _)| now < heat)
        })?;
        let fuel = Some(best);
        Some(Command::Project(ProjectCmd::Feed {
            station: cold,
            fuel,
        }))
    }

    /// The step towards station `p`: its lowest grade that can be built.
    fn station(&self, p: ProjectId, job: Job, depth: u8) -> Option<Command> {
        let content = &self.sim.content;
        let grades = content.actions.iter().filter_map(|(a, d)| {
            let station = content.projects.get(d.project?).station.as_ref()?;
            (station.of == p).then_some((station.grade, a))
        });
        self.run(grades.min()?.1, u64::MAX, job, depth + 1)
    }

    /// The step towards the easiest station or project not built: one open, else
    /// one a level is missing for, which it trains.
    fn raise(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let builds = content.actions.iter().filter(|(_, d)| {
            let open = |p| {
                let built = self.sim.world.projects.built.contains_key(&p);
                !built && projects::barred(content, &self.sim.world, p).is_none()
            };
            let trains = match self.sim.first_unmet(&d.requires) {
                Some(Req::Skill(skill, _)) => content.actions_of_skill.contains_key(skill),
                Some(_) => false,
                None => true,
            };
            trains && d.project.is_some_and(open)
        });
        let mut builds: Vec<_> = builds.map(|(a, d)| (d.difficulty, a)).collect();
        builds.sort_unstable();
        let mut builds = builds.into_iter();
        builds.find_map(|(_, a)| self.run(a, u64::MAX, job, 0))
    }

    /// Whether the bot is free for a job: idle, its last one over, or long enough in a
    /// fight.
    fn idle(&self) -> bool {
        match self.sim.world.activity {
            Activity::Idle => true,
            Activity::Working(_) if self.log.back => true,
            // A camp is cleared first.
            Activity::Fighting(ref fight) => {
                !fight.camp && (self.has_won() || self.sim.world.now.0 >= self.since.0 + TASK)
            }
            // A vein that turned up may hold what it digs for its skill for hours.
            Activity::Working(_) => self.astray() && self.sim.world.now.0 >= self.since.0 + TASK,
            Activity::Dead { .. } => false,
        }
    }

    /// Whether what it set going is another skill's than the one it trains:
    /// it gets what that takes.
    fn astray(&self) -> bool {
        let Style::Focused(skill) = self.style else {
            return false;
        };
        let world = &self.sim.world;
        let set = world.waiting().last().unwrap_or(&world.activity);
        matches!(set, Activity::Working(w)
            if self.sim.content.actions.get(w.action).skill != skill)
    }

    /// Picks and starts a job of about `task` steps, at most `batch`
    /// attempts; selling and buying on the way take no time.
    fn pick(&mut self, task: u64, batch: u64) {
        for _ in 0..40 {
            self.learn();
            let Some(command) = self.decide(task, batch) else {
                self.log.mark("stuck".to_owned(), false);
                return;
            };
            let job = matches!(
                command,
                Command::Start { .. } | Command::Fight(_) | Command::Kitchen(_)
            );
            let routine = batch != u64::MAX && (self.goes_on() || self.untried().is_none());
            if job && std::mem::take(&mut self.log.back) {
                // An errand would go back to the gathering, which is no job of its own.
                let _ = self.sim.apply_to(&Command::Stop, &mut self.log);
            }
            if self.sim.apply_to(&command, &mut self.log).is_err() {
                self.log.mark("stuck".to_owned(), false);
                return;
            }
            if job {
                self.turn += u32::from(routine);
                self.jobs += 1;
                self.fights += u32::from(matches!(command, Command::Fight(_)));
                self.since = self.sim.world.now;
                return;
            }
        }
    }

    /// The next command: tidy the bank, replace a worn tool, then what the
    /// persona wants, then anything at all.
    fn decide(&self, task: u64, batch: u64) -> Option<Command> {
        let job = Job { task, batch };
        self.dress()
            .or_else(|| self.chests())
            .or_else(|| self.tidy())
            .or_else(|| {
                let here = batch != u64::MAX;
                here.then(|| self.guided(job)).flatten()
            })
            .or_else(|| self.fill())
            .or_else(|| self.farm(5))
            .or_else(|| self.grove())
            // A fighter works at nothing: its gear is kept up as it fights.
            .or_else(|| {
                (self.style != Style::Fighter)
                    .then(|| self.upkeep(job))
                    .flatten()
            })
            .or_else(|| self.ranch(job))
            .or_else(|| match self.style {
                Style::Focused(skill) => self.train(skill, job, 0),
                Style::Fighter => self.fight(),
                _ if batch == u64::MAX => self.train_lowest(ActionKind::Gather, job),
                Style::Chain => {
                    let better = match self.jobs % 12 {
                        5 | 11 => self.upgrade(job),
                        1..=3 | 8 => self.raise(job),
                        6 | 10 => self.project(job),
                        _ => None,
                    };
                    better.or_else(|| self.next_good(job))
                }
                Style::Casual => self.bit_of_everything(job),
            })
            .or_else(|| self.train_lowest(ActionKind::Gather, job))
            .or_else(|| self.train_lowest(ActionKind::Make, job))
            .or_else(|| self.fight())
    }

    /// Opens the chests of the camps it cleared, as far as there is room.
    fn chests(&self) -> Option<Command> {
        let open = Command::Camp(CampCmd::OpenAll);
        let any = !camps::chests(&self.sim).is_empty();
        (any && self.sim.check(&open).is_ok()).then_some(open)
    }

    /// Puts on what sells for more than what is worn in its place.
    fn dress(&self) -> Option<Command> {
        let (content, world) = (&self.sim.content, &self.sim.world);
        let price = |id: &InstanceId| {
            let held = world.bank.instances.get(id);
            held.map(|i| rarity::worth(content, i.item, i.rarity, i.ql, 1))
        };
        let better = world.bank.instances.iter().find(|(id, i)| {
            let def = content.items.get(i.item);
            let puts_on = def.tool.is_none() && !wardrobe::is_for_work(content, i.item);
            let Some(equip) = def.equip.as_ref().filter(|_| puts_on) else {
                return false;
            };
            let slot = gear::goes_in(content, world, equip);
            let worn = world.equipped.values().any(|w| w == *id);
            !worn && world.equipped.get(&slot).and_then(price) < price(id)
        });
        let (&id, _) = better?;
        Some(Command::Gear(gear::GearCmd::Wear(id)))
    }

    /// Work that goes on by itself put in its station: the hardest of what
    /// there is enough of for half a room.
    fn fill(&self) -> Option<Command> {
        let content = &self.sim.content;
        let burns = content.actions.iter();
        let burns = burns.filter(|(_, d)| d.kind == ActionKind::Burn);
        let worth = burns.filter(|&(a, d)| {
            let room = d.station;
            let room = room.and_then(|p| projects::station(content, &self.sim.world, p));
            let half = room.map_or(u32::MAX, |s| s.room.div_ceil(2));
            projects::loadable(&self.sim, a).is_ok() && projects::most_units(&self.sim, a) >= half
        });
        let (action, _) = worth.max_by_key(|&(a, d)| (d.difficulty, a))?;
        Some(Command::Project(ProjectCmd::Load { action, units: 0 }))
    }

    /// The grove: a wood for a free place it has a cutting of, the hardest, then
    /// a round of all that is due.
    fn grove(&self) -> Option<Command> {
        let (content, world) = (&self.sim.content, &self.sim.world);
        let round = grove::round(content)?;
        let place = |n: usize| world.grove.places.get(n).copied().unwrap_or_default();
        let free = |n: &usize| place(*n).tree.is_none() && place(*n).wood.is_none();
        if let Some(n) = (0..grove::open(content, world)).find(free) {
            let woods = content.actions.iter();
            let has = |a| grove::cutting(content, a).is_some_and(|i| self.have(i) > 0);
            let woods = woods.filter(|&(a, d)| d.tree.is_some() && has(a) && self.sim.unlocked(a));
            if let Some((wood, _)) = woods.max_by_key(|(_, d)| d.difficulty) {
                let place = u8::try_from(n).ok()?;
                let wood = Some(wood);
                return Some(Command::Grove(GroveCmd::Wish { place, wood }));
            }
        }
        let see_to = Command::Start {
            action: round,
            target: None,
            until: Until::Due,
        };
        self.sim.check(&see_to).is_ok().then_some(see_to)
    }

    /// The farm: a crop for each plot it has something better for, one more plot
    /// at a third of its money at most, then a round, once `least` jobs are due.
    fn farm(&self, least: u32) -> Option<Command> {
        let (content, world) = (&*self.sim.content, &self.sim.world);
        let round = farm::round(&self.sim);
        farm::work_of(content, false).filter(|&a| self.sim.unlocked(a))?;
        let plots = farm::plots(content, world);
        // What an hour of it is worth.
        let worth = |crop: CropId| {
            let def = content.crops.get(crop);
            let gives = u64::from(def.gives.0) + u64::from(def.gives.1);
            gives * content.items.get(def.item).value.0 * 1_000 / u64::from(def.grow / 3_600 + 1)
        };
        for (at, plot) in (0u8..).zip(plots.iter()) {
            if !plot.garden {
                if let Some(step) = self.field((at, plot)) {
                    return Some(step);
                }
                continue;
            }
            let set = plot.plan.map_or(0, worth);
            if plot.garden && plot.grows.is_some() {
                continue;
            }
            let open = content.crops.iter().filter(|&(id, c)| {
                c.garden == plot.garden && farm::grown(content, world, id).is_ok()
            });
            let better = open.filter(|&(id, _)| worth(id) > set * 5 / 4);
            let mut better: Vec<CropId> = better.map(|(id, _)| id).collect();
            better.sort_unstable_by_key(|&id| (Reverse(worth(id)), id));
            let plan = |crop| {
                let crop = Some(crop);
                Command::Farm(FarmCmd::Plan { plot: at, crop })
            };
            let step = better.into_iter().find_map(|crop| {
                let has = farm::seed(content, world, plot, crop).is_some();
                let bought = || self.seed(crop);
                if has { Some(plan(crop)) } else { bought() }
            });
            if step.is_some() {
                return step;
            }
        }
        let mut more = [false, true].into_iter();
        let more = more.find(|&garden| {
            let made = farm::clearable(&self.sim, garden);
            made.is_ok_and(|m| m.coins.0 * 3 <= world.coins.0)
        });
        if let Some(garden) = more {
            return Some(Command::Farm(FarmCmd::Clear { garden }));
        }
        let due = [false, true].map(|garden| farm::due(content, world, garden).jobs());
        let start = Command::Start {
            action: round?,
            target: None,
            until: Until::Due,
        };
        (due[0] + due[1] >= least && self.sim.check(&start).is_ok()).then_some(start)
    }

    /// What the field at `at` waits for: its plan for the season, then seed for
    /// it.
    fn field(&self, (at, plot): (u8, &farm::Plot)) -> Option<Command> {
        let (content, world) = (&*self.sim.content, &self.sim.world);
        if !plot.auto {
            return Some(Command::Farm(FarmCmd::Auto { plot: at }));
        }
        let steps = plot.steps().into_iter();
        let steps = steps.map(|step| farm::rotation::stands_for(content, world, plot, step));
        let mut lacks = steps.filter(|&crop| {
            let grows = plot.grows.is_some_and(|g| g.crop == crop);
            !grows && farm::seed(content, world, plot, crop).is_none()
        });
        lacks.find_map(|crop| self.seed(crop))
    }

    /// Buys what one plot of `crop` is sown with.
    fn seed(&self, crop: CropId) -> Option<Command> {
        let content = &self.sim.content;
        let def = content.crops.get(crop);
        let buy = self.buy(|give| matches!(give, Give::Item { item, .. } if *item == def.plant))?;
        let Command::Shop(ShopCmd::Buy { shop, offer, .. }) = buy else {
            return None;
        };
        let pack = content.shops.get(shop).offers.get(usize::from(offer))?.pack;
        let count = def.seed.div_ceil(pack.max(1));
        let buy = Command::Shop(ShopCmd::Buy { shop, offer, count });
        self.sim.check(&buy).is_ok().then_some(buy)
    }

    /// The next pieces of the easiest project not finished, or what they take.
    fn project(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let all = content.actions.iter().filter(|(a, d)| {
            let built = |p| self.sim.world.projects.built.contains_key(&p);
            d.project.is_some_and(|p| !built(p)) && self.sim.unlocked(*a)
        });
        let (action, _) = all.min_by_key(|(a, d)| (d.difficulty, *a))?;
        self.run(action, u64::MAX, job, 0)
    }

    /// What a keeper of animals does between jobs, and for one who lives by
    /// them, one job in three, the materials of the next pen. No round is started to leave on: it
    /// is over in a minute.
    fn ranch(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let page = |skill: SkillId| content.skills.get(skill).page;
        let ranch = &content.tuning.ranch;
        let lives = match self.style {
            Style::Focused(skill) => page(skill).is_some() && page(skill) == page(ranch.skill),
            Style::Casual => false,
            Style::Chain | Style::Fighter => return None,
        };
        if ranch.pens.is_empty() || !(lives || self.style == Style::Casual) {
            return None;
        }
        let leaving = job.batch == u64::MAX;
        let chore = ranch::bot::chore(&self.sim);
        let chore = chore.filter(|c| !(leaving && matches!(c, Command::Start { .. })));
        chore.or_else(|| {
            // The page is open once its first work is.
            let work = content.actions_of_skill.get(&ranch.skill)?;
            let shown = work.iter().any(|&a| self.sim.unlocked(a));
            let turn = lives && shown && self.jobs.is_multiple_of(3);
            let cost = ranch::next_pen(content, &self.sim.world).filter(|_| turn)?;
            let open = self.sim.world.skill(ranch.skill) >= cost.level;
            let held = ranch::building(content, &self.sim.world, cost);
            let lacks = held.into_iter().find(|(_, need, have)| have < need);
            let (item, need, _) = lacks.filter(|_| open && !leaving)?;
            self.get(item, need, job, 1)
        })
    }

    /// Room in the bank: sells all but the best two of each [`Pile`] of what
    /// doesn't stack, besides what is in use; short of slots, buys some or sells the biggest stack.
    fn tidy(&self) -> Option<Command> {
        let (content, bank) = (&self.sim.content, &self.sim.world.bank);
        let mut piles: BTreeMap<Pile, Vec<(Ql, InstanceId)>> = BTreeMap::new();
        // The game sells nothing in use: asked for, it would end every look here.
        let free = |id: &InstanceId| !bank_cmd::in_use(&self.sim.world, *id);
        for (id, i) in bank
            .instances
            .iter()
            .filter(|(id, i)| free(id) && !i.locked)
        {
            let (pile, more) = self.pile(i.item);
            let good = Ql(i.best.0.saturating_add(more.0));
            piles.entry(pile).or_default().push((good, *id));
        }
        let sale = self.spare_rare().into_iter().find_map(|what| {
            let all = matches!(what, Holding::Stack(_));
            self.sell(what, if all { u64::MAX } else { 1 })
        });
        if sale.is_some() {
            return sale;
        }
        for owned in piles.values_mut() {
            owned.sort_unstable();
            let spare = &owned[..owned.len().saturating_sub(2)];
            // The worst may be too few for a bundle: they hold up none of the rest.
            let mut kinds: BTreeMap<_, (InstanceId, u64)> = BTreeMap::new();
            for (_, id) in spare {
                if let Some(i) = bank.instances.get(id) {
                    let kind = (i.item, i.rarity);
                    let cheap = trade::cheap(content, kind, i.ql);
                    kinds.entry((kind, cheap)).or_insert((*id, 0)).1 += 1;
                }
            }
            let mut kinds = kinds.into_values();
            if let Some(sale) = kinds.find_map(|(id, n)| self.sell_singles(id, n)) {
                return Some(sale);
            }
        }
        // What was bundled goes, room or not: it is of no other use.
        if let Some(key) = bank.bundles.keys().next() {
            let (key, count) = (*key, u64::MAX);
            return Some(Command::Bank(BankCmd::SellBundles { key, count }));
        }
        if let Some(sale) = self.sell_goods() {
            return Some(sale);
        }
        if bank.free(content) > 3 {
            return None;
        }
        self.buy(|give| matches!(give, Give::BankSlots(_)))
            .or_else(|| {
                // What the pantry keeps or is rare takes no slot: selling it frees none.
                let stacks = bank.stacks.iter();
                let held = stacks.filter(|(key, _)| Bank::takes_slot(content, **key));
                let mut held: Vec<_> = held.map(|(key, s)| (Reverse(s.count), *key)).collect();
                held.sort_unstable();
                let goes = |key: &StackKey| self.sells_out(*key);
                let spare = |key: &StackKey| !self.is_for_its_skill(key.item);
                let mut all = held.iter().map(|(_, key)| key);
                let first = all.clone().filter(|key| goes(key));
                // What leaves some behind frees no slot: it is sold for the coins that
                // buy more, and never what its own skill works with.
                let mut first = first.chain(all.by_ref().filter(|key| spare(key)));
                first.find_map(|key| self.sell(Holding::Stack(*key), u64::MAX))
            })
    }

    /// The next step to sell goods ([`only_sells`]), however much room there is.
    fn sell_goods(&self) -> Option<Command> {
        let stacks = self.sim.world.bank.stacks.keys();
        let mut goods = stacks.filter(|key| only_sells(&self.sim.content, key.item));
        goods.find_map(|key| self.sell(Holding::Stack(*key), u64::MAX))
    }

    /// The next step to sell `spare` of the single things like `id`: by themselves, or
    /// as many bundles as so few make.
    fn sell_singles(&self, id: InstanceId, spare: u64) -> Option<Command> {
        let what = Holding::Instance(id);
        let singly = Command::Bank(BankCmd::Sell { what, count: spare });
        if self.sim.check(&singly).is_ok() {
            return Some(singly);
        }
        let count = bundle::offer(&self.sim, what).map_or(0, |offer| spare / offer.size);
        let made = Command::Bank(BankCmd::Bundle { what, count });
        (count > 0 && self.sim.check(&made).is_ok()).then_some(made)
    }

    /// Whether the stack of `key` can be sold to the last unit, one by one or in bundles.
    fn sells_out(&self, key: StackKey) -> bool {
        let sim = &self.sim;
        let singly = bank_cmd::sale_of(sim, key, Pick::Worst, u64::MAX).count;
        let offer = bundle::offer(sim, Holding::Stack(key));
        let bundled = offer.map_or(0, |offer| offer.most() * offer.size);
        singly + bundled >= sim.world.bank.count(key)
    }

    /// Whether work of the one skill it raises takes `item`.
    fn is_for_its_skill(&self, item: ItemId) -> bool {
        let content = &self.sim.content;
        let Style::Focused(skill) = self.style else {
            return false;
        };
        let work = content.actions_of_skill.get(&skill).into_iter().flatten();
        work.map(|&a| content.actions.get(a))
            .any(|def| takes(content, def, item))
    }

    /// The next step to sell `count` of `what`, or as many bundles: those there are, else
    /// what sells by itself, else bundles made of it. None when there is too little.
    fn sell(&self, what: Holding, count: u64) -> Option<Command> {
        let key = bundle::key_of(&self.sim, what)?;
        let steps = [
            BankCmd::SellBundles { key, count },
            BankCmd::Sell { what, count },
            BankCmd::Bundle { what, count },
        ];
        let mut steps = steps.into_iter().map(Command::Bank);
        steps.find(|step| self.sim.check(step).is_ok())
    }

    /// The pile `item` is kept in, and the quality its metal counts for there.
    fn pile(&self, item: ItemId) -> (Pile, Ql) {
        let content = &self.sim.content;
        let metal = |item: ItemId| {
            let of = content.items.get(item).material;
            let of = of.map(|m| content.materials.get(m));
            of.filter(|m| m.class == MaterialClass::Metal)
        };
        let Some(own) = metal(item) else {
            return (Pile::Item(item), Ql::ZERO);
        };
        let kind = |def: &ItemDef| def.tool.as_ref().map(|t| t.kind);
        let tool = kind(content.items.get(item)).map(Pile::Tool);
        let pile = tool.or_else(|| {
            let mut all = content.items.iter();
            let whole = all.find(|(i, d)| d.keeps_rarity_of == Some(item) && metal(*i).is_some());
            whole.and_then(|(_, d)| kind(d)).map(Pile::Part)
        });
        let more = own.tool.as_ref().map_or(Ql::ZERO, |g| g.counts);
        pile.map_or((Pile::Item(item), Ql::ZERO), |pile| (pile, more))
    }

    /// The rare things the bot has no use for: every one but what it works,
    /// fights and sleeps with.
    fn spare_rare(&self) -> Vec<Holding> {
        let (content, world) = (&self.sim.content, &self.sim.world);
        let bank = &world.bank;
        let stacks = bank.stacks.iter();
        let stacks = stacks.filter(|(key, s)| !key.is_plain() && !s.locked && s.count > 0);
        let mut spare: Vec<Holding> = stacks.map(|(key, _)| Holding::Stack(*key)).collect();
        let armed = gear::fights_with(content, world);
        let bed = buffs::bed(content, world).map(|(id, _)| id);
        let in_use = InUse::of(&self.sim);
        let used = |id: InstanceId, item: ItemId| {
            let tool = content.items.get(item).tool.is_some();
            tool && in_use.uses(Holding::Instance(id))
                || armed.contains(&id)
                || bed == Some(id)
                || bank_cmd::in_use(world, id)
        };
        let rare = bank.instances.iter();
        let rare = rare.filter(|(_, i)| i.rarity > Rarity::Common && !i.locked);
        let rare = rare.filter(|(id, i)| !used(**id, i.item));
        spare.extend(rare.map(|(id, _)| Holding::Instance(*id)));
        spare
    }

    /// The tool of `kind` it uses: it picks none by hand.
    fn best_tool(&self, kind: ToolKind) -> Option<(InstanceId, Ql)> {
        let world = &self.sim.world;
        gear::best_tool(&self.sim.content, world, &world.bank, (kind, None))
    }

    /// The first offer `wanted` that the bot can pay for.
    fn buy(&self, wanted: impl Fn(&Give) -> bool) -> Option<Command> {
        let shops = self.sim.content.shops.iter();
        shops
            .flat_map(|(shop, def)| (0u16..).zip(&def.offers).map(move |(n, o)| (shop, n, o)))
            .filter(|(_, _, offer)| wanted(&offer.give))
            .map(|(shop, offer, _)| {
                Command::Shop(ShopCmd::Buy {
                    shop,
                    offer,
                    count: 1,
                })
            })
            .find(|buy| self.sim.check(buy).is_ok())
    }

    /// Too poor for `item`, which a shop sells: sells what is worth most, of
    /// what no work takes first.
    fn earn(&self, item: ItemId) -> Option<Command> {
        let content = &self.sim.content;
        let mut offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
        if !offers.any(|o| matches!(o.give, Give::Item { item: i, .. } if i == item)) {
            return None;
        }
        let stacks = self.sim.world.bank.stacks.iter();
        let stacks = stacks.filter(|(key, s)| key.item != item && !s.locked && key.is_plain());
        let taken = |own| content.actions.iter().any(|(_, d)| takes(content, d, own));
        let worth = stacks.map(|(key, s)| {
            let worth = bank_cmd::sale_value(content, key.item, s.ql(), s.count);
            (!taken(key.item), worth, *key)
        });
        // Less buys nothing.
        let mut worth: Vec<_> = worth.filter(|w| w.1 >= Worth(100)).collect();
        worth.sort_unstable();
        let mut worth = worth.into_iter().rev();
        worth.find_map(|(_, _, key)| self.sell(Holding::Stack(key), u64::MAX))
    }

    /// The first kind of tool it uses that it has none of, got; or whose best
    /// one is worn, brought back to its best.
    fn upkeep(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let mut kinds: Vec<ToolKind> = content
            .actions
            .iter()
            .filter(|(a, d)| runs(d) && self.sim.unlocked(*a))
            .filter_map(|(_, d)| d.tool.as_ref().filter(|t| self.worth(t)).map(|t| t.kind))
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        let leaving = job.batch == u64::MAX;
        let job = Job {
            batch: job.batch.min(BATCH),
            ..job
        };
        kinds.into_iter().find_map(|kind| {
            match self.best_tool(kind) {
                None => self.tool(kind, job, 0),
                // A few seconds' work is nothing to leave on.
                Some((id, _)) => (!leaving).then(|| self.restore(id, job)).flatten(),
            }
        })
    }

    /// Whether a tool like `tool` is worth getting for itself: work needs it,
    /// or it only helps and can be made with what the bot knows.
    fn worth(&self, tool: &ToolUse) -> bool {
        let content = &self.sim.content;
        let is_kind = |item: ItemId| {
            let own = content.items.get(item).tool.as_ref();
            own.is_some_and(|t| t.kind == tool.kind)
        };
        let mut all = content.actions.iter();
        tool.need == Need::Required
            || self.best_tool(tool.kind).is_some()
            || all.any(|(a, d)| self.sim.unlocked(a) && d.outputs.iter().any(|o| is_kind(o.item)))
    }

    /// Brings `id` back to its best if it is worn, or gets what that takes.
    fn restore(&self, id: InstanceId, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let held = &self.sim.world.bank.instances[&id];
        if held.lost() < WORN {
            return None;
        }
        let restore = Command::Start {
            action: improve::action_for(content, held.item)?,
            target: Some(id),
            until: Until::QlAtLeast(held.best),
        };
        if self.sim.check(&restore).is_ok() {
            return Some(restore);
        }
        let tag = improve::restores(content, held.item)?;
        self.get(self.tagged(tag, &[])?, 5, job, 1)
    }

    /// Upgrades the worst of the tools it uses that is well below the limit,
    /// or gets what [`PASSES`] passes over it take.
    fn upgrade(&self, job: Job) -> Option<Command> {
        self.better(job, false)
    }

    /// [`Bot::upgrade`], or with `best` the best tool that can still get better.
    fn better(&self, job: Job, best: bool) -> Option<Command> {
        let (content, bank) = (&self.sim.content, &self.sim.world.bank);
        let least = if best { Ql::ZERO } else { ROOM };
        let mut picked: Option<(Ql, InstanceId, ActionId, ItemId)> = None;
        for kind in content.tool_kinds.ids() {
            let Some((id, _)) = self.best_tool(kind) else {
                continue;
            };
            let held = &bank.instances[&id];
            let Some(action) = improve::action_for(content, held.item) else {
                continue;
            };
            let steps = improve::profile(content, content.actions.get(action), held.item);
            let raises = steps.is_some_and(|p| !p.steps.is_empty());
            let limit = improve::limit(content, &self.sim.world, action);
            let room = limit.sub_floor(held.best) > least && self.sim.unlocked(action) && raises;
            if room && picked.is_none_or(|(ql, ..)| (held.ql > ql) == best && held.ql != ql) {
                picked = Some((held.ql, id, action, held.item));
            }
        }
        let (_, target, action, item) = picked?;
        let (profile, _) = content.items.get(item).improve?;
        let steps = &content.improve.get(profile).steps;
        for step in steps {
            match step.uses {
                ImproveStep::Tool(kind) if self.best_tool(kind).is_none() => {
                    return self.tool(kind, job, 1);
                }
                ImproveStep::Tool(_) | ImproveStep::Inputs => {}
                ImproveStep::Material(tag) => {
                    let each = steps.iter().filter(|s| s.uses == step.uses).count() as u64;
                    let item = self.tagged(tag, &[])?;
                    let want = each * u64::from(PASSES);
                    if self.have(item) < want.div_ceil(2) {
                        return self.get(item, want, job, 1);
                    }
                }
            }
        }
        let attempts = PASSES * u32::try_from(steps.len()).unwrap_or(1);
        let start = Command::Start {
            action,
            target: Some(target),
            until: Until::Count(attempts),
        };
        // A worn one is brought back first, which takes a material too.
        match self.sim.check(&start) {
            Err(Refusal::NoneOf(tag) | Refusal::NoneAllowed(_, tag, _)) => {
                self.get(self.tagged(tag, &[])?, 5, job, 1)
            }
            Err(Refusal::NoFuel(..)) => self.logs(job, 1),
            _ => Some(start),
        }
    }

    /// A new tool of `kind`: made if something makes one, else bought.
    fn tool(&self, kind: ToolKind, job: Job, depth: u8) -> Option<Command> {
        let content = &self.sim.content;
        let is_kind = |item: ItemId| {
            let tool = content.items.get(item).tool.as_ref();
            tool.is_some_and(|t| t.kind == kind)
        };
        let made = content
            .actions
            .iter()
            .filter(|(_, d)| runs(d) && d.outputs.iter().any(|o| is_kind(o.item)))
            .min_by_key(|&(a, d)| self.hardness(a, d));
        made.and_then(|(action, _)| self.run(action, 1, job, depth + 1))
            .or_else(|| self.buy(|give| matches!(give, Give::Item { item, .. } if is_kind(*item))))
    }

    /// Trains `skill` on its open action with the best gain an hour.
    fn train(&self, skill: SkillId, job: Job, depth: u8) -> Option<Command> {
        let content = &self.sim.content;
        let actions = content.actions_of_skill.get(&skill)?;
        let mut open: Vec<(Pts, ActionId)> = actions
            .iter()
            .filter(|&&a| self.sim.unlocked(a))
            // What goes on by itself is loaded, and teaches as it is made.
            .filter(|&&a| self.sim.content.actions.get(a).kind != ActionKind::Burn)
            .filter_map(|&a| Some((self.sim.plan(a, None).ok()?.gain_per_hour, a)))
            .collect();
        open.sort_unstable_by(|a, b| b.cmp(a));
        if open.is_empty()
            && depth < DEPTH
            && let Some(step) = self.unlock(skill, job, depth)
        {
            return Some(step);
        }
        // Nothing of it is open: what the first of it waits for.
        let first = open.is_empty().then(|| {
            let ways = actions.iter().filter(|&&a| runs(content.actions.get(a)));
            ways.min_by_key(|&&a| (content.actions.get(a).difficulty, a))
        });
        // The best one it can run or work towards.
        let all = open.into_iter().map(|(_, a)| a);
        all.chain(first.flatten().copied())
            .find_map(|a| self.run(a, u64::MAX, job, depth + 1))
    }

    /// The step that opens the first work of `skill`, where another skill
    /// does: by its work, or by fighting. None once some of it is open.
    fn unlock(&self, skill: SkillId, job: Job, depth: u8) -> Option<Command> {
        let content = &self.sim.content;
        let actions = content.actions_of_skill.get(&skill)?;
        if depth > DEPTH || actions.iter().any(|&a| self.sim.unlocked(a)) {
            return None;
        }
        let needs = actions.iter().filter_map(|&a| {
            match self.sim.first_unmet(&content.actions.get(a).requires)? {
                Req::Skill(other, at) if *other != skill => Some((*at, *other)),
                _ => None,
            }
        });
        let (_, other) = needs.min()?;
        if !content.actions_of_skill.contains_key(&other) {
            return self.fight();
        }
        self.train(other, job, depth + 1)
    }

    /// Trains the lowest skill with an action of `kind`. Only who trains Tracking follows
    /// its trails: one takes hours, and the pace of all else would rest on them.
    fn train_lowest(&self, kind: ActionKind, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let mut skills: Vec<(Pts, SkillId)> = content
            .actions_of_skill
            .iter()
            .filter(|(_, all)| {
                let mut all = all.iter().map(|&a| content.actions.get(a));
                all.any(|d| d.kind == kind && d.trail.is_none())
            })
            .map(|(&s, _)| (self.sim.world.skill(s), s))
            .collect();
        skills.sort_unstable();
        skills.into_iter().find_map(|(_, s)| self.train(s, job, 0))
    }

    /// Makes the finished good made least so far, the easiest of them.
    fn next_good(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let mut goods: Vec<(u32, Pts, ActionId)> = content
            .actions
            .iter()
            .filter(|(_, d)| runs(d))
            .filter_map(|(a, d)| {
                let good = d
                    .outputs
                    .iter()
                    .find(|o| !content.items.get(o.item).stack)?;
                let made = self.log.made.get(&good.item).copied();
                Some((made.unwrap_or(0), d.difficulty, a))
            })
            .collect();
        goods.sort_unstable();
        goods.into_iter().find_map(|(.., a)| self.run(a, 1, job, 0))
    }

    /// An action never done that can start now, trails aside ([`Bot::train_lowest`]).
    fn untried(&self) -> Option<ActionId> {
        let mut actions = self.sim.content.actions.iter();
        let found = actions.find(|&(a, d)| {
            d.trail.is_none()
                && !self.sim.world.familiarity.contains_key(&a)
                && work::startable(&self.sim, a, None, Until::Forever).is_ok()
        });
        found.map(|(a, _)| a)
    }

    /// The first dish not known yet that it has the level and everything for.
    fn new_dish(&self) -> Option<Command> {
        let content = &self.sim.content;
        let mut unknown = content.kitchen.hidden.iter().copied();
        unknown.find_map(|a| {
            let open = !kitchen::knows(content, &self.sim.world, a) && self.sim.unlocked(a);
            let cook = self.cook(a).filter(|_| open)?;
            self.sim.check(&cook).is_ok().then_some(cook)
        })
    }

    /// The step towards the easiest dish not known yet: what it takes, then
    /// itself.
    fn seek_dish(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let unknown = content.kitchen.hidden.iter().copied();
        let unknown = unknown
            .filter(|&a| !kitchen::knows(content, &self.sim.world, a) && self.sim.unlocked(a));
        let mut unknown: Vec<ActionId> = unknown.collect();
        unknown.sort_by_key(|&a| (content.actions.get(a).difficulty, a));
        unknown.into_iter().find_map(|a| self.run(a, 1, job, 0))
    }

    /// Cooks one of `action` to learn it, with what the bot holds of what it
    /// takes; none while something lacks.
    fn cook(&self, action: ActionId) -> Option<Command> {
        let content = &self.sim.content;
        let def = content.actions.get(action);
        let named = |i: &Input| match i {
            Input::Item { item, .. } => Some(*item),
            Input::Tag { .. } => None,
        };
        let mut items: Vec<ItemId> = def.inputs.iter().filter_map(named).collect();
        for input in &def.inputs {
            match *input {
                Input::Item { item, count, .. } if self.have(item) < count.into() => return None,
                Input::Item { .. } => {}
                Input::Tag { tag, count, .. } => {
                    let of = content.items_with_tag.get(&tag)?.iter();
                    let of = of.filter(|&i| !items.contains(i) && self.have(*i) >= count.into());
                    let most = *of.max_by_key(|&&i| self.have(i))?;
                    items.push(most);
                }
            }
        }
        let vessel = Vessel::of(def);
        Some(Command::Kitchen(KitchenCmd::Cook { vessel, items }))
    }

    /// Whether the next job goes on with what it knows, however much is new:
    /// one in three does.
    fn goes_on(&self) -> bool {
        self.jobs % 3 == 2
    }

    /// The step towards the first station of a kind it has none of, once its
    /// level is there: what the work that waits for one leads to.
    fn new_station(&self, job: Job) -> Option<Command> {
        let content = &self.sim.content;
        let builds = content.actions.iter().filter(|(_, d)| {
            let station = d
                .project
                .and_then(|p| content.projects.get(p).station.as_ref());
            let none = station.is_some_and(|s| !self.sim.has_station(s.of));
            none && self.sim.first_unmet(&d.requires).is_none()
        });
        let (build, _) = builds.min_by_key(|&(a, d)| (d.difficulty, a))?;
        self.run(build, u64::MAX, job, 0)
    }

    /// Something never done or never cooked, or a first station; one job in three,
    /// and with nothing new, by turns a fight, a good, and the lowest gathering
    /// and making skills, or a dish to find.
    fn bit_of_everything(&self, job: Job) -> Option<Command> {
        if !self.goes_on() {
            let new = self.untried().map(|action| start(action, 5));
            let new = new.or_else(|| self.new_dish());
            if let Some(new) = new.or_else(|| self.new_station(job)) {
                return Some(new);
            }
        }
        match self.turn % 4 {
            0 => self.fight(),
            1 if self.turn % 8 == 5 => self.raise(job).or_else(|| self.next_good(job)),
            // As the guide taught it: a tool made better now and then.
            1 => self.upgrade(job).or_else(|| self.next_good(job)),
            2 => self.train_lowest(ActionKind::Gather, job),
            _ => {
                let seek = self.turn % 8 == 3;
                let dish = seek.then(|| self.seek_dish(job)).flatten();
                dish.or_else(|| self.train_lowest(ActionKind::Make, job))
            }
        }
    }

    /// A fight with the great beast that is here, if the character is up to it,
    /// else in the newest place with a foe it is up to: by turns the weakest
    /// creature never beaten, the hardest it is up to, and any.
    fn fight(&self) -> Option<Command> {
        let content = &self.sim.content;
        let beaten = |c| {
            let key = format!("kill.{}", content.creatures.names.name(c));
            self.log.report.firsts.contains_key(&key)
        };
        // At most `percent` of the retreat line a kill.
        let up_to = |c: &CreatureId, percent| {
            combat::cost(&self.sim, *c, None).is_some_and(|w| w <= percent)
        };
        let open = content.areas.iter();
        let open = open.filter(|&(a, _)| combat::engageable(&self.sim, a, None).is_ok());
        let mut open: Vec<_> = open.map(|(a, def)| (def.level(), a, def)).collect();
        open.sort_unstable_by_key(|&(level, a, _)| (level, a));
        let engage = |area, creature| Command::Fight(FightCmd::Engage { area, creature });
        let here = self.sim.world.hunt.uniques.here;
        let here = here.filter(|h| {
            let takes = combat::pace::to_beat(&self.sim, h.creature);
            let odds = combat::odds::odds(&self.sim, h.creature);
            takes.is_some_and(|steps| steps <= BEAST) && odds.is_some_and(|odds| odds >= ODDS)
        });
        let hunt = here.map(|h| engage(h.area, Some(h.creature)));
        if let Some(hunt) = hunt.filter(|hunt| self.sim.check(hunt).is_ok()) {
            return Some(hunt);
        }
        for &(_, area, def) in open.iter().rev() {
            let foes = def.foes.iter().map(|&(c, _)| c).filter(|c| up_to(c, 100));
            let foes: Vec<CreatureId> = foes.collect();
            let new = foes.iter().filter(|&&c| !beaten(c));
            let new = new.min_by_key(|&&c| content.creatures.get(c).wounds_max);
            let hardest = foes
                .iter()
                .max_by_key(|&&c| combat::cost(&self.sim, c, None));
            let creature = match self.fights % 3 {
                0 => new.or(hardest),
                1 => hardest,
                _ if foes.len() == def.foes.len() => None,
                _ => hardest,
            };
            if !foes.is_empty() {
                return Some(engage(area, creature.copied()));
            }
        }
        let &(_, area, def) = open.first()?;
        Some(engage(area, def.foes.first().map(|&(c, _)| c)))
    }

    /// A fight with something that leaves `item`, in a place that is open.
    fn hunt(&self, item: ItemId) -> Option<Command> {
        let content = &self.sim.content;
        let leaves = |c: CreatureId| {
            let table = content.loot.get(content.creatures.get(c).loot);
            let mut rows = table.always.iter().chain(&table.entries);
            rows.any(|row| row.item == item)
        };
        let all = content.areas.iter();
        let all = all.flat_map(|(area, def)| def.foes.iter().map(move |&(c, _)| (area, c)));
        let foes = all.filter(|&(_, c)| leaves(c));
        let foes = foes.filter_map(|(area, c)| Some((combat::cost(&self.sim, c, None)?, area, c)));
        let fights = foes
            .filter(|&(cost, ..)| cost <= 200)
            .map(|(cost, area, c)| {
                let creature = Some(c);
                (cost, Command::Fight(FightCmd::Engage { area, creature }))
            });
        let open = fights.filter(|(_, fight)| self.sim.check(fight).is_ok());
        open.min_by_key(|&(cost, _)| cost).map(|(_, fight)| fight)
    }

    /// What sorts the ways to one thing: one it can do now before one it must
    /// train for, then the easiest.
    fn hardness(&self, action: ActionId, def: &ActionDef) -> (bool, Pts, ActionId) {
        (!self.sim.unlocked(action), def.difficulty, action)
    }

    /// The step that gets `want` units of `item`.
    fn get(&self, item: ItemId, want: u64, job: Job, depth: u8) -> Option<Command> {
        let content = &self.sim.content;
        let made = content
            .actions
            .iter()
            .filter(|(_, d)| gives(content, d, item));
        // What makes it before what may find it.
        let made = made.min_by_key(|&(a, d)| {
            let finds = !d.outputs.iter().any(|o| o.item == item);
            (finds, self.hardness(a, d))
        });
        let sold = || self.buy(|give| matches!(give, Give::Item { item: i, .. } if *i == item));
        let Some((action, def)) = made else {
            return sold()
                .or_else(|| self.hunt(item))
                .or_else(|| self.earn(item));
        };
        // What a corpse gives is bought where it can be: a fight is no errand.
        if def.kind == ActionKind::Butcher
            && let Some(buy) = sold()
        {
            return Some(buy);
        }
        // The rock itself is wanted: its veins are left for later.
        if def.face.is_some() && !self.sim.world.veins.leave {
            return Some(Command::Setting(SettingCmd::MineVeins(false)));
        }
        let short = want.saturating_sub(self.have(item));
        let chance = u64::from(self.sim.plan(action, None).ok()?.chance.0).max(1);
        let each: u64 = def
            .outputs
            .iter()
            .filter(|o| o.item == item)
            .map(|o| u64::from(o.count.0 + o.count.1))
            .sum();
        // Attempts for `short` at the average count and the chance.
        let one = u64::from(Chance::ONE.0);
        let table = def.extra.map(|t| content.loot.get(t));
        let found = table.and_then(|t| loot::odds(t).into_iter().find(|(i, _)| *i == item));
        let (each, chance) = match found {
            Some((_, odds)) if each == 0 => (2, chance * u64::from(odds.0) / one),
            _ => (each, chance),
        };
        let attempts = (short * 2 * one).div_ceil(each.max(1) * chance.max(1));
        self.run(action, attempts, job, depth + 1)
    }

    /// Plain units (or instances) of `item` in the bank: no work takes a rare
    /// one by itself.
    fn have(&self, item: ItemId) -> u64 {
        self.sim.world.bank.plain(item)
    }

    /// The step towards logs for the fire work needs.
    fn logs(&self, job: Job, depth: u8) -> Option<Command> {
        let log = self.tagged(fires::basic(&self.sim.content)?, &[])?;
        self.get(log, self.have(log) + PLENTY, job, depth)
    }

    /// The step towards `attempts` of `action`: the skill, the tool or the
    /// inputs it lacks, else the action itself. It starts once it has
    /// inputs for half of them, so it doesn't go back for each one.
    fn run(&self, action: ActionId, attempts: u64, job: Job, depth: u8) -> Option<Command> {
        if depth > DEPTH {
            return None;
        }
        let content = &self.sim.content;
        let def = content.actions.get(action);
        let known = kitchen::knows(content, &self.sim.world, action);
        if !known && job.batch == u64::MAX {
            // It is cooked once, and the bot is about to leave.
            return None;
        }
        if let Some(req) = self.sim.first_unmet(&def.requires) {
            return match req {
                Req::Skill(skill, _) if Some(*skill) == content.tuning.combat.fighting => {
                    self.fight()
                }
                Req::Skill(skill, _) => self.train(*skill, job, depth + 1),
                Req::Station(project) => {
                    let mut ways = content.actions.iter();
                    let (build, _) = ways.find(|(_, d)| d.project == Some(*project))?;
                    self.run(build, u64::MAX, job, depth + 1)
                }
                _ => None,
            };
        }
        let done = def
            .project
            .and_then(|p| projects::barred(content, &self.sim.world, p));
        if done.is_some() {
            return None;
        }
        if let Some(p) = def.station.filter(|&p| !self.sim.has_station(p)) {
            return self.station(p, job, depth + 1);
        }
        if def.kind == ActionKind::Burn {
            return self.burn(action, attempts, job, depth);
        }
        // Worked for its own sake, the rock's veins are mined again.
        if def.face.is_some() && attempts == u64::MAX && self.sim.world.veins.leave {
            return Some(Command::Setting(SettingCmd::MineVeins(true)));
        }
        let plan = self.sim.plan(action, None).ok()?;
        for missing in &plan.missing {
            match missing {
                Refusal::NoTool(kind) => return self.tool(*kind, job, depth + 1),
                // A road laid already: nothing it gets would let it start. A vein
                // not found yet is looked for, below.
                Refusal::Rule(_) if def.vein.is_none() => return None,
                _ => {}
            }
        }
        if let (Some(vein), None) = (&def.vein, plan.vein) {
            return self.seek(action, vein.of, job, depth);
        }
        if let Some(vein) = def.vein.as_ref().filter(|_| job.batch == u64::MAX) {
            // Mined for the night: on at the rock when the vein is empty, for more
            // of the same.
            return self.look_for(action, vein.of).or(Some(Command::Start {
                action,
                target: None,
                until: Until::Forever,
            }));
        }
        let in_task = job.task / u64::from(plan.steps.max(1));
        let mut attempts = attempts.min(in_task).min(job.batch);
        if let Some(p) = def.project {
            // The pieces left, which take what the next one does.
            let set = self.sim.world.projects.going.get(&p).map_or(0, |g| g.done);
            let left = content.projects.get(p).pieces().saturating_sub(set);
            attempts = attempts.min(u64::from(left));
        }
        let mut attempts = attempts.max(1);
        // What a new dish names isn't one of its kinds too ([`Bot::cook`]).
        let mut used: Vec<ItemId> = Vec::new();
        if !known {
            used.extend(def.inputs.iter().filter_map(|i| match i {
                Input::Item { item, .. } => Some(*item),
                Input::Tag { .. } => None,
            }));
        }
        for input in projects::inputs(content, &self.sim.world, def) {
            let (item, each) = match *input {
                Input::Item { item, count, .. } => (item, u64::from(count)),
                Input::Tag { tag, count, .. } => {
                    let item = self.tagged(tag, &used)?;
                    if !known {
                        used.push(item);
                    }
                    (item, u64::from(count))
                }
            };
            let runs = self.have(item) / each.max(1);
            if runs < attempts.div_ceil(2) {
                return self.get(item, attempts * each, job, depth + 1);
            }
            attempts = attempts.min(runs);
        }
        if plan
            .missing
            .iter()
            .any(|r| matches!(r, Refusal::NoFuel(..)))
        {
            return self.logs(job, depth + 1);
        }
        let ready = plan.missing.is_empty();
        if !known {
            return self.cook(action).filter(|_| ready);
        }
        ready.then(|| start(action, u32::try_from(attempts).unwrap_or(u32::MAX)))
    }

    /// The step towards looking for nothing at the rock `face` but what `mine` mines;
    /// none once it is so.
    fn look_for(&self, mine: ActionId, face: ActionId) -> Option<Command> {
        if self.sim.world.veins.leave {
            return Some(Command::Setting(SettingCmd::MineVeins(true)));
        }
        let ores = veins::ores(&self.sim.content, face);
        let action = ores
            .into_iter()
            .find(|&ore| veins::looked_for(&self.sim.world, ore) != (ore == mine))?;
        let on = action == mine;
        Some(Command::Setting(SettingCmd::Look { action, on }))
    }

    /// The step towards a vein of what `mine` mines: only that ore is looked
    /// for, then a few turns at the rock `face`, or a night of them. What is
    /// found is mined by itself.
    fn seek(&self, mine: ActionId, face: ActionId, job: Job, depth: u8) -> Option<Command> {
        if let Some(look) = self.look_for(mine, face) {
            return Some(look);
        }
        let turns = if job.batch == u64::MAX { u64::MAX } else { 6 };
        self.run(face, turns, job, depth + 1)
    }

    /// The step towards `units` of what burns by itself: what goes in, a room
    /// half full of it at least where so many are wanted, then the load. None
    /// while every room is taken: other work goes on.
    fn burn(&self, action: ActionId, units: u64, job: Job, depth: u8) -> Option<Command> {
        let content = &self.sim.content;
        let full = Err(Refusal::Rule(projects::REFUSED_ROOMS_FULL));
        if projects::loadable(&self.sim, action) == full {
            return None;
        }
        let def = content.actions.get(action);
        let room = def
            .station
            .and_then(|p| projects::station(content, &self.sim.world, p))
            .map_or(1, |s| u64::from(s.room));
        let single = !projects::goes_again(content, action);
        let units = if single {
            1
        } else {
            units.min(room / 2).max(1)
        };
        for input in &def.inputs {
            let (item, each) = match *input {
                Input::Item { item, count, .. } => (item, u64::from(count)),
                Input::Tag { tag, count, .. } => (self.tagged(tag, &[])?, u64::from(count)),
            };
            if self.have(item) < units * each {
                return self.get(item, units * each, job, depth + 1);
            }
        }
        // Else as many as fit.
        let units = u32::from(single);
        let load = Command::Project(ProjectCmd::Load { action, units });
        self.sim.check(&load).is_ok().then_some(load)
    }

    /// The item of `tag` to use, none of `but`: the one there is most of, else
    /// the first.
    fn tagged(&self, tag: TagId, but: &[ItemId]) -> Option<ItemId> {
        let (content, world) = (&self.sim.content, &self.sim.world);
        // A bot switches nothing on or off.
        let rule = allow::rule(content, world, Taker::Any, tag);
        let items = allow::fits(content, tag).iter().rev();
        let items = items.filter(|i| !but.contains(i) && rule.may(**i));
        let most = items.max_by_key(|&&i| self.have(i))?;
        Some(*most)
    }
}

/// What the bot keeps the best two of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Pile {
    /// A thing.
    Item(ItemId),
    /// A kind of tool, whatever metal it is of: it works with one.
    Tool(ToolKind),
    /// The metal part of a kind of tool.
    Part(ToolKind),
}

/// How big a job: its length, and its most attempts.
#[derive(Clone, Copy)]
struct Job {
    task: u64,
    batch: u64,
}

fn start(action: ActionId, attempts: u32) -> Command {
    Command::Start {
        action,
        target: None,
        until: Until::Count(attempts),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{ContentFile, fixtures};

    const HOUR: Steps = Steps::secs(3_600);
    const DAY: Steps = Steps::secs(86_400);

    fn personas(content: &Content) -> Vec<Persona> {
        let skill = content.skills.names.get("woodcutting").unwrap();
        vec![
            Persona::focused("woodcutting".to_owned(), skill),
            Persona::chain(),
            Persona::casual(),
        ]
    }

    /// A bot in `sim`'s world that has done nothing yet.
    fn at_screen(sim: Sim) -> Bot {
        let content = Arc::clone(&sim.content);
        Bot {
            sim,
            log: Log {
                content,
                report: Report::default(),
                made: BTreeMap::new(),
                now: Beat::default(),
                clock: Steps::default(),
                live: true,
                back: false,
            },
            style: Style::Chain,
            guide: Vec::new(),
            lesson: 0,
            windows: Vec::new(),
            locked: Vec::new(),
            turn: 0,
            jobs: 0,
            fights: 0,
            since: Steps::default(),
        }
    }

    #[test]
    fn a_bot_gets_another_for_a_dish_that_names_one_of_the_kind() {
        let content = fixtures::with_kitchen();
        let mut sim = Sim::new(Arc::clone(&content), 7);
        // An onion and any vegetable: what it holds most of is onions, and the
        // shop sells the carrot.
        for (name, n) in [("pot", 1), ("onion", 9)] {
            let item = content.items.names.get(name).unwrap();
            sim.world.grant(&content, item, n, Ql(200_000));
        }
        let soup = content.actions.names.get("root_soup").unwrap();
        let mut bot = at_screen(sim);
        let job = Job {
            task: TASK,
            batch: BATCH,
        };
        for _ in 0..2 {
            let next = bot.run(soup, 1, job, 0).unwrap();
            bot.sim.apply_to(&next, &mut bot.log).unwrap();
        }
        let look = Command::Advance { steps: 1_800 };
        bot.sim.apply_to(&look, &mut bot.log).unwrap();
        assert!(kitchen::knows(&content, &bot.sim.world, soup));
    }

    #[test]
    fn a_crafter_restores_what_is_worn_and_upgrades_its_worst_tool() {
        let content = fixtures::with_upgrade();
        let mut sim = Sim::new(Arc::clone(&content), 7);
        let saw = InstanceId(1);
        let kind = content.tool_kinds.get("saw").unwrap();
        for name in ["log_birch", "plank_birch"] {
            let item = content.items.names.get(name).unwrap();
            sim.world.grant(&content, item, 40, Ql(200_000));
        }
        sim.world.bank.instances.get_mut(&saw).unwrap().ql = Ql(120_000);
        let (carpentry, _) = content.skills.find("carpentry").unwrap();
        sim.world.skills[usize::from(carpentry.0)] = Pts::points(30);
        let mut bot = at_screen(sim);
        let job = Job {
            task: TASK,
            batch: BATCH,
        };
        let restore = bot.upkeep(job).unwrap();
        bot.sim.apply_to(&restore, &mut bot.log).unwrap();
        bot.sim
            .apply_to(&Command::Advance { steps: 9_000 }, &mut bot.log)
            .unwrap();
        // As new again, so it is counted: its number is another.
        let (saw, ql) = bot.best_tool(kind).unwrap();
        assert_eq!(ql, Ql(200_000));
        assert_eq!(bot.sim.world.bank.instances.len(), 2, "the saw, a hatchet");
        assert_eq!(bot.upkeep(job), None);
        // A little worn, with nothing to bring it back with: that first.
        let whole = bot.sim.clone();
        let plank = content.items.names.get("plank_birch").unwrap();
        bot.sim.world.bank.stacks.retain(|key, _| key.item != plank);
        let own = bot.sim.world.own(saw);
        bot.sim.world.bank.instances.get_mut(&own).unwrap().ql = Ql(180_000);
        let first = bot.upgrade(job).unwrap();
        assert_eq!(bot.sim.check(&first), Ok(()));
        bot.sim = whole;
        let upgrade = bot.upgrade(job).unwrap();
        bot.sim.apply_to(&upgrade, &mut bot.log).unwrap();
        bot.sim
            .apply_to(&Command::Advance { steps: 36_000 }, &mut bot.log)
            .unwrap();
        assert!(bot.log.report.firsts.contains_key("upgraded"));
        assert!(bot.best_tool(kind).unwrap().1 > Ql(180_000));
    }

    #[test]
    fn a_road_builder_goes_on_past_a_road_that_is_done() {
        let content = fixtures::with_roads();
        let mut sim = Sim::new(Arc::clone(&content), 7);
        let (carpentry, _) = content.skills.find("carpentry").unwrap();
        sim.world.skills[usize::from(carpentry.0)] = Pts::points(60);
        sim.world.coins = Coins(1_000_000);
        let mut bot = at_screen(sim);
        let job = Job {
            task: TASK,
            batch: BATCH,
        };
        let (wood, def) = content.roads.find("wood").unwrap();
        for _ in 0..400 {
            let lay = crate::roads::lay_now(&content, &bot.sim.world, wood);
            let Some(next) = lay.and_then(|lay| bot.run(lay, 9, job, 0)) else {
                break;
            };
            bot.sim.apply_to(&next, &mut bot.log).unwrap();
            let look = Command::Advance { steps: 3_600 };
            bot.sim.apply_to(&look, &mut bot.log).unwrap();
        }
        let laid = crate::roads::stretches(&bot.sim.world, wood);
        assert_eq!(laid, def.stretches());
        for mark in ["stretch", "road.wood.3", "road.wood.5"] {
            assert!(bot.log.report.firsts.contains_key(mark), "{mark}");
        }
        let done = def.grades[0].lay;
        assert_eq!(bot.run(done, 9, job, 0), None);
    }

    #[test]
    fn a_bot_never_asks_to_sell_what_it_wears() {
        let content = fixtures::dear(&[]);
        let mut sim = Sim::new(Arc::clone(&content), 7);
        let (saw, _) = content.items.find("saw").unwrap();
        sim.world.grant(&content, saw, 1, Ql(50_000));
        sim.world.grant(&content, saw, 2, Ql(300_000));
        let held = sim.world.bank.instances.iter();
        let of_saw = held.filter(|(_, i)| i.item == saw);
        let worst = of_saw.min_by_key(|(_, i)| i.best).map(|(&id, _)| id);
        let slot = content.slots.ids().next().unwrap();
        sim.world.equipped.insert(slot, worst.unwrap());
        // Four saws, the worst in hand: the worst of the others goes.
        let mut bot = at_screen(sim);
        let sale = bot.tidy().unwrap();
        bot.sim.apply_to(&sale, &mut bot.log).unwrap();
        assert!(bot.sim.world.bank.instances.contains_key(&worst.unwrap()));
        assert_eq!(bot.tidy(), None);
    }

    /// Two metals beside the tiny content, with a saw and its blade of each.
    const METALS: &str = r#"(
        materials: [
            (id: "tin", class: Metal, tier: 1, difficulty: "0", improve_difficulty: "0", value: "1", ink: "wood_pale"),
            (id: "steel", class: Metal, tier: 1, difficulty: "0", improve_difficulty: "0", value: "1", ink: "wood_pale",
             tool: (counts: "6", mods: [(target: Speed(All), op: Pct("-5%"))])),
        ],
        items: [
            (id: "blade_{m}", over: ["tin", "steel"], tags: ["tool_head"], material: "{m}", weight: "1kg", value: "9.00c",
             icon: "x"),
            (id: "saw_{m}", over: ["tin", "steel"], material: "{m}", weight: "1kg", value: "9.00c", icon: "x",
             tool: (kind: "saw"), keeps_rarity_of: "blade_{m}"),
        ],
        shops: [(id: "smith", offers: [
            (give: Item(item: "blade_tin", ql: "20"), price: "20.00c"), (give: Item(item: "blade_steel", ql: "20"), price: "20.00c"),
            (give: Item(item: "saw_tin", ql: "20"), price: "20.00c"), (give: Item(item: "saw_steel", ql: "20"), price: "20.00c"),
        ])],
        text: {
            "material.tin": "Tin", "material.steel": "Steel", "shop.smith": "Smith",
            "item.blade_{m}": "{M} blade", "item.blade_{m}.about": "A blade.",
            "item.saw_{m}": "{M} saw", "item.saw_{m}.about": "A saw.",
        },
    )"#;

    #[test]
    fn a_bot_keeps_two_tools_of_a_kind_whatever_their_metal() {
        let files = [("tiny.ron", fixtures::TINY), ("metals.ron", METALS)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
        let mut sim = Sim::new(Arc::clone(&content), 7);
        sim.world.bank.instances.clear();
        // The steel ones count as six better than they are.
        for (id, ql) in [("tin", 30), ("tin", 29), ("steel", 20), ("steel", 27)] {
            for part in ["saw", "blade"] {
                let item = content.items.names.get(&format!("{part}_{id}")).unwrap();
                sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
            }
        }
        let mut bot = at_screen(sim);
        while let Some(sale) = bot.tidy() {
            bot.sim.apply_to(&sale, &mut bot.log).unwrap();
        }
        let held = bot.sim.world.bank.instances.values();
        let mut left: Vec<(&str, u32)> = held
            .map(|i| (content.items.get(i.item).id.as_str(), i.best.0 / Ql::SCALE))
            .collect();
        left.sort_unstable();
        let best = [
            ("blade_steel", 27),
            ("blade_tin", 30),
            ("saw_steel", 27),
            ("saw_tin", 30),
        ];
        assert_eq!(left, best);
    }

    /// A poor thing alone makes no bundle and sells in no way: the good ones like it are
    /// sold all the same.
    #[test]
    fn things_too_few_for_a_bundle_hold_up_none_of_the_rest() {
        let files = [("tiny.ron", fixtures::TINY), ("metals.ron", METALS)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
        let saw = content.items.names.get("saw_tin").unwrap();
        let (poor, good) = (Ql(Ql::SCALE), Ql(50 * Ql::SCALE));
        let cheap = |ql| trade::cheap(&content, (saw, Rarity::Common), ql);
        assert!(cheap(poor) && !cheap(good));
        let mut sim = Sim::new(Arc::clone(&content), 7);
        sim.world.bank.instances.clear();
        sim.world.grant(&content, saw, 1, poor);
        sim.world.grant(&content, saw, 5, good);
        let mut bot = at_screen(sim);
        while let Some(sale) = bot.tidy() {
            bot.sim.apply_to(&sale, &mut bot.log).unwrap();
        }
        let left = bot.sim.world.bank.instances.values();
        let left: Vec<Ql> = left.map(|i| i.ql).collect();
        assert_eq!(left.iter().filter(|&&ql| ql == good).count(), 2);
        assert_eq!(left.iter().filter(|&&ql| ql == poor).count(), 1);
    }

    /// Things made to be sold are sold with room to spare: single things take no slot,
    /// so waiting for a full bank would keep the goods for ever.
    #[test]
    fn a_bot_with_room_sells_what_is_only_to_be_sold() {
        let brick = r#"(
            items: [(id: "brick", stack: true, weight: "1kg", value: "0.09c", icon: "x")],
            text: { "item.brick": "Brick", "item.brick.about": "A brick." },
        )"#;
        let files = [("tiny.ron", fixtures::TINY), ("brick.ron", brick)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
        let goods = content.items.names.get("brick").unwrap();
        let log = content.items.names.get("log_birch").unwrap();
        let mut sim = Sim::new(Arc::clone(&content), 7);
        sim.world.bank.stacks.clear();
        sim.world.grant(&content, log, 100_000, Ql(500_000));
        assert_eq!(at_screen(sim.clone()).tidy(), None, "work takes logs");
        sim.world.grant(&content, goods, 100_000, Ql(500_000));
        assert!(sim.world.bank.free(&content) > 3);
        let mut bot = at_screen(sim);
        let coins = bot.sim.world.coins;
        while let Some(sale) = bot.tidy() {
            bot.sim.apply_to(&sale, &mut bot.log).unwrap();
        }
        assert!(bot.sim.world.coins > coins);
        assert_eq!(bot.sim.world.bank.plain(log), 100_000);
    }

    #[test]
    fn a_bot_short_of_slots_never_sells_food_for_room() {
        let content = fixtures::with_pantry();
        let mut sim = Sim::new(Arc::clone(&content), 7);
        let mut hold = |name: &str, n| {
            let item = content.items.names.get(name).unwrap();
            sim.world.grant(&content, item, n, Ql(200_000));
            item
        };
        hold("thyme", 900);
        // Enough for a bundle: one twig is worth next to nothing.
        let twig = hold("twig", 600);
        sim.world.bank.slots = sim.world.bank.used(&content);
        sim.world.coins = crate::Coins(0);
        let bot = at_screen(sim);
        let Some(Command::Bank(BankCmd::Bundle { what, .. })) = bot.tidy() else {
            panic!("a full bank makes something to sell");
        };
        assert_eq!(what, Holding::Stack(StackKey::common(twig)));
    }

    /// Bundles of a cheap stack leave some behind, so its slot stays taken: a bot that sold
    /// what its own skill works with for room would sell it again at every look, and do
    /// nothing else.
    #[test]
    fn a_bot_short_of_slots_never_sells_what_its_skill_takes_for_no_room() {
        let content = fixtures::tiny();
        let good = Ql(500_000);
        let cheap = |item| crate::trade::cheap(&content, (item, Rarity::Common), good);
        let mut works = content.actions.iter().flat_map(|(_, def)| {
            let items = content.items.iter().filter(|(_, d)| d.stack);
            let items = items.filter(|(id, _)| !content.in_pantry(*id) && cheap(*id));
            let own = items.filter(|(id, _)| takes(&content, def, *id));
            own.map(|(id, _)| (def.skill, id))
        });
        let (skill, item) = works.next().unwrap();
        let tidy = |more: u32, style: Style| {
            let mut sim = Sim::new(Arc::clone(&content), 7);
            sim.world.bank.stacks.clear();
            let key = sim.world.bank.put(item, Rarity::Common, 1, good);
            let size = bundle::offer(&sim, Holding::Stack(key)).unwrap().size;
            sim.world.bank.put(item, Rarity::Common, 2 * size - 1, good);
            sim.world.grant(&content, item, more, good);
            sim.world.bank.slots = sim.world.bank.used(&content);
            sim.world.coins = Coins(0);
            let bot = Bot {
                style,
                ..at_screen(sim)
            };
            let made = Command::Bank(BankCmd::Bundle {
                what: Holding::Stack(key),
                count: u64::MAX,
            });
            assert!(bot.tidy().is_none_or(|step| step == made));
            bot.tidy().is_some()
        };
        assert!(tidy(0, Style::Focused(skill)), "all of it goes");
        assert!(!tidy(1, Style::Focused(skill)), "one stays, and its slot");
        assert!(tidy(1, Style::Chain), "of no use to its own work");
    }

    #[test]
    fn one_seed_plays_one_way_and_every_step_is_counted() {
        let content = fixtures::tiny();
        for persona in personas(&content) {
            let report = play(&content, &persona, 7, &[HOUR, DAY]);
            assert_eq!(report, play(&content, &persona, 7, &[HOUR, DAY]));
            let last = &report.checkpoints[1];
            assert_eq!(report.checkpoints.len(), 2, "{}", persona.name);
            assert!(last.at.wall >= DAY && last.at.wall.0 < DAY.0 + SLICE);
            let live = report.live;
            let at_screen: u64 = persona.day.iter().map(|d| Steps::secs(d.0).0).sum();
            assert_eq!(live.busy + live.idle, at_screen);
            assert_eq!(last.at.played.0, at_screen);
        }
    }

    #[test]
    fn only_a_bot_that_trains_tracking_follows_a_trail() {
        const WILD: &str = r#"(
            pages: [(id: "wild", group: "gathering", layout: Cards, icon: "w", sort: 20,
                     hosts: ["tracking"])],
            skills: [(id: "tracking", kind: Passive, page: "wild", icon: "t")],
            items: [(id: "hide", stack: true, weight: "1kg", value: "0.40c", icon: "i")],
            actions: [(id: "boar", skill: "tracking", kind: Gather, time: "30s",
                       difficulty: "5", base_gain: "0.055", trail: (20, "hide", 1),
                       rarity: false)],
            text: {
                "page.wild": "Wild", "skill.tracking": "Tracking", "item.hide": "Hide",
                "item.hide.about": "A hide.", "action.boar": "Boar",
            },
        )"#;
        let files = [("tiny.ron", fixtures::TINY), ("wild.ron", WILD)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
        let tracking = content.skills.names.get("tracking").unwrap();
        let start = content.skills.get(tracking).start;
        let trained = |persona: &Persona| {
            let report = play(&content, persona, 3, &[DAY]);
            let hide = report.firsts.contains_key("got.hide");
            let last = &report.checkpoints[0];
            (last.skills[usize::from(tracking.0)] > start, hide)
        };
        let tracker = Persona::focused("tracking".to_owned(), tracking);
        assert_eq!(trained(&tracker), (true, true));
        for persona in [Persona::casual(), Persona::chain()] {
            assert_eq!(trained(&persona), (false, false), "{}", persona.name);
        }
    }

    #[test]
    fn a_focused_bot_trains_its_skill() {
        let content = fixtures::tiny();
        let persona = &personas(&content)[0];
        let report = play(&content, persona, 1, &[HOUR]);
        let Style::Focused(skill) = persona.style else {
            panic!("focused");
        };
        let points = report.checkpoints[0].skills[usize::from(skill.0)];
        assert!(points > content.skills.get(skill).start, "{points:?}");
        assert!(report.live.busy > report.live.idle * 4, "{report:?}");
        assert!(report.firsts.contains_key("whole"));
        // What the world started with is no news.
        assert!(report.news.iter().all(|(_, n)| n != "got.hatchet"));
    }

    #[test]
    fn a_bot_buys_what_a_dish_takes_and_cooks_it_to_learn_it() {
        let content = fixtures::with_kitchen();
        let report = play(&content, &Persona::casual(), 2, &[DAY]);
        let learned = |(_, n): &&(Beat, String)| n.starts_with("learned.");
        let learned = report.news.iter().filter(learned).count();
        assert!(learned >= 3, "{:?}", report.news);
        assert!(report.live.busy > report.live.idle);
        // Nights go by on something known, as they do with no kitchen.
        let tiny = play(&fixtures::tiny(), &Persona::casual(), 2, &[DAY]);
        let (busy, bare) = (report.away.busy, tiny.away.busy);
        assert!(busy >= bare * 99 / 100, "{busy} {bare}");
    }

    #[test]
    fn away_time_beyond_the_cap_moves_only_the_wall() {
        let content = fixtures::tiny();
        let cap = content.tuning.core.offline_cap;
        let persona = Persona {
            name: "gone".to_owned(),
            day: vec![(60, cap * 2)],
            style: Style::Chain,
            guide: Vec::new(),
        };
        let end = Steps::secs(60 + cap * 2);
        let report = play(&content, &persona, 3, &[end]);
        let away = report.away.busy + report.away.idle;
        assert_eq!(away, Steps::secs(cap).0);
        assert_eq!(report.checkpoints[0].at.wall, end);
        assert_eq!(report.checkpoints[0].at.played, Steps::secs(60));
    }

    #[test]
    fn a_persona_with_no_time_plays_nothing() {
        let persona = Persona {
            name: "none".to_owned(),
            day: vec![(0, 0)],
            style: Style::Casual,
            guide: Vec::new(),
        };
        let report = play(&fixtures::tiny(), &persona, 1, &[HOUR]);
        assert_eq!(report.checkpoints, []);
    }

    #[test]
    fn dullest_is_the_longest_gap_at_the_screen() {
        let beat = |wall, played| Beat {
            wall: Steps(wall),
            played: Steps(played),
        };
        let checkpoint = |at| Checkpoint {
            at,
            skills: Vec::new(),
            coins: Coins(0),
        };
        let report = Report {
            news: vec![
                (beat(10, 10), "a".to_owned()),
                // Away in between: long on the wall, short at the screen.
                (beat(500, 15), "b".to_owned()),
                (beat(530, 45), "c".to_owned()),
            ],
            checkpoints: vec![checkpoint(beat(100, 12)), checkpoint(beat(540, 55))],
            ..Report::default()
        };
        let first = report.dullest(0).unwrap();
        assert_eq!((first.played, first.until.as_str()), (Steps(10), "a"));
        let second = report.dullest(1).unwrap();
        assert_eq!(second.played, Steps(30));
        assert_eq!((second.after.as_str(), second.until.as_str()), ("b", "c"));
        assert_eq!(report.dullest(2), None);
    }

    #[test]
    fn quantiles_are_the_nearest_rank() {
        let of = |n: u32| (1..=n).collect::<Vec<_>>();
        let three = |v: &[u32]| [10, 50, 90].map(|q| quantile(v, q));
        assert_eq!(three(&of(10)), [Some(1), Some(5), Some(9)]);
        assert_eq!(three(&of(1)), [Some(1); 3]);
        assert_eq!(three(&[]), [None; 3]);
    }
}
