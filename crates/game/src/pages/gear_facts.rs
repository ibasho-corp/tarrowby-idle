//! What a worn or held thing does, in facts (ticket 0322): one place says it
//! for the bank's sheet, a recipe's and the Gear page.

use rules::Sim;
use rules::combat::swing::block_with;
use rules::content::Content;
use rules::content::kinds::creature::DmgKind;
use rules::content::kinds::item::{EquipDef, TrapDef};
use rules::gear::{self, Second, Work};
use rules::ids::ItemId;
use rules::mods::{Modifier, Op, Sel, Target};
use rules::units::{Chance, Mult, Pts, Ql, apply_mults};

use super::bank::Fact;
use crate::fmt::Fmt;
use crate::text::Text;

/// The kinds of blow, as a sheet lists them, with their text keys.
// check-text: not player text, text keys
pub const KINDS: [(DmgKind, &str); 7] = [
    (DmgKind::Slash, kind_key(DmgKind::Slash)),
    (DmgKind::Crush, kind_key(DmgKind::Crush)),
    (DmgKind::Pierce, kind_key(DmgKind::Pierce)),
    (DmgKind::Bite, kind_key(DmgKind::Bite)),
    (DmgKind::Burn, kind_key(DmgKind::Burn)),
    (DmgKind::Cold, kind_key(DmgKind::Cold)),
    (DmgKind::Venom, kind_key(DmgKind::Venom)),
];

/// The text key of a kind of damage: the one name it has everywhere, on gear, a
/// creature's facts and in what would help.
// check-text: not player text, text keys
pub const fn kind_key(kind: DmgKind) -> &'static str {
    match kind {
        DmgKind::Crush => "gear.kind.crush",
        DmgKind::Slash => "gear.kind.slash",
        DmgKind::Pierce => "gear.kind.pierce",
        DmgKind::Bite => "gear.kind.bite",
        DmgKind::Burn => "gear.kind.burn",
        DmgKind::Cold => "gear.kind.cold",
        DmgKind::Acid => "gear.kind.acid",
        DmgKind::Venom => "gear.kind.venom",
    }
}

/// The name of a kind of damage within a sentence (`better armor against bites`).
pub fn kind_word(kind: DmgKind, text: &Text<'_>) -> String {
    text.get(kind_key(kind)).to_lowercase()
}

/// `share` ten-thousandths, without its sign (`4.5%`).
pub fn percent(share: i64, fmt: &Fmt) -> String {
    let ppb = share.unsigned_abs().saturating_mul(100_000);
    fmt.chance(u32::try_from(ppb).unwrap_or(u32::MAX))
}

/// [`percent`], a whole one without a tenth (`5%`).
pub fn share(by: i64, fmt: &Fmt) -> String {
    match by.unsigned_abs() {
        by if by % 100 == 0 => format!("{}%", by / 100),
        _ => percent(by, fmt),
    }
}

/// `share` ten-thousandths of a time, below 0 for a shorter one: `4% faster`.
fn pace(share: i64, text: &Text<'_>, fmt: &Fmt) -> String {
    // check-text: not player text, text keys
    let key = if share <= 0 {
        "gear.faster"
    } else {
        "gear.slower"
    };
    let by = percent(share, fmt);
    text.ctx().text_with(key, &[("by", &by)])
}

