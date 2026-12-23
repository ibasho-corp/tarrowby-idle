//! The combat page (architecture §10.5, §13.9; `docs/design/combat.md`):
//! the areas to fight in, each with its creatures, and our own fight
//! panel: the character's wounds and weapon, the foe with its prefix and
//! wounds, both swings as bars, the wait for the next foe, the time left
//! while dead, the last kill's loot, and Flee.
//!
//! A click on an area engages any of its creatures; a click on a creature
//! under it engages that one (`FightCmd::Engage`); Flee stops the fight
//! (`FightCmd::Flee`). Every one is a hit the painter records
//! (`CREATURE`, `BUTTON`). The slice fights in Normal mode only; modes,
//! equipment and auto-heal come with ticket T24.
//!
//! The world keeps no history of a fight, so the shell hands each frame's
//! events to [`note`], which keeps in [`LootLine`] the last kill's drops,
//! all the fight's, and its latest blows. Every number of a side (how
//! often it hits, how hard) is the rules' own [`swing::Swing`], and
//! [`threat`] weighs the two sides' into a word on each creature.

use std::collections::VecDeque;

use rules::combat::swing::{self, Swing};
use rules::combat::{self, CombatEvent, FightCmd, Foe};
use rules::content::kinds::action::Req;
use rules::content::kinds::page::PageLayout;
use rules::ids::{AreaId, CreatureId, InstanceId, ItemId, PrefixId};
use rules::state::Activity;
use rules::units::{Chance, Ql, Wounds, apply_mults};
use rules::{Command, Event, Refusal, Sim};
use serde::Serialize;
use shuyi::core::timer::Countdown;
use shuyi::ui::input::PointerInput;

use super::BarView;
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, PageRef};
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// The `BUTTON` item of Flee.
pub const FLEE: u32 = 0;
/// The `BUTTON` item of the character's picture: its Gear page.
pub const GEAR: u32 = 1;

/// The `CREATURE` item of area row `row`, slot `slot`: 0 for the area
/// (any of its creatures), `n` for its `n`th creature (at most 255).
pub fn target(row: usize, slot: usize) -> u32 {
    let row = u32::try_from(row).unwrap_or(u32::MAX >> 8);
    let slot = u32::try_from(slot.min(0xff)).unwrap_or(0xff);
    (row << 8) | slot
}

/// The area row and slot of a `CREATURE` item ([`target`]).
pub fn untarget(item: u32) -> (usize, usize) {
    let part = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
    (part(item >> 8), part(item & 0xff))
}

/// How a creature measures up to the character: the wounds a kill of it is
/// expected to cost, against the wounds at which the character flees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Threat {
    /// Under a tenth of them.
    Easy,
    /// Under a third.
    Fair,
    /// Under all of them.
    Hard,
    /// All of them or more: the character flees before it falls.
    Deadly,
}

impl Threat {
    /// The threat of a kill costing `percent` of the flee line.
    const fn of(percent: u64) -> Threat {
        match percent {
            0..10 => Threat::Easy,
            10..35 => Threat::Fair,
            35..100 => Threat::Hard,
            _ => Threat::Deadly,
        }
    }

    /// Its word's text key.
    // check-text: not player text, text keys
    const fn key(self) -> &'static str {
        match self {
            Threat::Easy => "combat.threat.easy",
            Threat::Fair => "combat.threat.fair",
            Threat::Hard => "combat.threat.hard",
            Threat::Deadly => "combat.threat.deadly",
        }
    }
}

/// A creature's threat and its word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ThreatView {
    /// The threat.
    pub level: Threat,
    /// Its word.
    pub word: String,
}

/// A number of a side of the fight and what it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FactView {
    /// What it is.
    pub label: String,
    /// It.
    pub value: String,
}

/// A creature of an area.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FoeRow {
    /// Its id.
    pub id: String,
    /// Its dense id in the content, for the command.
    pub creature: u16,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// How often it comes, as a share of the area's (`45%`).
    pub share: String,
    /// What it leaves, in words (`Leaves Raw meat, Bone`).
    pub drops: String,
    /// How it measures up; none with no weapon to measure by.
    pub threat: Option<ThreatView>,
    /// The fight is for this creature alone.
    pub active: bool,
}

/// An area to fight in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AreaRow {
    /// Its id.
    pub id: String,
    /// Its dense id in the content, for the command.
    pub area: u16,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Why it can't be entered yet, if it can't.
    pub locked: Option<String>,
    /// The fight is in it.
    pub active: bool,
    /// The fight is in it, for any of its creatures.
    pub any: bool,
    /// Its creatures.
    pub foes: Vec<FoeRow>,
}

