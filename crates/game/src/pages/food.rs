//! What a food gives, in words (`docs/design/food-and-cooking.md` §2, §3):
//! the same lines on the bank's sheet, on the meal in the header and, short,
//! under a dish's recipe. The numbers are the rules' own (`rules::body`).

use rules::body::{self, Gives};
use rules::content::Content;
use rules::content::kinds::item::FoodDef;
use rules::rarity::gives;
use rules::state::Rarity;
use rules::units::{Mult, Ql};

use super::bank::Fact;
use crate::fmt::{CHANCE_SCALE, Fmt, STEPS_PER_SECOND};
use crate::text::Text;

/// A share in words (`5.4%`).
pub fn share(m: Mult, fmt: &Fmt) -> String {
    fmt.chance(m.0.saturating_mul(CHANCE_SCALE / Mult::SCALE))
}

/// The four food values of `food` that it has any of: the text key of each
/// and how much.
// check-text: not player text, text keys
fn values(food: &FoodDef) -> impl Iterator<Item = (&'static str, Mult)> {
    let all = [
        ("food.carbs", food.carbs),
        ("food.protein", food.protein),
        ("food.fat", food.fat),
        ("food.vitamins", food.vitamins),
    ];
    all.into_iter().filter(|(_, much)| *much > Mult::ZERO)
}

/// What a meal of `food` of quality `ql` gives, a line each: what is in it,
/// and what that comes to.
// check-text: not player text, text keys
pub fn facts(
    content: &Content,
    food: &FoodDef,
    (ql, tier): (Ql, Rarity),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<Fact> {
    let (times, _) = gives::meal(content, tier);
    let ctx = text.ctx();
    let tuning = &content.tuning.body.meal;
    let Gives {
        gain,
        speed,
        chance,
        damage,
        heal,
    } = body::gives_of(tuning, food, ql).times(times);
    let line = |label: &'static str, much: Mult, gives: &'static str, by: String| {
        let label = ctx.text_with(label, &[("n", &share(much, fmt))]);
        Fact::new(label, ctx.text_with(gives, &[("n", &by)]))
    };
    let nourishing = body::nourishment(tuning, food, ql);
    let mut out = vec![line(
        "food.nourishment",
        nourishing,
        "food.gain",
        share(gain, fmt),
    )];
    for (key, much) in values(food) {
        out.push(match key {
            "food.carbs" => line(key, much, "food.speed", share(speed, fmt)),
            "food.protein" => {
                let (damage, heal) = (share(damage, fmt), share(heal, fmt));
                let label = ctx.text_with(key, &[("n", &share(much, fmt))]);
                let gives = ctx.text_with("food.damage", &[("n", &damage), ("heal", &heal)]);
                Fact::new(label, gives)
            }
            "food.fat" => {
                let slower = content.tuning.body.rested.fat.0;
                let slower = slower.apply(times.apply(u64::from(food.fat.0)));
                let slower = Mult(u32::try_from(slower).unwrap_or(u32::MAX));
                line(key, much, "food.rested", share(slower, fmt))
            }
            _ => line(key, much, "food.chance", fmt.chance(chance.0)),
        });
    }
    out
}

/// How long a meal of `food` of `tier` lasts, in whole minutes or hours.
pub fn lasts(content: &Content, food: &FoodDef, tier: Rarity, text: &Text<'_>) -> String {
    if let (_, Some(own)) = gives::meal(content, tier) {
        let hours = own.0 / (3_600 * STEPS_PER_SECOND);
        return text.ctx().text_with("food.hours", &[("n", &hours)]);
    }
    let steps = u64::from(food.lasts);
    let minutes = steps / (60 * STEPS_PER_SECOND);
    text.ctx().text_with("food.minutes", &[("n", &minutes)])
}

/// `food` in one line, for a recipe: how long it lasts and its values.
pub fn short(content: &Content, food: &FoodDef, text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    let time = lasts(content, food, Rarity::Common, text);
    let lasts = ctx.text_with("food.lasts_for", &[("time", &time)]);
    let values = values(food).map(|(key, m)| ctx.text_with(key, &[("n", &share(m, fmt))]));
    let all: Vec<String> = values.chain([lasts]).collect();
    all.join(" · ")
}
