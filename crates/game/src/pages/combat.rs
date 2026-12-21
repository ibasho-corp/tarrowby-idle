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
//! The world keeps no loot line, so the shell hands each frame's events
//! to [`note`], which keeps the last kill's drops in [`LootLine`].

use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::kinds::action::Req;
use rules::ids::{AreaId, CreatureId, ItemId, PrefixId};
use rules::state::Activity;
use rules::units::Ql;
use rules::{Command, Event, Refusal, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::BarView;
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// The `BUTTON` item of Flee.
pub const FLEE: u32 = 0;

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
    /// Its creatures.
    pub foes: Vec<FoeRow>,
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
    /// The weapon swung and its quality, or why there is none.
    pub weapon: String,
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
    /// Its name, with its prefix.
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
}

/// The fight, while there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FightView {
    /// The area's name.
    pub area: String,
    /// The foe standing.
    pub foe: Option<FoeView>,
    /// The wait for the next foe, while none stands.
    pub next: Option<BarView>,
    /// The wait's words.
    pub next_text: String,
    /// The character is catching breath, the fight held.
    pub resting: bool,
}

/// The combat page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CombatView {
    /// The areas' heading.
    pub areas_title: String,
    /// The areas, in the content's order.
    pub areas: Vec<AreaRow>,
    /// The character.
    pub you: YouView,
    /// The fight.
    pub fight: Option<FightView>,
    /// While dead: the time until the character is back.
    pub dead: Option<BarView>,
    /// Dead's words.
    pub dead_text: String,
    /// Nothing is fought: what to do.
    pub idle: String,
    /// Flee: pressable while fighting.
    pub flee: ButtonView,
    /// The last kill's loot, as text.
    pub loot: Option<String>,
    /// The kills so far, as text.
    pub kills: String,
}

/// The last kill and what it dropped, kept by the shell from the events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootLine {
    /// The creature killed.
    pub creature: Option<CreatureId>,
    /// Its prefix.
    pub prefix: Option<PrefixId>,
    /// What came into the bank: the item, how many and their quality.
    pub items: Vec<(ItemId, u64, Ql)>,
    /// Drops after the kill are still coming.
    open: bool,
}

/// Notes `events` in `line`: a kill starts a new line, the drops right
/// after it join it, and anything else in a fight closes it. A kill's
/// drops come in the same `events` as the kill, so the end of them closes
/// it too: what is bought or gathered later never reads as loot.
pub fn note(line: &mut LootLine, sim: &Sim, events: &[Event]) {
    for event in events {
        match event {
            Event::Combat(CombatEvent::Killed { creature, prefix }) => {
                *line = LootLine {
                    creature: Some(*creature),
                    prefix: *prefix,
                    items: Vec::new(),
                    open: true,
                };
            }
            Event::Got { key, count, ql } if line.open => line.items.push((key.item, *count, *ql)),
            Event::Made { item, ql, .. } if line.open => {
                if sim.content.items.get(*item).stack {
                    continue;
                }
                line.items.push((*item, 1, *ql));
            }
            Event::Combat(_) => line.open = false,
            _ => {}
        }
    }
    line.open = false;
}

/// The name of creature `creature` with `prefix`.
fn foe_name(sim: &Sim, creature: CreatureId, prefix: Option<PrefixId>, text: &Text<'_>) -> String {
    let content = &sim.content;
    let name = text.get(&format!("creature.{}", content.creatures.get(creature).id));
    match prefix {
        Some(p) => {
            let prefix = text.get(&format!("prefix.{}", content.prefixes.get(p).id));
            text.ctx().text_with(
                "combat.prefixed",
                &[("prefix", &prefix), ("creature", &name)],
            )
        }
        None => name,
    }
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
            let name = text.get(&format!("item.{}", content.items.get(*item).id));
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

/// The fight `activity` holds, through a rest.
fn fight_of(activity: &Activity) -> Option<(&combat::Fight, bool)> {
    match activity {
        Activity::Fighting(fight) => Some((fight, false)),
        Activity::Resting { then, .. } => fight_of(then).map(|(f, _)| (f, true)),
        _ => None,
    }
}

/// Wounds of `of` as text (`12.50 / 100.00`).
fn wounds_text(wounds: Ql, of: Ql, text: &Text<'_>, fmt: &Fmt) -> String {
    text.ctx().text_with(
        "combat.wounds",
        &[("wounds", &fmt.ql(wounds.0)), ("of", &fmt.ql(of.0))],
    )
}

/// The areas of `sim`'s content, the one fought in marked.
fn areas(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AreaRow> {
    let content = &sim.content;
    let fight = fight_of(&sim.world.activity).map(|(f, _)| f);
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
                        name: text.get(&format!("creature.{}", creature.id)),
                        icon: IconRef::new(creature.icon.clone()),
                        share: fmt.chance(share_ppb(w, weight)),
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
                foes,
            }
        })
        .collect()
}

