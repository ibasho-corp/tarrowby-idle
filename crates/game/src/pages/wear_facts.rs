//! What work clothes and cures do, in words (tickets 0341 and 0342; what is
//! worn or held in fights is `gear_facts`'): on
//! the bank's sheet, a line each, and in one line under its recipe. The
//! numbers are the rules' own.

use rules::content::Content;
use rules::content::kinds::item::{CureDef, CureKind, EquipDef};
use rules::ids::ItemId;
use rules::mods::{Modifier, Op, Sel, Target};
use rules::units::{Mult, Ql};
use rules::{Sim, medicine, wardrobe};

use super::bank::Fact;
use super::food::share;
use super::traps;
use crate::fmt::Fmt;
use crate::text::Text;

/// `m` counted `times`, as a share in words (`1.2%`).
fn percent(m: &Modifier, times: i64, fmt: &Fmt) -> String {
    let by = match m.op {
        Op::Add(a) => a,
        Op::Pct(p) => i64::from(p),
        Op::Block => 0,
    };
    let by = by.saturating_mul(times).unsigned_abs();
    share(Mult(u32::try_from(by).unwrap_or(u32::MAX)), fmt)
}

/// `m` counted `times`, as points of a skill in words (`3.00`).
fn points(m: &Modifier, times: i64, fmt: &Fmt) -> String {
    let Op::Add(by) = m.op else {
        return percent(m, times, fmt);
    };
    // Six decimals to a quality's four.
    let by = by.saturating_mul(times).unsigned_abs() / 100;
    fmt.ql(u32::try_from(by).unwrap_or(u32::MAX))
}

/// What a worn thing or a cure gives in a fight by `m`, counted `times`, or takes.
// check-text: not a data name, text keys
pub fn in_fight(m: &Modifier, times: i64, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let by = match m.op {
        Op::Add(by) => by,
        Op::Pct(by) => by.into(),
        Op::Block => return None,
    };
    let less = by.saturating_mul(times) < 0;
    let (key, n) = match (&m.target, less) {
        // A shorter time is a faster swing.
        (Target::SwingSpeed, true) => ("wear.swing", percent(m, times, fmt)),
        (Target::SwingSpeed, false) => ("wear.swing_slower", percent(m, times, fmt)),
        (Target::Damage, false) => ("wear.damage", percent(m, times, fmt)),
        (Target::Damage, true) => ("wear.damage_less", percent(m, times, fmt)),
        (Target::Healing, false) => ("wear.healing", percent(m, times, fmt)),
        (Target::Healing, true) => ("wear.healing_less", percent(m, times, fmt)),
        (Target::Accuracy, false) => ("wear.accuracy", points(m, times, fmt)),
        (Target::Accuracy, true) => ("wear.accuracy_less", points(m, times, fmt)),
        (Target::Defense, false) => ("wear.defense", points(m, times, fmt)),
        (Target::Defense, true) => ("wear.defense_less", points(m, times, fmt)),
        _ => return None,
    };
    Some(text.ctx().text_with(key, &[("n", &n)]))
}

/// The name of the work `sel` reaches, if there is any of it yet.
fn work(content: &Content, sel: &Sel, text: &Text<'_>) -> Option<String> {
    match *sel {
        Sel::Skill(skill) => content
            .actions_of_skill
            .contains_key(&skill)
            .then(|| text.get(&format!("skill.{}", content.skills.get(skill).id))),
        Sel::Group(group) => Some(text.get(&format!("group.{}", content.groups.get(group).id))),
        Sel::All | Sel::Kind(_) => None,
    }
}

