//! What a foe's role does (`docs/design/combat.md` §14, ticket 0312): a
//! shield blocks, a healer mends the others, a brute stuns.
//!
//! ```text
//! block   the creature's share of the character's blows that hit do nothing
//! mends   while a camp's healer stands behind it, the foe in front gets a
//!         share of its health back at each of its own swings
//! stuns   a critical hit of the foe's holds the character's next swing back
//! ```
//!
//! A role draws nothing of its own: a block is `d[3]` of the character's
//! swing, a stun the crit in `d[2]` of the foe's. The camp's other healers
//! never add up: the best one's share counts.

use shuyi_core::timer::Countdown;

use super::swing::{Blow, Swing};
use super::{CombatEvent, Fight, Foe, health};
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::hunt::camps;
use crate::state::{Activity, World};
use crate::units::{Chance, Mult, Ql, Steps};

/// The chance `foe` blocks a blow that hits.
#[must_use]
pub fn block(content: &Content, foe: &Foe) -> Chance {
    content.creatures.get(foe.creature).block
}

/// The share of its health the foe in front of the camp gets back at each of
/// its swings: the best of the healers that stand behind it.
fn mended(content: &Content, world: &World) -> Mult {
    let behind = camps::behind(world).iter();
    let mends = behind.map(|&c| content.creatures.get(c).mends);
    mends.max().unwrap_or(Mult::ZERO)
}

/// The wounds a swing of `foe` heals on it, on average, for what a kill of it
/// costs: none but for the foe the character has in front of it in a camp.
pub(super) fn heals(content: &Content, world: &World, foe: &Foe) -> u64 {
    let in_front = match &world.activity {
        Activity::Fighting(fight) => camps::defender(world, fight),
        _ => None,
    };
    if in_front != Some((foe.creature, foe.prefix)) {
        return 0;
    }
    mended(content, world).apply(health(content, foe).0.into())
}

/// The length of the character's swing `mine` against a foe that swings as
/// `its`, with the time the foe's stuns cost it on average.
pub(super) fn slowed(content: &Content, mine: &Swing, its: &Swing, foe: &Foe) -> u32 {
    let stuns = content.creatures.get(foe.creature).stuns;
    let one = u128::from(Chance::ONE.0);
    let lands = u128::from(its.hit.0) * (one - u128::from(its.block.0).min(one)) / one;
    let often = lands * u128::from(its.crit.0) / one;
    let more = u128::from(mine.steps) * often * u128::from(stuns);
    let more = more / one / u128::from(its.steps.max(1));
    mine.steps
        .saturating_add(u32::try_from(more).unwrap_or(u32::MAX))
}

/// The foe of `fight` swung, and `blow` came of it: a healer behind it mends
/// it, and its critical hit may hold the character's next swing back.
pub(crate) fn after_blow(
    content: &Content,
    world: &World,
    fight: &mut Fight,
    blow: Blow,
    sink: &mut dyn Sink,
) {
    let mends = if fight.camp {
        mended(content, world)
    } else {
        Mult::ZERO
    };
    let Some(foe) = &mut fight.foe else {
        return;
    };
    if mends > Mult::ZERO && foe.wounds.0 > 0 {
        let by = mends.apply(health(content, foe).0.into());
        let by = u32::try_from(by).unwrap_or(u32::MAX).min(foe.wounds.0);
        foe.wounds.0 -= by;
        sink.push(Event::Combat(CombatEvent::Mended { by: Ql(by) }));
    }
    let stuns = content.creatures.get(foe.creature).stuns;
    if blow.crit && stuns > 0 {
        let swing = fight.swing;
        let mut later = Countdown::new(swing.length().saturating_add(stuns));
        later.advance(swing.elapsed());
        fight.swing = later;
        let by = Steps(stuns.into());
        sink.push(Event::Combat(CombatEvent::Stunned { by }));
    }
}
