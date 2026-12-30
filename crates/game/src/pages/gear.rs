//! The Gear page (ticket 0322): the character with a slot for each thing it
//! wears or holds, what is owned for the slot picked, best first, and what all
//! that is worn comes to. A click on a slot shows its things, one on a thing
//! puts it on, and *Take off* leaves the slot empty.

use rules::content::Content;
use rules::content::kinds::page::PageLayout;
use rules::gear::{self, GearCmd};
use rules::ids::{InstanceId, SlotId};
use rules::state::Instance;
use rules::{Command, Sim, bank_cmd, mods};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::combat::{FactView, figure};
use super::{gear_facts, item_name};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::intent::{Intent, PageRef, SelectRef};
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// The slots, as they stand beside the character: half on its left, the rest
/// on its right. One the content has nothing for isn't shown.
// check-text: not player text, slots' ids
pub const SLOTS: [&str; 12] = [
    "head",
    "torso",
    "arms",
    "hands",
    "legs",
    "feet",
    "neck",
    "ring",
    "ring_2",
    "charm",
    "main_hand",
    "off_hand",
];
/// How many of them stand on the left.
pub const LEFT: usize = 6;

/// The `BUTTON` item that takes off what the picked slot holds.
pub const TAKE_OFF: u32 = 0;

/// A slot beside the character.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SlotRow {
    /// It.
    #[serde(skip)]
    pub slot: Option<SlotId>,
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its place among [`SLOTS`].
    pub place: u8,
    /// The icon of what is in it, or of the empty slot.
    pub icon: IconRef,
    /// What is in it, its quality and its band.
    pub worn: Option<(String, String, u8)>,
    /// What is in it does nothing now: a shield beside a weapon for both
    /// hands.
    pub unused: bool,
    /// It is the one picked.
    pub picked: bool,
}

/// A thing owned for the slot picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct OptionRow {
    /// It.
    #[serde(skip)]
    pub instance: Option<InstanceId>,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// Its quality.
    pub ql: String,
    /// Its quality's band.
    pub band: u8,
    /// What it does, in a line.
    pub does: String,
    /// What would change if it took the place of what is worn.
    pub change: Option<String>,
    /// Where it is worn, if it is.
    pub worn: Option<String>,
}

/// The Gear page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct GearView {
    /// The character's picture.
    pub figure: String,
    /// The slots.
    pub slots: Vec<SlotRow>,
    /// The picked slot's name.
    pub title: String,
    /// Take off, pressable while something is in it.
    pub take_off: ButtonView,
    /// Something to know about the slot picked.
    pub note: Option<String>,
    /// What is owned for it, best first.
    pub options: Vec<OptionRow>,
    /// What it says when there is nothing.
    pub empty: String,
    /// What all of it comes to: a heading and its facts, three times: what
    /// blows lose, the sets, and the rest.
    pub sums: Vec<(String, Vec<FactView>)>,
    /// What stands there while nothing does anything yet.
    pub nothing: String,
}

/// The slot `ui` has picked on the page: its place among [`SLOTS`]; the
/// first there is until one is.
fn picked(content: &Content, ui: &UiState) -> usize {
    let there = |n: &usize| {
        SLOTS
            .get(*n)
            .is_some_and(|s| content.slots.get(s).is_some())
    };
    let asked = ui.selection.get(&ui.page).map(|&n| usize::from(n));
    let first = || (0..SLOTS.len()).find(there);
    asked.filter(there).or_else(first).unwrap_or(0)
}

/// How good `held` is for its slot, to list the best first.
fn score(sim: &Sim, held: &Instance) -> u64 {
    let content = &sim.content;
    let Some(equip) = &content.items.get(held.item).equip else {
        return 0;
    };
    if let (Some(weapon), Some((least, most))) =
        (&equip.weapon, gear_facts::deals(content, equip, held.ql))
    {
        return (least + most) * 1_000 / u64::from(weapon.swing.max(1));
    }
    if let Some(blocks) = gear_facts::blocks(sim, equip, held.ql) {
        return blocks.0.into();
    }
    if equip.armour.is_some() {
        let all = gear_facts::KINDS.iter();
        let all = all.map(|&(kind, _)| gear_facts::takes(content, equip, kind, held.ql));
        return u64::try_from(all.sum::<i64>()).unwrap_or(0);
    }
    bank_cmd::sale_value(content, held.item, held.ql, 1).0
}

