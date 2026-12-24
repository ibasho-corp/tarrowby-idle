//! Focus (ticket 0396, `docs/design/combat.md` §4): a fight's first minute
//! makes every swing surer.
//!
//! ```text
//! share  = time at the foe / the tuning's length, at most 1
//! aim    = the swing's effective skill x (1 + share x gives)
//! damage = x (1 + share x gives)
//! ```
//!
//! The clock starts empty with each foe and runs while it stands near: not
//! under arrows and not in a rest. It is read only as the character swings,
//! so it is no event of the time loop, and splitting the time changes nothing.

use shuyi_core::timer::Countdown;

use super::swing::{self, Swing};
use super::{Fight, pace};
use crate::body;
use crate::content::Content;
use crate::units::{Mult, Wounds};

/// A foe came in `fight`: focus starts from nothing.
pub(crate) fn begin(content: &Content, fight: &mut Fight) {
    let (length, gives) = content.tuning.combat.focus;
    fight.focus = (length > 0 && gives > Mult::ZERO).then(|| Countdown::new(length));
}

/// Moves its clock `n` steps: a foe stands near.
pub(crate) fn elapse(fight: &mut Fight, n: u32) {
    if let Some(focus) = &mut fight.focus {
        focus.advance(n);
    }
}

/// What focus adds to the aim and the damage of a swing of `fight` now.
#[must_use]
pub fn gives(content: &Content, fight: &Fight) -> Mult {
    let focus = fight.focus.filter(|f| f.length() > 0);
    focus.map_or(Mult::ZERO, |f| {
        part(content, f.elapsed().into(), f.length().into())
    })
}

/// `n` of `of` parts of what full focus gives.
fn part(content: &Content, n: u64, of: u64) -> Mult {
    let whole = u64::from(content.tuning.combat.focus.1.0);
    let by = whole.saturating_mul(n.min(of)) / of.max(1);
    Mult(u32::try_from(by).unwrap_or(u32::MAX))
}

/// The character's `swing` with the focus `fight` has now.
#[must_use]
pub fn sharpen(content: &Content, fight: &Fight, swing: Swing) -> Swing {
    surer(content, gives(content, fight), swing)
}

/// `swing` with `by` more aim and damage.
fn surer(content: &Content, by: Mult, mut swing: Swing) -> Swing {
    if by == Mult::ZERO {
        return swing;
    }
    let by = body::more(by);
    let eff = by.apply(u64::from(swing.eff.0));
    swing.eff.0 = u32::try_from(eff).unwrap_or(u32::MAX);
    swing.hit = swing::hits(content, swing.eff, swing.defense);
    swing.mults.push(by);
    swing
}

/// The character's `swing` with the focus it has on average over a fight with
/// a foe that starts unhurt and dies of `health`: for what a kill is expected
/// to cost and take.
#[must_use]
pub fn average(content: &Content, swing: Swing, health: Wounds) -> Swing {
    let (length, _) = content.tuning.combat.focus;
    if length == 0 {
        return swing;
    }
    let (length, steps) = (u64::from(length), u64::from(swing.steps.max(1)));
    // How many swings the foe takes, and the average of their parts of it:
    // the first comes after a swing's length, and from `full` on they have all.
    let mean = |s: &Swing| {
        let life = u128::from(health.0) * pace::DEALT;
        let swings = life.div_ceil(pace::dealt(content, s).max(1)).max(1);
        let swings = u64::try_from(swings).unwrap_or(u64::MAX).min(1 << 30);
        let full = length / steps;
        let rising = swings.min(full);
        let sum = steps * rising * (rising + 1) / 2 + length * (swings - rising);
        part(content, sum, length * swings)
    };
    // It falls sooner to a sharpened swing, so once more with that.
    let first = surer(content, mean(&swing), swing.clone());
    let by = mean(&first);
    surer(content, by, swing)
}