/// What `target` changed by `op`, all of it added up, gives; none for what no
/// sheet tells.
pub fn gift(
    content: &Content,
    target: &Target,
    op: Op,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<Fact> {
    let by = match op {
        Op::Add(by) => by,
        Op::Pct(by) => i64::from(by),
        Op::Block => return None,
    };
    let plus = |by: i64, value: String| format!("{}{value}", if by < 0 { "-" } else { "+" });
    // Points to a tenth, whole ones without it.
    let points = || {
        let tenths = by.unsigned_abs() * 10 / u64::from(Pts::SCALE);
        let (whole, tenth) = (tenths / 10, tenths % 10);
        let part = (tenth > 0).then(|| format!("{}{tenth}", fmt.decimal()));
        plus(by, format!("{whole}{}", part.unwrap_or_default()))
    };
    let share = || plus(by, percent(by, fmt));
    // Parts per billion added to a chance.
    let odds = || {
        let ppb = u32::try_from(by.unsigned_abs()).unwrap_or(u32::MAX);
        plus(by, fmt.chance(ppb))
    };
    // check-text: not a data name, text keys
    let work = |sel: &Sel| match *sel {
        Sel::Skill(skill) => text.get(&format!("skill.{}", content.skills.get(skill).id)),
        Sel::Group(group) => text.get(&format!("group.{}", content.groups.get(group).id)),
        Sel::All | Sel::Kind(_) => text.get("gear.all_work"),
    };
    let (label, value) = match target {
        Target::Speed(sel) => (work(sel), pace(by, text, fmt)),
        Target::Gain(_) => (text.get("gear.gain"), share()),
        Target::Chance(_) => (text.get("gear.chance"), odds()),
        Target::Accuracy => (text.get("gear.accuracy"), points()),
        Target::Defense => (text.get("gear.defense"), points()),
        Target::Damage => (text.get("gear.damage"), share()),
        Target::Crit => (text.get("gear.crit"), odds()),
        Target::Through => (text.get("gear.through"), percent(by, fmt)),
        Target::SwingSpeed => (text.get("gear.swings"), pace(by, text, fmt)),
        Target::Healing => (text.get("gear.healing"), pace(-by, text, fmt)),
        Target::Shield => (text.get("combat.fact.blocks"), odds()),
        _ => return None,
    };
    Some(Fact::new(label, value))
}

/// What the metal of the tool `item` gives at `work`, in a line (`12% faster, wears
/// half as fast`), or that it gives nothing there; none for a metal that gives
/// nothing anywhere.
// check-text: not a data name, text keys
pub fn metal_line(
    content: &Content,
    item: ItemId,
    work: Work,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let gives = gear::metal(content, item)?;
    if !gear::helps_at(content, item, work) {
        return Some(match work {
            Work::All => text.get("gear.metal.no_work"),
            Work::Of(skill) => {
                let skill = text.get(&format!("skill.{}", content.skills.get(skill).id));
                let words = [("skill", &skill as _)];
                text.ctx().text_with("tools.no_help_for", &words)
            }
            Work::At(_) => text.get("tools.no_help"),
        });
    }
    // A second one is twice as much if anything there comes in numbers.
    let kind = content.items.get(item).tool.as_ref()?.kind;
    let all = gear::sampled(content, kind, work);
    let is = |what| {
        let mut all = all.iter();
        all.any(|&a| gear::second(content, content.actions.get(a)) == Some(what))
    };
    let back = is(Second::Back) && !is(Second::Twice);
    let share = |by: i64| share(by, fmt);
    let said = |key: &str, by: String| text.ctx().text_with(key, &[("by", &by)]);
    let lines = gives.mods.iter().filter_map(|m| match (&m.target, m.op) {
        (Target::Speed(_), Op::Pct(by)) => {
            // check-text: not player text, text keys
            let key = if by > 0 { "gear.slower" } else { "gear.faster" };
            Some(said(key, share(by.into())))
        }
        (Target::Chance(_), Op::Add(by)) => {
            // Parts per billion to ten-thousandths.
            Some(said("gear.metal.success", share(by / 100_000)))
        }
        (Target::Ql(_), Op::Add(by)) => {
            let whole = by / i64::from(Ql::SCALE);
            Some(said("gear.metal.quality", whole.to_string()))
        }
        (Target::Double(_), Op::Pct(by)) => {
            let key = if back {
                "gear.metal.back"
            } else {
                "gear.metal.double"
            };
            Some(said(key, share(by.into())))
        }
        (Target::Wear(_), Op::Pct(-5_000)) => Some(text.get("gear.metal.half_wear")),
        (Target::Wear(_), Op::Pct(by)) => Some(said("gear.metal.wear", share(by.into()))),
        _ => None,
    });
    let lines: Vec<String> = lines.collect();
    (!lines.is_empty()).then(|| lines.join(&text.get("combat.drop_sep")))
}

/// [`metal_line`] with the metal's name where it gives something (`Steel: 5%
/// faster`), also of a part a tool is put together from.
// check-text: not a data name, text keys
pub fn metal_named(
    content: &Content,
    item: ItemId,
    work: Work,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let def = content.items.get(item);
    content.materials.get(def.material?).tool.as_ref()?;
    let tool = match def.tool {
        Some(_) => item,
        None => tool_of(content, item)?,
    };
    let line = metal_line(content, tool, work, text, fmt)?;
    if !gear::helps_at(content, tool, work) {
        return Some(line);
    }
    let metal = content.items.get(tool).material?;
    let metal = &content.materials.get(metal).id;
    let metal = text.get(&format!("material.{metal}"));
    let words = [("metal", &metal as _), ("line", &line as _)];
    Some(text.ctx().text_with("gear.metal.named", &words))
}

/// What the material of `item` gives, in a line: a tool's (or a tool part's) as
/// [`metal_line`], a weapon's, a piece of armor's and a trap's by how much more it does
/// than `plain`, the same thing of iron. None for what no material changes.
// check-text: not a data name, text keys
pub fn material_line(
    content: &Content,
    (item, plain): (ItemId, Option<ItemId>),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let none = || text.get("gear.metal.none");
    let def = content.items.get(item);
    let tool = match (&def.tool, &def.equip) {
        (Some(_), _) => Some(item),
        (None, Some(_)) => None,
        (None, None) => tool_of(content, item),
    };
    if let Some(tool) = tool {
        let line = metal_line(content, tool, Work::All, text, fmt);
        return Some(line.unwrap_or_else(none));
    }
    let strength = |of: ItemId| {
        let def = content.items.get(of);
        if let Some(trap) = def.trap {
            let does = match trap {
                TrapDef::Wounds(by) => by.0,
                TrapDef::Takes(by) | TrapDef::Slows(by) => by.0,
                TrapDef::Misses(n) => n,
            };
            let keys = ["gear.metal.weaker", "gear.metal.stronger"];
            return Some((u64::from(does), keys));
        }
        let equip = def.equip.as_ref()?;
        if let Some(weapon) = &equip.weapon {
            let keys = ["gear.metal.less_damage", "gear.metal.more_damage"];
            return Some((u64::from(weapon.damage.1.0), keys));
        }
        let all = equip.armour.as_ref()?.reduce.values();
        let keys = ["gear.metal.less_armor", "gear.metal.more_armor"];
        Some((all.map(|by| u64::from(by.0)).sum(), keys))
    };
    let ((own, [less, more]), (iron, _)) = (strength(item)?, strength(plain?)?);
    // To a whole percent.
    let share = own.saturating_mul(100).saturating_add(iron / 2);
    let share = share.checked_div(iron)?;
    let by = share.abs_diff(100);
    let key = match share {
        100 => return Some(none()),
        ..100 => less,
        _ => more,
    };
    let by = format!("{by}%");
    Some(text.ctx().text_with(key, &[("by", &by as _)]))
}

/// The tool of the same material that `part`, a single thing, goes into.
pub fn tool_of(content: &Content, part: ItemId) -> Option<ItemId> {
    let def = content.items.get(part);
    if def.material.is_none() || def.stack {
        return None;
    }
    let mut all = content.actions.iter().map(|(_, action)| action);
    all.find_map(|action| {
        let made = action.outputs.first()?.item;
        let tool = content.items.get(made);
        let own = tool.tool.is_some() && tool.material == def.material;
        (own && action.uses_up(content, part)).then_some(made)
    })
}

/// `mods` added up by what they change, in the order they first came.
pub fn sum<'a>(mods: impl Iterator<Item = (&'a Modifier, i64)>) -> Vec<(Target, Op)> {
    let mut all: Vec<(Target, Op)> = Vec::new();
    for (m, times) in mods {
        let op = match m.op {
            Op::Add(by) => Op::Add(by.saturating_mul(times)),
            Op::Pct(by) => {
                let by = i64::from(by).saturating_mul(times);
                Op::Pct(i32::try_from(by).unwrap_or(i32::MAX))
            }
            Op::Block => continue,
        };
        let had = all.iter_mut().find(|(target, _)| *target == m.target);
        match (had.map(|(_, had)| had), op) {
            (Some(Op::Add(had)), Op::Add(by)) => *had = had.saturating_add(by),
            (Some(Op::Pct(had)), Op::Pct(by)) => *had = had.saturating_add(by),
            _ => all.push((m.target.clone(), op)),
        }
    }
    all
}