/// What would change with `new` in the place of `old`: a weapon's wounds a
/// second, the most armour takes off, how often a shield blocks.
// check-text: not a data name, text keys
fn change(sim: &Sim, old: &Instance, new: &Instance, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let content = &sim.content;
    let equip = |i: &Instance| content.items.get(i.item).equip.as_ref();
    let (was, is) = (equip(old)?, equip(new)?);
    let a_second = |e: &rules::content::kinds::item::EquipDef, ql| {
        let (least, most) = gear_facts::deals(content, e, ql)?;
        let swing = u64::from(e.weapon.as_ref()?.swing.max(1));
        let per = (least + most) * 30 / swing;
        Some(fmt.ql(u32::try_from(per).unwrap_or(u32::MAX)))
    };
    let (label, from, to) = if is.weapon.is_some() {
        (
            text.get("gear.a_second"),
            a_second(was, old.ql)?,
            a_second(is, new.ql)?,
        )
    } else if let Some(blocks) = gear_facts::blocks(sim, is, new.ql) {
        let before = gear_facts::blocks(sim, was, old.ql)?;
        (
            text.get("combat.fact.blocks"),
            fmt.chance(before.0),
            fmt.chance(blocks.0),
        )
    } else {
        is.armour.as_ref()?;
        let takes = |e, kind, ql| gear_facts::takes(content, e, kind, ql);
        // By the kind of blow the new one is best against.
        let kinds = gear_facts::KINDS.iter();
        let &(kind, key) = kinds
            .rev()
            .max_by_key(|&&(kind, _)| takes(is, kind, new.ql))?;
        let of = |e, ql| gear_facts::percent(takes(e, kind, ql), fmt);
        (text.get(key), of(was, old.ql), of(is, new.ql))
    };
    if from == to {
        return None;
    }
    let words = [
        ("what", &label as _),
        ("from", &from as _),
        ("to", &to as _),
    ];
    Some(text.ctx().text_with("gear.change", &words))
}

/// Whether `slot` is one of the two hands. A bare one uses the best thing
/// owned for it, so nothing is ever taken off there: another thing is held.
fn is_hand(content: &Content, slot: SlotId) -> bool {
    [gear::MAIN_HAND, gear::OFF_HAND]
        .map(|s| content.slots.get(s))
        .contains(&Some(slot))
}

/// What is in `slot`: worn, or used by a hand that holds nothing.
fn inside(sim: &Sim, slot: SlotId) -> Option<InstanceId> {
    let (content, world) = (&sim.content, &sim.world);
    let used = || {
        let hand = if content.slots.get(gear::MAIN_HAND) == Some(slot) {
            gear::weapon(content, world)
        } else if content.slots.get(gear::OFF_HAND) == Some(slot) {
            gear::shield(content, world)
        } else {
            None
        };
        hand.map(|(id, _)| id)
    };
    world.equipped.get(&slot).copied().or_else(used)
}

/// The Gear page and the place among [`SLOTS`] of the slot `id` is in use in, if
/// it is worn or held.
pub fn slot_of(sim: &Sim, id: InstanceId) -> Option<(PageRef, u16)> {
    let content = &sim.content;
    let mut pages = content.pages.iter();
    let (_, page) = pages.find(|(_, p)| p.layout == PageLayout::Gear)?;
    let slot = |name: &&str| content.slots.get(name);
    let at = SLOTS
        .iter()
        .position(|name| slot(name).and_then(|slot| inside(sim, slot)) == Some(id))?;
    Some((PageRef::Page(page.id.clone()), u16::try_from(at).ok()?))
}