/// The character's side of `sim`'s fight.
fn you(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> YouView {
    let content = &sim.content;
    let world = &sim.world;
    let weapon = match combat::weapon(content, world) {
        Some((instance, ql)) => {
            let item = world.bank.instances.get(&instance).map(|i| i.item);
            let name = item.map_or_else(String::new, |i| {
                text.get(&format!("item.{}", content.items.get(i).id))
            });
            text.ctx()
                .text_with("combat.weapon", &[("weapon", &name), ("ql", &fmt.ql(ql.0))])
        }
        None => text.get(combat::REFUSED_NO_WEAPON),
    };
    let standing = fight_of(&world.activity).filter(|(f, _)| f.foe.is_some());
    YouView {
        title: text.get("combat.you"),
        wounds: world.body.wounds.0,
        of: Ql::MAX.0,
        flee_at: content.tuning.combat.flee_at.0,
        wounds_text: wounds_text(world.body.wounds, Ql::MAX, text, fmt),
        weapon,
        swing: standing.map(|(f, _)| BarView::of(f.swing, fmt)),
    }
}

/// The panel of `fight` in `sim`'s world.
fn fight_view(
    sim: &Sim,
    fight: &combat::Fight,
    resting: bool,
    text: &Text<'_>,
    fmt: &Fmt,
) -> FightView {
    let content = &sim.content;
    FightView {
        area: text.get(&format!("area.{}", content.areas.get(fight.area).id)),
        foe: fight.foe.as_ref().map(|foe| {
            let def = content.creatures.get(foe.creature);
            FoeView {
                id: def.id.clone(),
                prefix: foe.prefix.map(|p| content.prefixes.get(p).id.clone()),
                name: foe_name(sim, foe.creature, foe.prefix, text),
                icon: IconRef::new(def.icon.clone()),
                wounds: foe.wounds.0,
                of: def.wounds_max.0,
                wounds_text: wounds_text(foe.wounds, def.wounds_max, text, fmt),
                swing: BarView::of(foe.swing, fmt),
            }
        }),
        next: fight.foe.is_none().then(|| BarView::of(fight.between, fmt)),
        next_text: text.get("combat.next"),
        resting,
    }
}

/// The combat page of `sim`'s world, the last kill's loot `loot`.
pub fn build(sim: &Sim, loot: &LootLine, text: &Text<'_>, fmt: &Fmt) -> CombatView {
    let content = &sim.content;
    let world = &sim.world;
    let fight = fight_of(&world.activity);
    let dead = match &world.activity {
        Activity::Dead { timer } => Some(BarView::of(*timer, fmt)),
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
        you: you(sim, text, fmt),
        fight: fight.map(|(f, resting)| fight_view(sim, f, resting, text, fmt)),
        dead,
        dead_text: text.get("combat.dead"),
        idle,
        flee: ButtonView {
            label: text.get("combat.flee"),
            enabled: fight.is_some(),
            focused: false,
        },
        loot: loot_text(sim, loot, text, fmt),
        kills: text
            .ctx()
            .text_with("combat.kills", &[("kills", &world.stats.kills)]),
    }
}

/// `weight` of `of` in parts per billion.
fn share_ppb(weight: u32, of: u64) -> u32 {
    if of == 0 {
        return 0;
    }
    u32::try_from(u64::from(weight) * 1_000_000_000 / of).unwrap_or(u32::MAX)
}

/// The loot line's words: the kill, then each drop (`3 × Bone QL 20.00`),
/// or that it dropped nothing.
fn loot_text(sim: &Sim, loot: &LootLine, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let creature = loot.creature?;
    let ctx = text.ctx();
    let foe = foe_name(sim, creature, loot.prefix, text);
    let drops = if loot.items.is_empty() {
        text.get("combat.loot_nothing")
    } else {
        loot.items
            .iter()
            .map(|&(item, count, ql)| {
                let name = text.get(&format!("item.{}", sim.content.items.get(item).id));
                ctx.text_with(
                    "combat.drop",
                    &[("count", &count), ("item", &name), ("ql", &fmt.ql(ql.0))],
                )
            })
            .collect::<Vec<_>>()
            .join(&text.get("combat.drop_sep"))
    };
    Some(ctx.text_with("combat.loot", &[("foe", &foe), ("drops", &drops)]))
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
    fn a_share_is_parts_per_billion() {
        assert_eq!(share_ppb(5, 11), 454_545_454);
        assert_eq!(share_ppb(1, 1), 1_000_000_000);
        assert_eq!(share_ppb(3, 0), 0);
    }
}