/// The part of every blow that lands where `equip` is worn.
fn part(content: &Content, equip: &EquipDef) -> Mult {
    let name = content.slots.name(equip.slot);
    let part = gear::BODY.iter().find(|(slot, _)| *slot == name);
    part.map_or(Mult::ZERO, |(_, part)| *part)
}

/// What a piece of armour takes off a blow of `kind` at quality `ql`, by
/// itself, in ten-thousandths; 0 for what is no armour.
pub fn takes(content: &Content, equip: &EquipDef, kind: DmgKind, ql: Ql) -> i64 {
    let whole = equip.armour.as_ref();
    let whole = whole.map_or(Mult::ZERO, |armour| gear::takes(armour, kind, ql));
    let own = part(content, equip).apply(u64::from(whole.0));
    i64::try_from(own).unwrap_or(i64::MAX)
}

/// The least and most wounds a hit of `item` deals at quality `ql`, before
/// what the character and the foe make of it.
pub fn deals(content: &Content, equip: &EquipDef, ql: Ql) -> Option<(u64, u64)> {
    let weapon = equip.weapon.as_ref()?;
    let by = [content.tuning.combat.ql_damage.at(i64::from(ql.0))];
    let of = |ql: Ql| apply_mults(u64::from(ql.0), &by);
    Some((of(weapon.damage.0), of(weapon.damage.1)))
}