/// What is owned for `slot`, best first.
fn options(sim: &Sim, slot: SlotId, text: &Text<'_>, fmt: &Fmt) -> Vec<OptionRow> {
    let (content, world) = (&sim.content, &sim.world);
    let here = inside(sim, slot);
    let old = here.and_then(|id| world.bank.instances.get(&id));
    let goes = |i: &&Instance| {
        let equip = content.items.get(i.item).equip.as_ref();
        equip.is_some_and(|e| e.slot == slot || e.also == Some(slot))
    };
    let mut all: Vec<(InstanceId, &Instance)> = world
        .bank
        .instances
        .rows()
        .map(|(id, i, _)| (id, i))
        .filter(|(_, i)| goes(i))
        .collect();
    all.sort_by_key(|&(id, i)| (std::cmp::Reverse((score(sim, i), i.ql)), id));
    all.into_iter()
        .map(|(id, i)| {
            let worn = if here == Some(id) {
                Some(text.get("use.mark"))
            } else {
                let elsewhere = world.equipped.values().any(|&held| held == id);
                elsewhere.then(|| text.get("gear.worn_other"))
            };
            OptionRow {
                instance: Some(id),
                icon: links::item_icon(sim, i.item),
                name: item_name(content, i.item, text),
                ql: fmt.ql(i.ql.0),
                band: ql_band(i.ql.0),
                does: gear_facts::line(sim, i.item, i.ql, 2, text, fmt).unwrap_or_default(),
                change: old
                    .filter(|_| here != Some(id))
                    .and_then(|old| change(sim, old, i, text, fmt)),
                worn,
            }
        })
        .collect()
}

/// A swing's length to see what is worn change: a millionth is its least.
const STEPS: u32 = 1_000_000;