/// The work a thing worn for work helps, by name, and what it gives there at
/// quality `ql` (`2% faster`).
// check-text: not a data name, text keys
fn at_work(
    content: &Content,
    equip: &EquipDef,
    ql: Ql,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<(Vec<String>, String)> {
    let first = equip.mods.first()?;
    let n = percent(first, equip.counts.at(ql), fmt);
    let key = match first.target {
        Target::Speed(_) => "wear.faster",
        Target::Double(_) => "wear.double",
        _ => return None,
    };
    let names = equip.mods.iter().filter_map(|m| match &m.target {
        Target::Speed(sel) | Target::Double(sel) => work(content, sel, text),
        _ => None,
    });
    let gives = text.ctx().text_with(key, &[("n", &n)]);
    Some((names.collect(), gives))
}

/// The lines of the sheet of `item` of quality `ql`: where it is worn and
/// what it gives, or what it cures.
// check-text: not a data name, text keys
pub fn facts(sim: &Sim, item: ItemId, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    let content = &sim.content;
    let def = content.items.get(item);
    let mut out = Vec::new();
    if let Some(trap) = def.trap {
        let does = traps::does(trap, ql, text, fmt);
        return vec![Fact::new(text.get("wear.cure"), does)];
    }
    if def.cure.is_none() && !wardrobe::is_for_work(content, item) {
        return super::gear_facts::facts(sim, item, ql, text, fmt);
    }
    if let Some(equip) = &def.equip {
        let slot = text.find(&format!("slot.{}", content.slots.name(equip.slot)));
        if let Some(slot) = slot {
            out.push(Fact::new(text.get("wear.on"), slot));
        }
        let gives = at_work(content, equip, ql, text, fmt);
        if let Some((_, gives)) = gives.filter(|_| wardrobe::is_for_work(content, item)) {
            out.push(Fact::new(text.get("wear.at_work"), gives));
        }
    }
    if let Some(cure) = &def.cure {
        if cure.mods.len() > 1 {
            // A line of the sheet has room for one.
            let times = medicine::times(ql);
            let all = super::gear_facts::sum(cure.mods.iter().map(|m| (m, times)));
            let line = |(target, op): &(Target, Op)| {
                super::gear_facts::gift(content, target, *op, text, fmt)
            };
            out.extend(all.iter().filter_map(line));
        } else {
            out.push(Fact::new(
                text.get("wear.cure"),
                does(sim, cure, ql, text, fmt),
            ));
        }
        if cure.lasts > 0 {
            let minutes = u64::from(cure.lasts) / (60 * crate::fmt::STEPS_PER_SECOND);
            let time = text.ctx().text_with("food.minutes", &[("n", &minutes)]);
            out.push(Fact::new(text.get("food.lasts"), time));
        }
    }
    out
}

/// What the cure `cure` of quality `ql` does in this character's hands, in a
/// few words (`Heals 12.40 wounds`).
pub fn does(sim: &Sim, cure: &CureDef, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> String {
    if cure.kind == CureKind::Dressing {
        let heals = medicine::heals(&sim.content, &sim.world, cure, ql);
        // Whole wounds: they are told so everywhere.
        let heals = fmt.count(i64::from(heals.0 / Ql::SCALE));
        return text.ctx().text_with("wear.heals", &[("n", &heals)]);
    }
    let times = medicine::times(ql);
    let all = cure.mods.iter();
    let all: Vec<String> = all.filter_map(|m| in_fight(m, times, text, fmt)).collect();
    all.join(" · ")
}

/// `item` of quality `ql` in one line, for the recipe that makes it; none
/// for what isn't worn and cures nothing.
pub fn short(sim: &Sim, item: ItemId, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let content = &sim.content;
    let def = content.items.get(item);
    if let Some(cure) = &def.cure {
        return Some(does(sim, cure, ql, text, fmt));
    }
    if let Some(trap) = def.trap {
        return Some(traps::does(trap, ql, text, fmt));
    }
    let equip = def.equip.as_ref()?;
    if wardrobe::is_for_work(content, item) {
        let (names, gives) = at_work(content, equip, ql, text, fmt)?;
        // cut: it says how many more, and the thing's own words say for what
        // kind of work it is.
        let list = match names.len() {
            0..=3 => names.join(", "),
            all => {
                let words = [
                    ("names", &names[..2].join(", ") as _),
                    ("n", &(all - 2) as _),
                ];
                text.ctx().text_with("wear.and_more", &words)
            }
        };
        return Some(format!("{gives} · {list}"));
    }
    super::gear_facts::line(sim, item, ql, 3, text, fmt)
}