/// How much less often a shield with the bonuses `helps` blocks, in ten-thousandths.
fn blocks_less(helps: &[(Target, Op)]) -> i64 {
    let less = helps.iter().map(|(target, op)| match (target, op) {
        (Target::Shield, Op::Pct(by)) => -i64::from(*by),
        _ => 0,
    });
    less.sum()
}

/// How often a shield of `equip` at quality `ql` blocks, its own help in;
/// none for what is no shield.
pub fn blocks(sim: &Sim, equip: &EquipDef, ql: Ql) -> Option<Chance> {
    let skill = equip.shield?;
    let times = equip.counts.at(ql);
    let helps = sum(equip.mods.iter().map(|m| (m, times)));
    let more = helps.iter().find_map(|(target, op)| match (target, op) {
        (Target::Shield, Op::Add(by)) => u32::try_from(*by).ok(),
        _ => None,
    });
    let one = i64::from(Mult::SCALE);
    let share = one.saturating_sub(blocks_less(&helps)).max(0);
    let chance = block_with(&sim.content, &sim.world, skill, ql);
    let chance = chance.0.saturating_add(more.unwrap_or(0));
    let chance = i64::from(chance).saturating_mul(share) / one;
    Some(Chance(u32::try_from(chance).unwrap_or(u32::MAX)).min(Chance::ONE))
}

/// What `item` of quality `ql` does while it is worn or held, the main thing
/// first; nothing for what goes in no slot.
pub fn facts(sim: &Sim, item: ItemId, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    told(sim, (item, ql), 2, text, fmt)
}

