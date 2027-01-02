//! What the card of a trail says beside what every card does (ticket 0785): the signs
//! found, which stay when the player leaves the trail, how long the rest of them takes,
//! and the hide at its end.
//!
//! How long the rest takes plays the trail ahead in a copy of the world, which is dear: it
//! is asked only of an open trail, and kept until what it rests on changes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use rules::content::Content;
use rules::content::kinds::action::Req;
use rules::trail;
use rules::work::plan::Plan;
use rules::{ActionId, Pts, Sim};
use serde::Serialize;

use super::almanac::links;
use crate::fmt::Fmt;
use crate::text::Text;
use crate::view::IconRef;

/// How far a trail has been followed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TrailCard {
    /// The level it opens at (`Level 12`).
    pub level: String,
    /// The signs found, and how many it has.
    pub signs: (u32, u32),
    /// The same in words (`Signs 212 / 420`).
    pub text: String,
    /// How long the signs left take, with what the tries teach (`2h 50m left`); empty for
    /// a trail that can't be followed now.
    pub left: String,
    /// What lies at its end, with its book: ordinary hides, or a prime one.
    pub hide: IconRef,
    /// How many times it was followed to its end, once it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<String>,
}

/// What the time of a trail rests on: it is worked out again when any of it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Basis {
    signs: Option<(u32, u32)>,
    /// The skill now: the plan has what it does, not where the next point begins.
    skill: Pts,
    plan: Plan,
}

/// The steps left of each trail, with what they rest on, and the content they are of.
type Times = (Weak<Content>, BTreeMap<ActionId, (Basis, u64)>);

thread_local! {
    static TIMES: RefCell<Times> = const { RefCell::new((Weak::new(), BTreeMap::new())) };
}

/// The steps the rest of `plan`'s trail takes, by `forecast` where it isn't known: none
/// while the trail can't be followed, as its card shows no time then.
fn left(sim: &Sim, plan: &Plan, forecast: impl FnOnce(&Sim, &Plan) -> u64) -> Option<u64> {
    if !plan.missing.is_empty() {
        return None;
    }
    let skill = sim.content.actions.get(plan.action).skill;
    let basis = Basis {
        signs: trail::signs(&sim.content, &sim.world, plan.action),
        skill: sim.world.skill(skill),
        plan: plan.clone(),
    };
    TIMES.with_borrow_mut(|(content, known)| {
        // While it is held its place is no other's, and a change moves the content.
        if !std::ptr::eq(content.as_ptr(), Arc::as_ptr(&sim.content)) {
            *content = Arc::downgrade(&sim.content);
            known.clear();
        }
        if let Some((_, steps)) = known.get(&plan.action).filter(|(own, _)| *own == basis) {
            return Some(*steps);
        }
        let steps = forecast(sim, plan);
        known.insert(plan.action, (basis, steps));
        Some(steps)
    })
}

/// The trail `plan` is of; none for other work.
pub fn card(sim: &Sim, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> Option<TrailCard> {
    let def = sim.content.actions.get(plan.action);
    let (_, hide, _) = def.trail?;
    let (had, of) = trail::signs(&sim.content, &sim.world, plan.action)?;
    let ctx = text.ctx();
    let level = def.requires.iter().find_map(|req| match req {
        Req::Skill(skill, level) if *skill == def.skill => Some(level.whole()),
        _ => None,
    });
    let time = left(sim, plan, trail::forecast).map(|steps| fmt.duration_steps(steps));
    let found = trail::found(&sim.world, plan.action);
    Some(TrailCard {
        level: ctx.text_with("trail.level", &[("level", &level.unwrap_or(1))]),
        signs: (had, of),
        text: ctx.text_with("trail.signs", &[("found", &had), ("of", &of)]),
        left: time.map_or_else(String::new, |time| {
            ctx.text_with("trail.left", &[("time", &time)])
        }),
        hide: links::item_icon(sim, hide),
        found: (found > 0).then(|| {
            let n = fmt.count(i64::from(found));
            ctx.text_with("trail.found", &[("n", &n)])
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new player's world, and its trails from the easiest up.
    fn trails() -> (Sim, Vec<ActionId>) {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(ctx.game.own.clone(), 1);
        let all = sim.content.actions.iter();
        let mut all: Vec<_> = all.filter(|(_, def)| def.trail.is_some()).collect();
        all.sort_by_key(|(_, def)| def.difficulty);
        let all = all.into_iter().map(|(id, _)| id).collect();
        (sim, all)
    }

    #[test]
    fn the_time_of_a_trail_is_worked_out_once_until_it_changes() {
        // This needs the private files' things.
        if !crate::has_private_files() {
            return;
        }
        let (mut sim, all) = trails();
        let (first, locked) = (all[0], all[1]);
        let mut asked = 0;
        let mut ask = |sim: &Sim, action| {
            let plan = sim.plan(action, None).unwrap();
            left(sim, &plan, |_, _| {
                asked += 1;
                asked
            })
        };
        assert_eq!(ask(&sim, locked), None, "a locked trail shows no time");
        assert_eq!((ask(&sim, first), ask(&sim, first)), (Some(1), Some(1)));
        sim.world.trails.signs.insert(first, 7);
        assert_eq!((ask(&sim, first), ask(&sim, first)), (Some(2), Some(2)));
        let skill = sim.content.actions.get(first).skill;
        sim.world.skills[usize::from(skill.0)] = Pts(sim.world.skill(skill).0 + 1);
        assert_eq!((ask(&sim, first), ask(&sim, first)), (Some(3), Some(3)));
        // Another trail's time is kept beside it.
        sim.world.skills.fill(Pts::points(99));
        assert_eq!((ask(&sim, first), ask(&sim, locked)), (Some(4), Some(5)));
        assert_eq!((ask(&sim, first), ask(&sim, locked)), (Some(4), Some(5)));
    }
}