/// The weapon swung, or the shield held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WeaponView {
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its quality, as text.
    pub ql: String,
    /// Its quality's band ([`ql_band`]).
    pub band: u8,
}

/// The character's side of the panel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct YouView {
    /// Its heading.
    pub title: String,
    /// The wounds, in ten-thousandths of a point.
    pub wounds: u32,
    /// The wounds that kill.
    pub of: u32,
    /// The wounds at which the character flees.
    pub flee_at: u32,
    /// The wounds as text.
    pub wounds_text: String,
    /// The weapon swung, if there is one.
    pub weapon: Option<WeaponView>,
    /// Why there is none.
    pub no_weapon: String,
    /// The shield it blocks with, if there is one.
    pub shield: Option<WeaponView>,
    /// Its picture's id, by what it holds ([`figure`]).
    pub figure: String,
    /// The Gear page, once it shows: a click on the picture goes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gear: Option<String>,
    /// How often it hits the foe standing and how hard, its swing's
    /// length, how often it blocks, and the wounds it flees at.
    pub facts: Vec<FactView>,
    /// The character's swing, while a foe stands.
    pub swing: Option<BarView>,
}

/// The foe standing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FoeView {
    /// Its creature's id.
    pub id: String,
    /// Its prefix's id, if it came with one.
    pub prefix: Option<String>,
    /// The prefix's word.
    pub prefix_word: Option<String>,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its wounds, in ten-thousandths of a point.
    pub wounds: u32,
    /// The wounds that kill it.
    pub of: u32,
    /// Its wounds as text.
    pub wounds_text: String,
    /// Its swing.
    pub swing: BarView,
    /// How its creature measures up.
    pub threat: Option<ThreatView>,
    /// How often it hits the character and how hard, and its swing's
    /// length.
    pub facts: Vec<FactView>,
}

/// The foe that fell last, while the next one comes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FallenView {
    /// Its creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
}

/// The fight, while there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FightView {
    /// The area's name.
    pub area: String,
    /// The foe standing.
    pub foe: Option<FoeView>,
    /// The foe that fell last, while none stands.
    pub fallen: Option<FallenView>,
    /// The wait for the next foe, while none stands.
    pub next: Option<BarView>,
    /// The wait's words.
    pub next_text: String,
}

/// One of the fight's latest blows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BlowView {
    /// The character's, not the foe's.
    pub mine: bool,
    /// It hit.
    pub hit: bool,
    /// It hit hard.
    pub crit: bool,
    /// The wounds it dealt, in ten-thousandths of a point.
    pub wounds: u32,
    /// Its short words, over who it was swung at (`4.18`, `miss`).
    pub mark: String,
    /// What happened, in a sentence.
    pub words: String,
    /// The ticks since.
    pub age: u32,
}

/// An item the fight brought in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SpoilView {
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// How many, over the whole fight.
    pub count: String,
    /// How many the last kill added (`+2`), if it did.
    pub gained: Option<String>,
    /// The ticks since it last grew.
    pub age: u32,
}

/// What the fight brought in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SpoilsView {
    /// Its heading.
    pub title: String,
    /// Everything since the fight began, in the order it first came.
    pub items: Vec<SpoilView>,
    /// Nothing has yet: what will be here.
    pub empty: String,
}

/// The combat page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CombatView {
    /// The areas' heading.
    pub areas_title: String,
    /// The areas, in the content's order.
    pub areas: Vec<AreaRow>,
    /// What a click on an area fights: any of its creatures.
    pub any: String,
    /// What the creatures' shares are.
    pub share_label: String,
    /// How a fight goes, a line each with its icon: shown until the first.
    pub tips: Vec<(IconRef, String)>,
    /// What the wounds' bars measure.
    pub wounds_label: String,
    /// What the swings' bars measure.
    pub swing_label: String,
    /// What a fallen foe is.
    pub slain: String,
    /// The character.
    pub you: YouView,
    /// The fight.
    pub fight: Option<FightView>,
    /// While dead: the time until the character is back.
    pub dead: Option<BarView>,
    /// Dead's words.
    pub dead_text: String,
    /// Whether a fight can begin: not dead, armed, and not too wounded.
    pub able: bool,
    /// While too wounded to fight: the time until the wounds have healed
    /// enough.
    pub healing: Option<BarView>,
    /// Its words, and how it comes about.
    pub healing_text: [String; 2],
    /// Nothing is fought: what to do.
    pub idle: String,
    /// Flee: pressable while fighting.
    pub flee: ButtonView,
    /// The last kill's loot, as text.
    pub loot: Option<String>,
    /// What the whole fight brought in.
    pub spoils: SpoilsView,
    /// The latest blows, newest first.
    pub blows: Vec<BlowView>,
    /// The blows' heading.
    pub blows_title: String,
    /// The kills so far, as text.
    pub kills: String,
}