/// [`facts`], with `per_line` kinds of blow to a line where there are more than
/// four that armor stops.
// check-text: not a data name, text keys
fn told(
    sim: &Sim,
    (item, ql): (ItemId, Ql),
    per_line: usize,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<Fact> {
    let content = &sim.content;
    let Some(equip) = &content.items.get(item).equip else {
        return Vec::new();
    };
    let sep = text.get("combat.drop_sep");
    let mut out = Vec::new();
    let mut say = |key: &str, value: String| out.push(Fact::new(text.get(key), value));
    if let (Some(weapon), Some(deals)) = (&equip.weapon, deals(content, equip, ql)) {
        say("combat.fact.deals", super::combat::range(deals, text, fmt));
        let swing = fmt.duration_steps(u64::from(weapon.swing));
        say("combat.swing_label", swing);
        say("gear.hurts_by", text.get(kind_key(weapon.kind)));
        if weapon.two_handed {
            say("gear.hands", text.get("gear.both_hands"));
        }
    }
    if let Some(chance) = blocks(sim, equip, ql) {
        let helps = sum(equip.mods.iter().map(|m| (m, equip.counts.at(ql))));
        let chance = fmt.chance(chance.0);
        let said = match blocks_less(&helps) {
            by if by > 0 => {
                let words = [("chance", &chance as _), ("by", &percent(by, fmt) as _)];
                text.ctx().text_with("gear.blocks_less", &words)
            }
            _ => chance,
        };
        say("combat.fact.blocks", said);
    }
    if let Some(armour) = &equip.armour {
        let mut kinds: Vec<(i64, &str)> = KINDS
            .iter()
            .map(|&(kind, key)| (takes(content, equip, kind, ql), key))
            .filter(|&(by, _)| by > 0)
            .collect();
        kinds.sort_by_key(|&(by, _)| -by);
        let per_line = if kinds.len() > 4 { per_line } else { 1 };
        for some in kinds.chunks(per_line) {
            let names: Vec<String> = some.iter().map(|(_, key)| text.get(key)).collect();
            let by: Vec<String> = some.iter().map(|&(by, _)| percent(by, fmt)).collect();
            let words = [("by", &by.join(&sep) as _)];
            let less = text.ctx().text_with("gear.less", &words);
            out.push(Fact::new(names.join(&sep), less));
        }
        if let Some(set) = &armour.set {
            let set = text.get(&format!("set.{set}"));
            out.push(Fact::new(text.get("gear.set"), set));
        }
    }
    let times = equip.counts.at(ql);
    let gifts = sum(equip.mods.iter().map(|m| (m, times)));
    out.extend(
        gifts
            .iter()
            .filter(|(target, _)| *target != Target::Shield)
            .filter_map(|(target, op)| gift(content, target, *op, text, fmt)),
    );
    out
}

/// The first `most` of the same in one line (`Deals 1.4-3.7, Swing 2.7s`);
/// none for what goes in no slot.
pub fn line(
    sim: &Sim,
    item: ItemId,
    ql: Ql,
    most: usize,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let facts = told(sim, (item, ql), 1, text, fmt);
    let sep = text.get("combat.drop_sep");
    // What comes to the same is said once: `Refining, Crafting 2% faster`.
    let mut said: Vec<(String, &str)> = Vec::new();
    // cut: a line in short; the thing's own sheet has all its facts.
    for fact in facts.iter().take(most) {
        match said.last_mut() {
            Some((labels, value)) if *value == fact.value => {
                *labels = format!("{labels}{sep}{}", fact.label);
            }
            _ => said.push((fact.label.clone(), &fact.value)),
        }
    }
    let said = said.iter().map(|(label, value)| format!("{label} {value}"));
    let said = said.collect::<Vec<_>>().join(&sep);
    (!said.is_empty()).then_some(said)
}