/// What all that is worn comes to: what each kind of blow loses, how far each
/// set is, and the rest.
// check-text: not a data name, text keys
fn sums(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<(String, Vec<FactView>)> {
    let (content, world) = (&sim.content, &sim.world);
    let fact = |label: String, value: String| FactView {
        label,
        value,
        ..FactView::default()
    };
    let blows = gear_facts::KINDS.iter().filter_map(|&(kind, key)| {
        let taken = i64::from(gear::armour(content, world, kind).0);
        let words = text
            .ctx()
            .text_with("gear.less", &[("by", &gear_facts::percent(taken, fmt))]);
        (taken > 0).then(|| fact(text.get(key), words))
    });
    let sets = gear::sets(content, world)
        .into_iter()
        .flat_map(|(set, worn)| {
            let of = [("worn", &worn as _), ("of", &set.pieces as _)];
            let of = text.ctx().text_with("gear.pieces", &of);
            let name = text.get(&format!("set.{}", set.id));
            let gives = gear_facts::sum(set.mods.iter().map(|m| (m, 1)));
            let gives = gives
                .iter()
                .find_map(|(target, op)| gear_facts::gift(content, target, *op, text, fmt));
            // Plate's is a share of every blow, which no gift tells.
            let gives = gives.unwrap_or_else(|| {
                let every = mods_armour(&set.mods);
                let by = gear_facts::percent(every, fmt);
                let less = text.ctx().text_with("gear.less", &[("by", &by)]);
                Fact::new(text.get("gear.all_blows"), less)
            });
            let whole = text.get(if worn >= set.pieces {
                "gear.set_on"
            } else {
                "gear.set_whole"
            });
            [
                fact(name, of),
                fact(whole, format!("{} {}", gives.label, gives.value)),
            ]
        });
    let swing = i64::from(mods::faster_swing(content, world, STEPS));
    let slower = (swing - i64::from(STEPS)) / 100;
    let rest = gear_facts::sum(gear::worn_mods(content, world));
    let rest = rest.iter().filter(|(t, _)| *t != mods::Target::SwingSpeed);
    let rest = rest.filter_map(|(target, op)| gear_facts::gift(content, target, *op, text, fmt));
    let swings = (slower != 0).then(|| {
        let by = i32::try_from(slower).unwrap_or(i32::MAX);
        gear_facts::gift(
            content,
            &mods::Target::SwingSpeed,
            mods::Op::Pct(by),
            text,
            fmt,
        )
    });
    let rest = swings.flatten().into_iter().chain(rest);
    let rest = rest.map(|f| fact(f.label, f.value));
    [
        ("gear.sum.blows", blows.collect()),
        ("gear.sum.sets", sets.collect()),
        ("gear.sum.rest", rest.collect::<Vec<_>>()),
    ]
    .into_iter()
    .filter(|(_, facts): &(&str, Vec<FactView>)| !facts.is_empty())
    .map(|(key, facts)| (text.get(key), facts))
    .collect()
}

/// The share of any blow `all` takes away.
fn mods_armour(all: &[mods::Modifier]) -> i64 {
    let of = all.iter().filter_map(|m| match (&m.target, m.op) {
        (mods::Target::Armour(_), mods::Op::Add(by)) => Some(by),
        (mods::Target::Armour(_), mods::Op::Pct(by)) => Some(by.into()),
        _ => None,
    });
    of.min().unwrap_or(0)
}

/// The Gear page of `sim`'s world, looked at as `ui` says.
// check-text: not a data name, text keys and icons' ids
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> GearView {
    let (content, world) = (&sim.content, &sim.world);
    let at = picked(content, ui);
    let both = gear::both_hands(content, world);
    let slots = SLOTS.iter().enumerate().filter_map(|(n, id)| {
        let slot = content.slots.get(id)?;
        let held = inside(sim, slot);
        let held = held.and_then(|id| world.bank.instances.get(&id));
        // The two hands of a ring look the same.
        let empty = || format!("slot.{}", id.trim_end_matches("_2"));
        let icon = held.map(|i| links::item_icon(sim, i.item));
        Some(SlotRow {
            slot: Some(slot),
            id: (*id).to_owned(),
            name: text.get(&format!("slot.{id}")),
            place: u8::try_from(n).unwrap_or(u8::MAX),
            icon: icon.unwrap_or_else(|| IconRef::new(empty())),
            worn: held.map(|i| {
                (
                    item_name(content, i.item, text),
                    fmt.ql(i.ql.0),
                    ql_band(i.ql.0),
                )
            }),
            unused: *id == gear::OFF_HAND && both,
            picked: n == at,
        })
    });
    let slots: Vec<SlotRow> = slots.collect();
    let slot = SLOTS.get(at).and_then(|id| content.slots.get(id));
    let one = slots.iter().find(|s| s.picked);
    GearView {
        figure: figure(sim),
        title: one.map_or_default(|s| s.name.clone()),
        take_off: ButtonView {
            label: text.get("gear.take_off"),
            enabled: one.is_some_and(|s| s.worn.is_some())
                && slot.is_some_and(|slot| !is_hand(content, slot)),
            lit: false,
        },
        note: one
            .is_some_and(|s| s.unused)
            .then(|| text.get("gear.not_used")),
        options: slot.map_or_default(|slot| options(sim, slot, text, fmt)),
        empty: text.get("gear.none_owned"),
        sums: sums(sim, text, fmt),
        nothing: text.get("gear.sum.none"),
        slots,
    }
}

/// What the pointer asks of the page: a slot to look at, a thing to put on,
/// or the picked slot emptied.
pub fn input(view: &GearView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    let item = usize::try_from(hit.item).unwrap_or(usize::MAX);
    if hit.widget == widget::SLOT {
        ui.scrolls.remove(&ui.page);
        let place = u16::try_from(item).unwrap_or(u16::MAX);
        return vec![Intent::Select(SelectRef::Body(place))];
    }
    let run = |cmd| vec![Intent::Run(Command::Gear(cmd))];
    let slot = view.slots.iter().find(|s| s.picked).and_then(|s| s.slot);
    if hit.widget == widget::BUTTON && hit.item == TAKE_OFF && view.take_off.enabled {
        return slot.map_or_default(|s| run(GearCmd::TakeOff(s)));
    }
    let option = view.options.get(item);
    let option = option.filter(|o| hit.widget == widget::RECIPE && o.worn.is_none());
    let wear = option.and_then(|o| o.instance);
    let wear = wear.zip(slot);
    wear.map_or_default(|(id, slot)| run(GearCmd::WearIn(id, slot)))
}