/// The blows [`LootLine`] keeps.
pub const BLOWS: usize = 8;

/// A blow, as [`LootLine`] keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    /// The character's, not the foe's.
    pub mine: bool,
    /// What it did.
    pub blow: swing::Blow,
    /// The world's time when it was seen, in steps.
    pub at: u64,
}

/// An item of the fight's spoils, as [`LootLine`] keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spoil {
    /// The item.
    pub item: ItemId,
    /// How many, over the fight.
    pub count: u64,
    /// How many its last kill added.
    pub gained: u64,
    /// When that was, in steps.
    pub at: u64,
}

/// What the page remembers of the fight, kept by the shell from the
/// events: the last kill and what it dropped, everything dropped since the
/// fight began, and the latest blows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootLine {
    /// The creature killed.
    pub creature: Option<CreatureId>,
    /// Its prefix.
    pub prefix: Option<PrefixId>,
    /// What came into the bank: the item, how many and their quality.
    pub items: Vec<(ItemId, u64, Ql)>,
    /// Everything since the fight began, in the order it first came.
    pub spoils: Vec<Spoil>,
    /// The latest blows, newest first, [`BLOWS`] at most.
    pub blows: VecDeque<Blow>,
    /// Drops after the kill are still coming.
    open: bool,
    /// The fight is over: the next foe begins another.
    over: bool,
}

impl LootLine {
    /// Adds a drop of the last kill, seen at `now`.
    fn drop(&mut self, item: ItemId, count: u64, ql: Ql, now: u64) {
        // Two stacks of one item in one kill are one gain.
        let again = self.items.iter().any(|&(i, ..)| i == item);
        self.items.push((item, count, ql));
        match self.spoils.iter_mut().find(|s| s.item == item) {
            Some(s) => {
                s.count = s.count.saturating_add(count);
                s.gained = if again {
                    s.gained.saturating_add(count)
                } else {
                    count
                };
                s.at = now;
            }
            None => self.spoils.push(Spoil {
                item,
                count,
                gained: count,
                at: now,
            }),
        }
    }

    /// Adds a blow seen at `now`.
    fn blow(&mut self, mine: bool, blow: swing::Blow, now: u64) {
        self.blows.truncate(BLOWS - 1);
        self.blows.push_front(Blow {
            mine,
            blow,
            at: now,
        });
    }
}

