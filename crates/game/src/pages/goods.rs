//! What a thing does besides its trade, in words (tickets 0325 and 0328): what
//! it gives at home while it is owned, and how a bow and an arrow shoot. The
//! workbench says it of what a recipe makes, the bank of what is held.

use rules::content::Content;
use rules::content::kinds::item::ItemDef;
use rules::mods::{Modifier, Op, Sel, Served, Target};
use rules::state::Rarity;
use rules::units::{Mult, Ql, apply_mults};
use rules::{Sim, home};

use super::bank::Fact;
use crate::fmt::{CHANCE_SCALE, Fmt};
use crate::text::Text;

/// What `m` comes to counted `times`, in words (`Crafting 1.6% faster`).
// check-text: not player text, text keys
fn gives(content: &Content, m: &Modifier, times: i64, text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    let by = match m.op {
        Op::Add(a) => a.saturating_mul(times),
        Op::Pct(p) => i64::from(p).saturating_mul(times),
        Op::Block => 0,
    };
    let by = u32::try_from(by.unsigned_abs()).unwrap_or(u32::MAX);
    let part = fmt.chance_fine(by.saturating_mul(CHANCE_SCALE / Mult::SCALE));
    let of = |sel: &Sel| match sel {
        Sel::All => text.get("home.all"),
        Sel::Skill(s) => text.get(&format!("skill.{}", content.skills.get(*s).id)),
        Sel::Group(g) => text.get(&format!("group.{}", content.groups.get(*g).id)),
        Sel::Kind(k) => text.get(match k {
            rules::content::kinds::action::ActionKind::Gather => "home.gathering",
            _ => "home.making",
        }),
    };
    match &m.target {
        Target::Speed(sel) => {
            ctx.text_with("goods.faster", &[("what", &of(sel)), ("share", &part)])
        }
        // A chance is written in parts per billion, a share in ten-thousandths.
        Target::Chance(sel) => ctx.text_with(
            "home.success",
            &[("what", &of(sel)), ("share", &fmt.chance_fine(by))],
        ),
        Target::Double(sel) => {
            ctx.text_with("goods.double", &[("what", &of(sel)), ("share", &part)])
        }
        Target::Damage => ctx.text_with("home.damage", &[("share", &part)]),
        Target::OfflineCap => {
            let time = fmt.duration_steps(u64::from(by));
            ctx.text_with("home.away", &[("time", &time)])
        }
        Target::Gain(_) => ctx.text_with("home.gain", &[("share", &part)]),
        Target::Lasts(Served::Dish) => ctx.text_with("home.dishes", &[("share", &part)]),
        Target::Lasts(Served::Drink) => ctx.text_with("home.drinks", &[("share", &part)]),
        _ => part,
    }
}

/// What `def` of quality `ql` and of `tier` gives at home, in words; `None` for
/// what does nothing there.
pub fn at_home(
    content: &Content,
    def: &ItemDef,
    (ql, tier): (Ql, Rarity),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let home = def.home.as_ref()?;
    if home.holds > 0 {
        let slots = home.holds;
        return Some(
            text.ctx()
                .text_with("home.holds", &[("n", &slots.to_string())]),
        );
    }
    let times = home::times(content, ql, tier);
    let all = home.mods.iter();
    let all: Vec<String> = all.map(|m| gives(content, m, times, text, fmt)).collect();
    (!all.is_empty()).then(|| all.join(&text.get("combat.drop_sep")))
}

/// How `def` of quality `ql` shoots, a line each: its damage, and how long a bow
/// is drawn.
pub fn shoots(
    content: &Content,
    def: &ItemDef,
    ql: Ql,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<(String, String)> {
    let Some(shoots) = &def.shoots else {
        return Vec::new();
    };
    // An arrow's damage is what it is written; a bow's quality raises both.
    let by = match shoots.draw {
        Some(_) => content.tuning.combat.ql_damage.at(i64::from(ql.0)),
        None => Mult::ONE,
    };
    let of = |q: Ql| apply_mults(u64::from(q.0), &[by]);
    let damage = super::combat::range((of(shoots.damage.0), of(shoots.damage.1)), text, fmt);
    let mut lines = vec![(text.get("bow.damage"), damage)];
    if let Some(draw) = shoots.draw {
        let time = fmt.duration_steps(u64::from(draw));
        lines.push((text.get("bow.draw"), time));
    }
    lines
}

/// What a thing of quality `ql` made by a recipe does, in a line for its sheet:
/// at home, beside the best there now; or how it shoots.
pub fn line(sim: &Sim, def: &ItemDef, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let (content, ctx) = (&sim.content, text.ctx());
    let shots = shoots(content, def, ql, text, fmt);
    if !shots.is_empty() {
        let words: Vec<String> = shots.into_iter().map(|(l, v)| format!("{l} {v}")).collect();
        return Some(words.join(" · "));
    }
    let gives = at_home(content, def, (ql, Rarity::Common), text, fmt)?;
    let spot = def.home.as_ref().filter(|h| h.holds == 0)?.spot.clone();
    let best = home::best(content, &sim.world.bank);
    let own = best.get(spot.as_str());
    let now = own.and_then(|own| {
        let item = content.items.get(own.item);
        Some((
            own.ql,
            at_home(content, item, (own.ql, own.rarity), text, fmt)?,
        ))
    });
    // What helps several trades is too long to say twice: two lines hold about so much.
    let long = |now: &str| gives.chars().count() + now.chars().count() > 120;
    Some(match now {
        Some((ql, now)) if long(&now) => {
            let words = [("gives", &gives as _), ("ql", &fmt.ql(ql.0) as _)];
            ctx.text_with("home.line_best", &words)
        }
        Some((_, now)) => ctx.text_with("home.line_now", &[("gives", &gives), ("now", &now)]),
        None => ctx.text_with("home.line", &[("gives", &gives)]),
    })
}

/// What `def` of quality `ql` gives at home, as [`line`] says it with nothing there yet.
pub fn alone(
    content: &Content,
    def: &ItemDef,
    ql: Ql,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let gives = at_home(content, def, (ql, Rarity::Common), text, fmt)?;
    Some(text.ctx().text_with("home.line", &[("gives", &gives)]))
}

/// The bank's facts of `def` of quality `ql`: how it shoots, and what it gives at
/// home, where one of quality `best.0` and rarity `best.1` counts.
pub fn facts(
    content: &Content,
    def: &ItemDef,
    ql: Ql,
    best: (Ql, Rarity),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<Fact> {
    let shots = shoots(content, def, ql, text, fmt).into_iter();
    let home = at_home(content, def, best, text, fmt);
    let home = home.map(|gives| Fact::new(text.get("home.fact"), gives));
    shots.map(|(l, v)| Fact::new(l, v)).chain(home).collect()
}