/// Notes `events` in `line`: a kill starts a new line, the drops right
/// after it join it, and anything else in a fight closes it. A kill's
/// drops come in the same `events` as the kill, so the end of them closes
/// it too: what is bought or gathered later never reads as loot. The first
/// foe after a fight ended starts the spoils and the blows afresh.
pub fn note(line: &mut LootLine, sim: &Sim, events: &[Event]) {
    let now = sim.world.now.0;
    for event in events {
        match event {
            Event::Combat(CombatEvent::Killed { creature, prefix }) => {
                line.creature = Some(*creature);
                line.prefix = *prefix;
                line.items.clear();
                line.open = true;
            }
            Event::Got { key, count, ql } if line.open => line.drop(key.item, *count, *ql, now),
            Event::Made { item, ql, .. } if line.open => {
                if sim.content.items.get(*item).stack {
                    continue;
                }
                line.drop(*item, 1, *ql, now);
            }
            Event::Combat(other) => {
                line.open = false;
                match *other {
                    CombatEvent::Swung { hit, crit, damage } => {
                        let blow = swing::Blow {
                            hit,
                            crit,
                            blocked: false,
                            damage,
                        };
                        line.blow(true, blow, now);
                    }
                    CombatEvent::Struck {
                        hit,
                        crit,
                        blocked,
                        damage,
                    } => {
                        let blow = swing::Blow {
                            hit,
                            crit,
                            blocked,
                            damage,
                        };
                        line.blow(false, blow, now);
                    }
                    CombatEvent::Spawned { .. } if line.over => *line = LootLine::default(),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    line.open = false;
    line.over |= fight_of(&sim.world.activity).is_none();
}

/// The name of creature `creature`.
fn foe_name(sim: &Sim, creature: CreatureId, text: &Text<'_>) -> String {
    let id = &sim.content.creatures.get(creature).id;
    text.get(&format!("creature.{id}"))
}

/// The word of prefix `prefix`, if there is one.
fn prefix_word(sim: &Sim, prefix: Option<PrefixId>, text: &Text<'_>) -> Option<String> {
    let id = &sim.content.prefixes.get(prefix?).id;
    Some(text.get(&format!("prefix.{id}")))
}

/// Why `req` isn't met, as text.
pub fn req_text(sim: &Sim, req: &Req, text: &Text<'_>, fmt: &Fmt) -> String {
    let content = &sim.content;
    let ctx = text.ctx();
    match req {
        Req::Skill(skill, level) => {
            let name = text.get(&format!("skill.{}", content.skills.get(*skill).id));
            let level = fmt.skill_parts(i64::from(level.0)).0;
            ctx.text_with("locked.skill", &[("skill", &name), ("level", &level)])
        }
        Req::Item(item) => {
            let name = super::item_in_line(content, *item, text);
            ctx.text_with("locked.item", &[("item", &name)])
        }
        Req::Station(_) | Req::Track(..) | Req::Upgrade(_) => text.get("locked.other"),
    }
}

/// The words of a refused `Engage`.
fn refusal_text(sim: &Sim, refusal: &Refusal, text: &Text<'_>, fmt: &Fmt) -> String {
    match refusal {
        Refusal::Locked(req) => req_text(sim, req, text, fmt),
        Refusal::Rule(key) => text.get(key),
        _ => text.get("locked.other"),
    }
}

/// The fight `activity` is, if it is one.
fn fight_of(activity: &Activity) -> Option<&combat::Fight> {
    match activity {
        Activity::Fighting(fight) => Some(fight),
        _ => None,
    }
}

/// Wounds of `of` as text (`12.50 / 100.00`).
fn wounds_text(wounds: Wounds, of: Wounds, text: &Text<'_>, fmt: &Fmt) -> String {
    text.ctx().text_with(
        "combat.wounds",
        &[("wounds", &fmt.ql(wounds.0)), ("of", &fmt.ql(of.0))],
    )
}

/// The least and most wounds a hit of `swing` deals, crits aside.
fn damage(swing: &Swing) -> (u64, u64) {
    let of = |ql: Ql| apply_mults(u64::from(ql.0), &swing.mults);
    (of(swing.damage.0), of(swing.damage.1))
}

/// How `creature` with `prefix` measures up to the character as it is now: the
/// wounds it is expected to deal while it is being killed, against the
/// flee line. None with no weapon.
fn threat(sim: &Sim, creature: CreatureId, prefix: Option<PrefixId>) -> Option<Threat> {
    let (content, world) = (&sim.content, &sim.world);
    let foe = Foe {
        creature,
        prefix,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let (mine, ..) = swing::character(content, world, &foe)?;
    let its = swing::foe(content, world, &foe);
    // What a swing is expected to deal; per step once divided by `steps`.
    let dealt = |s: &Swing| {
        let (least, most) = damage(s);
        let through = Chance::ONE.0.saturating_sub(s.block.0);
        let hits = u64::from(s.hit.0) * u64::from(through) / u64::from(Chance::ONE.0);
        u128::from(hits) * u128::from(least + most)
    };
    let health = u128::from(content.creatures.get(creature).wounds_max.0);
    let line = u128::from(content.tuning.combat.flee_at.0);
    let cost = health * dealt(&its) * u128::from(mine.steps) * 100;
    let by = (dealt(&mine) * u128::from(its.steps) * line).max(1);
    Some(Threat::of(u64::try_from(cost / by).unwrap_or(u64::MAX)))
}

/// The threat of `creature` with `prefix`, and its word.
fn threat_view(
    sim: &Sim,
    creature: CreatureId,
    prefix: Option<PrefixId>,
    text: &Text<'_>,
) -> Option<ThreatView> {
    let level = threat(sim, creature, prefix)?;
    let word = text.get(level.key());
    Some(ThreatView { level, word })
}

/// The fact labelled by the text key `key`.
fn fact(key: &str, value: String, text: &Text<'_>) -> FactView {
    FactView {
        label: text.get(key),
        value,
    }
}

/// The wounds from `least` to `most`, in words.
pub fn range((least, most): (u64, u64), text: &Text<'_>, fmt: &Fmt) -> String {
    // To a tenth: a range is read at a glance.
    let tenth = |n: u64| {
        let mut text = fmt.ql(u32::try_from(n).unwrap_or(u32::MAX));
        text.pop();
        text
    };
    let (least, most) = (tenth(least), tenth(most));
    text.ctx()
        .text_with("combat.range", &[("least", &least), ("most", &most)])
}

/// How often `swing` hits, how hard, and how long it takes.
fn swing_facts(swing: &Swing, text: &Text<'_>, fmt: &Fmt) -> Vec<FactView> {
    let range = range(damage(swing), text, fmt);
    vec![
        fact("combat.fact.hits", fmt.chance(swing.hit.0), text),
        fact("combat.fact.deals", range, text),
        fact(
            "combat.fact.speed",
            fmt.duration_steps(u64::from(swing.steps)),
            text,
        ),
    ]
}

/// The areas of `sim`'s content, the one fought in marked.
fn areas(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AreaRow> {
    let content = &sim.content;
    let fight = fight_of(&sim.world.activity);
    content
        .areas
        .iter()
        .map(|(id, def)| {
            let in_area = fight.filter(|f| f.area == id);
            let weight: u64 = def.foes.iter().map(|&(_, w)| u64::from(w)).sum();
            let foes = def
                .foes
                .iter()
                .filter(|&&(_, w)| w > 0)
                .map(|&(c, w)| {
                    let creature = content.creatures.get(c);
                    FoeRow {
                        id: creature.id.clone(),
                        creature: c.0,
                        name: foe_name(sim, c, text),
                        icon: IconRef::new(creature.icon.clone()),
                        share: share_text(w, weight, fmt),
                        drops: drops_text(sim, c, text),
                        threat: threat_view(sim, c, None, text),
                        active: in_area.is_some_and(|f| f.pick == Some(c)),
                    }
                })
                .collect();
            AreaRow {
                id: def.id.clone(),
                area: id.0,
                name: text.get(&format!("area.{}", def.id)),
                icon: IconRef::new(def.icon.clone()),
                locked: sim
                    .first_unmet(&def.requires)
                    .map(|req| req_text(sim, req, text, fmt)),
                active: in_area.is_some(),
                any: in_area.is_some_and(|f| f.pick.is_none()),
                foes,
            }
        })
        .collect()
}

/// What `creature` may leave, in words: what it always does first.
fn drops_text(sim: &Sim, creature: CreatureId, text: &Text<'_>) -> String {
    let content = &sim.content;
    let loot = content.loot.get(content.creatures.get(creature).loot);
    let mut items: Vec<ItemId> = Vec::new();
    for row in loot.always.iter().chain(&loot.entries) {
        if !items.contains(&row.item) {
            items.push(row.item);
        }
    }
    let names: Vec<String> = items
        .iter()
        .map(|&i| {
            text.get(&format!("item.{}", content.items.get(i).id))
                .to_lowercase()
        })
        .collect();
    let names = names.join(&text.get("combat.drop_sep"));
    text.ctx().text_with("combat.leaves", &[("drops", &names)])
}

/// How a fight goes, for who has fought none: the icon and the words of
/// each line.
// check-text: not player text, icon ids and text keys
fn tips(text: &Text<'_>) -> Vec<(IconRef, String)> {
    [
        ("skill.fighting", "combat.tip.swings"),
        ("char.endurance", "combat.tip.flees"),
        ("item.pelt", "combat.tip.spoils"),
    ]
    .map(|(icon, key)| (IconRef::new(icon.to_owned()), text.get(key)))
    .into()
}

/// The weapon the character of `sim` swings.
pub fn weapon_view(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<WeaponView> {
    let held = combat::weapon(&sim.content, &sim.world)?;
    in_hand(sim, held, text, fmt)
}

/// The shield the character of `sim` blocks with.
pub fn shield_view(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<WeaponView> {
    let held = combat::shield(&sim.content, &sim.world)?;
    in_hand(sim, held, text, fmt)
}

/// The id of the picture of the character of `sim`: `you`, then the group
/// of its weapon's skill, then whether it holds a shield
/// (`you.swords.shield`). The skin shows an empty hand for what it has no
/// picture of.
// check-text: not player text, a portrait's id
pub fn figure(sim: &Sim) -> String {
    let content = &sim.content;
    let mut id = "you".to_owned();
    let weapon = combat::weapon(content, &sim.world).and_then(|(id, _)| {
        let item = sim.world.bank.instances.get(&id)?.item;
        let weapon = content.items.get(item).equip.as_ref()?.weapon.as_ref()?;
        Some(rules::gear::group(content, weapon.skill))
    });
    if let Some(group) = weapon {
        id = format!("{id}.{}", content.skills.get(group).id);
    }
    if combat::shield(content, &sim.world).is_some() {
        id += ".shield";
    }
    id
}

/// The owned `instance` of quality `ql`, in a hand.
fn in_hand(
    sim: &Sim,
    (instance, ql): (InstanceId, Ql),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<WeaponView> {
    let instance = sim.world.bank.instances.get(&instance)?;
    let item = sim.content.items.get(instance.item);
    Some(WeaponView {
        name: text.get(&format!("item.{}", item.id)),
        icon: IconRef::new(item.icon.clone()),
        ql: fmt.ql(ql.0),
        band: ql_band(ql.0),
    })
}

/// The id of the page of what the character wears, once it shows.
fn gear_page(sim: &Sim) -> Option<String> {
    let mut pages = sim.content.pages.iter();
    let (_, page) = pages.find(|(_, p)| p.layout == PageLayout::Gear)?;
    crate::view::sidebar::visible(sim, page).then(|| page.id.clone())
}

/// The character's side of `sim`'s fight.
fn you(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> YouView {
    let content = &sim.content;
    let world = &sim.world;
    let standing = fight_of(&world.activity).filter(|f| f.foe.is_some());
    let swing = standing.and_then(|f| swing::character(content, world, f.foe.as_ref()?));
    let mut facts = if let Some((swing, ..)) = &swing {
        swing_facts(swing, text, fmt)
    } else {
        // How often it hits depends on the foe; how hard and how fast it
        // swings are read against the first there is.
        let first = content.creatures.iter().next().map(|(creature, _)| Foe {
            creature,
            prefix: None,
            wounds: Wounds::ZERO,
            swing: Countdown::new(1),
        });
        let swing = first.and_then(|foe| swing::character(content, world, &foe));
        let mut known = swing.map_or_else(Vec::new, |(s, ..)| swing_facts(&s, text, fmt));
        known.drain(..known.len().min(1));
        known
    };
    if let Some((_, chance)) = swing::block(content, world) {
        facts.push(fact("combat.fact.blocks", fmt.chance(chance.0), text));
    }
    let foe = standing.and_then(|f| f.foe.as_ref());
    let taken = foe.map(|f| content.creatures.get(f.creature).kind);
    let taken = taken.map(|kind| rules::gear::armour(content, world, kind));
    if let Some(taken) = taken.filter(|t| t.0 > 0) {
        let by = super::gear_facts::percent(taken.0.into(), fmt);
        facts.push(fact("combat.fact.armour", by, text));
    } else {
        // There is room for one of the two; the wounds' bar marks this one.
        let flee_at = fmt.ql(content.tuning.combat.flee_at.0);
        facts.push(fact("combat.fact.flees", flee_at, text));
    }
    YouView {
        title: text.get("combat.you"),
        wounds: world.body.wounds.0,
        of: Ql::MAX.0,
        flee_at: content.tuning.combat.flee_at.0,
        wounds_text: wounds_text(world.body.wounds.into(), Ql::MAX.into(), text, fmt),
        weapon: weapon_view(sim, text, fmt),
        no_weapon: text.get(combat::REFUSED_NO_WEAPON),
        shield: shield_view(sim, text, fmt),
        figure: figure(sim),
        gear: gear_page(sim),
        facts,
        swing: standing.map(|f| BarView::of(f.swing, fmt)),
    }
}

/// The panel of `fight` in `sim`'s world, `line` what is remembered of it.
fn fight_view(
    sim: &Sim,
    fight: &combat::Fight,
    line: &LootLine,
    text: &Text<'_>,
    fmt: &Fmt,
) -> FightView {
    let content = &sim.content;
    let fallen = || {
        let creature = line.creature?;
        let def = content.creatures.get(creature);
        Some(FallenView {
            id: def.id.clone(),
            name: foe_name(sim, creature, text),
            icon: IconRef::new(def.icon.clone()),
        })
    };
    FightView {
        area: text.get(&format!("area.{}", content.areas.get(fight.area).id)),
        foe: fight.foe.as_ref().map(|foe| {
            let def = content.creatures.get(foe.creature);
            FoeView {
                id: def.id.clone(),
                prefix: foe.prefix.map(|p| content.prefixes.get(p).id.clone()),
                prefix_word: prefix_word(sim, foe.prefix, text),
                name: foe_name(sim, foe.creature, text),
                icon: IconRef::new(def.icon.clone()),
                wounds: foe.wounds.0,
                of: def.wounds_max.0,
                wounds_text: wounds_text(foe.wounds, def.wounds_max, text, fmt),
                swing: BarView::of(foe.swing, fmt),
                threat: threat_view(sim, foe.creature, foe.prefix, text),
                facts: swing_facts(&swing::foe(content, &sim.world, foe), text, fmt),
            }
        }),
        fallen: fight.foe.is_none().then(fallen).flatten(),
        next: fight.foe.is_none().then(|| BarView::of(fight.between, fmt)),
        next_text: text.get(if fight.resting {
            "combat.resting"
        } else {
            "combat.next"
        }),
    }
}

/// The ticks from `at` to `now`.
fn age(now: u64, at: u64) -> u32 {
    u32::try_from(now.saturating_sub(at)).unwrap_or(u32::MAX)
}

/// The latest blows of `line`, in words.
fn blows(sim: &Sim, line: &LootLine, text: &Text<'_>, fmt: &Fmt) -> Vec<BlowView> {
    let now = sim.world.now.0;
    let view = |b: &Blow| {
        let swing::Blow {
            hit,
            crit,
            blocked,
            damage,
        } = b.blow;
        // check-text: not player text, text keys
        let key = match (b.mine, hit, crit) {
            _ if blocked => "combat.blow.blocked",
            (true, true, false) => "combat.blow.hit",
            (true, true, true) => "combat.blow.crit",
            (true, false, _) => "combat.blow.missed",
            (false, true, false) => "combat.blow.struck",
            (false, true, true) => "combat.blow.struck_hard",
            (false, false, _) => "combat.blow.dodged",
        };
        let wounds = fmt.ql(damage.0);
        BlowView {
            mine: b.mine,
            hit,
            crit,
            wounds: damage.0,
            words: text.ctx().text_with(key, &[("wounds", &wounds)]),
            mark: match (hit, blocked) {
                (true, _) => wounds,
                (false, true) => text.get("combat.block"),
                (false, false) => text.get("combat.miss"),
            },
            age: age(now, b.at),
        }
    };
    line.blows.iter().map(view).collect()
}

/// What the fight of `line` brought in.
fn spoils(sim: &Sim, line: &LootLine, text: &Text<'_>, fmt: &Fmt) -> SpoilsView {
    let now = sim.world.now.0;
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let last = |item: ItemId| line.items.iter().any(|&(i, ..)| i == item);
    let view = |s: &Spoil| {
        let item = sim.content.items.get(s.item);
        SpoilView {
            name: text.get(&format!("item.{}", item.id)),
            icon: IconRef::new(item.icon.clone()),
            count: count(s.count),
            gained: last(s.item).then(|| {
                let more = count(s.gained);
                text.ctx().text_with("combat.gained", &[("count", &more)])
            }),
            age: age(now, s.at),
        }
    };
    SpoilsView {
        title: text.get("combat.spoils"),
        items: line.spoils.iter().map(view).collect(),
        empty: text.get("combat.spoils_empty"),
    }
}

/// The combat page of `sim`'s world, what is remembered of the fight `loot`.
pub fn build(sim: &Sim, loot: &LootLine, text: &Text<'_>, fmt: &Fmt) -> CombatView {
    let content = &sim.content;
    let world = &sim.world;
    let fight = fight_of(&world.activity);
    let dead = match &world.activity {
        Activity::Dead { timer, .. } => Some(BarView::of(*timer, fmt)),
        _ => None,
    };
    let idle = match content.areas.iter().next() {
        Some((area, _)) if fight.is_none() && dead.is_none() => {
            match combat::engageable(sim, area, None) {
                Ok(()) => text.get("combat.idle"),
                Err(why) => refusal_text(sim, &why, text, fmt),
            }
        }
        _ => text.get("combat.idle"),
    };
    CombatView {
        areas_title: text.get("combat.areas"),
        areas: areas(sim, text, fmt),
        any: text.get("combat.any"),
        share_label: text.get("combat.share"),
        tips: if fight.is_none() && loot.blows.is_empty() && loot.creature.is_none() {
            tips(text)
        } else {
            Vec::new()
        },
        wounds_label: text.get("combat.wounds_label"),
        swing_label: text.get("combat.swing_label"),
        slain: text.get("combat.slain"),
        you: you(sim, text, fmt),
        fight: fight.map(|f| fight_view(sim, f, loot, text, fmt)),
        dead,
        dead_text: text.get(match &world.activity {
            Activity::Dead { fight: Some(_), .. } => "combat.dead",
            _ => "combat.dead_home",
        }),
        able: fight.is_some()
            || content
                .areas
                .iter()
                .next()
                .is_some_and(|(area, _)| combat::engageable(sim, area, None).is_ok()),
        healing: healing(sim, fmt).filter(|_| fight.is_none()),
        healing_text: [text.get("combat.healing"), text.get("combat.healing_how")],
        idle,
        flee: ButtonView {
            label: text.get("combat.flee"),
            enabled: fight.is_some(),
            lit: false,
        },
        loot: loot_text(sim, loot, text),
        spoils: spoils(sim, loot, text, fmt),
        blows: blows(sim, loot, text, fmt),
        blows_title: text.get("combat.blows"),
        kills: text
            .ctx()
            .text_with("combat.kills", &[("kills", &world.stats.kills)]),
    }
}

/// The time until natural healing brings the wounds under the flee line,
/// while they are over it.
fn healing(sim: &Sim, fmt: &Fmt) -> Option<BarView> {
    let (body, tuning) = (&sim.world.body, &sim.content.tuning);
    let (line, by) = (tuning.combat.flee_at.0, tuning.body.heal_by.0.max(1));
    let over = body.wounds.0.checked_sub(line)?;
    // Under the line, not on it.
    let heals = over / by + 1;
    let whole = rules::body::heal_every(&sim.content, &sim.world);
    let left = body
        .heal
        .remaining()
        .saturating_add((heals - 1).saturating_mul(whole));
    let most = (Ql::MAX.0.saturating_sub(line) / by + 1).saturating_mul(whole);
    let of = most.max(left);
    Some(BarView {
        done: of - left,
        total: of,
        left: fmt.duration_steps(u64::from(left)),
    })
}

/// `weight` of `of` in whole percent, and its sign.
fn share_text(weight: u32, of: u64, fmt: &Fmt) -> String {
    // At least ten percent's words: whole ones alone.
    let ppb = share_ppb(weight, of);
    let whole = (ppb + 5_000_000) / 10_000_000;
    let sign = fmt.chance(0);
    format!("{whole}{}", sign.trim_start_matches('0'))
}

/// `weight` of `of` in parts per billion.
fn share_ppb(weight: u32, of: u64) -> u32 {
    if of == 0 {
        return 0;
    }
    u32::try_from(u64::from(weight) * 1_000_000_000 / of).unwrap_or(u32::MAX)
}

/// The loot line's words: each drop of the last kill (`3x Bone`),
/// or that it dropped nothing.
fn loot_text(sim: &Sim, loot: &LootLine, text: &Text<'_>) -> Option<String> {
    loot.creature?;
    let ctx = text.ctx();
    let drops = if loot.items.is_empty() {
        text.get("combat.loot_nothing")
    } else {
        loot.items
            .iter()
            .map(|&(item, count, _)| {
                let name = text.get(&format!("item.{}", sim.content.items.get(item).id));
                ctx.text_with("combat.drop", &[("count", &count), ("item", &name)])
            })
            .collect::<Vec<_>>()
            .join(&text.get("combat.drop_sep"))
    };
    Some(ctx.text_with("combat.loot", &[("drops", &drops)]))
}

/// What a click on the combat page asks for: engage an area or one of its
/// creatures, or flee.
pub fn input(view: &CombatView, pointer: &PointerInput) -> Vec<Intent> {
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    if hit.widget == widget::BUTTON && hit.item == FLEE && view.flee.enabled {
        return vec![Intent::Run(Command::Fight(FightCmd::Flee))];
    }
    if hit.widget == widget::BUTTON && hit.item == GEAR {
        let page = view.you.gear.clone();
        return page
            .map(|id| Intent::Open(PageRef::Page(id)))
            .into_iter()
            .collect();
    }
    if hit.widget != widget::CREATURE {
        return Vec::new();
    }
    let (row, slot) = untarget(hit.item);
    let Some(area) = view.areas.get(row) else {
        return Vec::new();
    };
    let creature = match slot {
        0 => None,
        n => match area.foes.get(n - 1) {
            Some(foe) => Some(CreatureId(foe.creature)),
            None => return Vec::new(),
        },
    };
    vec![Intent::Run(Command::Fight(FightCmd::Engage {
        area: AreaId(area.area),
        creature,
    }))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_round_trips_its_row_and_slot() {
        for (row, slot) in [(0, 0), (0, 3), (7, 0), (2, 255)] {
            assert_eq!(untarget(target(row, slot)), (row, slot));
        }
    }

    #[test]
    fn a_threat_is_the_share_of_the_flee_line_a_kill_costs() {
        use Threat::{Deadly, Easy, Fair, Hard};
        let at = [0, 9, 10, 34, 35, 99, 100, u64::MAX].map(Threat::of);
        assert_eq!(at, [Easy, Easy, Fair, Fair, Hard, Hard, Deadly, Deadly]);
    }

    #[test]
    fn a_share_is_parts_per_billion() {
        assert_eq!(share_ppb(5, 11), 454_545_454);
        assert_eq!(share_ppb(1, 1), 1_000_000_000);
        assert_eq!(share_ppb(3, 0), 0);
    }
}
