//! Shots before the blades (ticket 0328): a bow opens each fight.
//!
//! With a bow and an arrow in the bank (and unless the player says no), a foe
//! that comes is [`REACH`] steps away. Until it is here neither side swings, and
//! the character shoots each time the bow is drawn. A foe that falls on the way
//! never strikes. With no arrow left it is here at once, and so is a great beast
//! that is hurt, unless the character has just rested (`spawn::next`).
//!
//! ```text
//! eff     = the bow's skill, helped as a swing's is
//! damage  = span(d[1], bow + arrow) x ql_damage(bow) x Might x the meal
//!           x (1 - the foe's armour against Pierce) x a rare bow's tier x crit
//! arrow   = found again when d[3] hits 75%, else used up
//! ```
//!
//! A shot is a [`Swing`] and draws what one does. The bow is the owned one that
//! does most in the time; the arrow is the unlocked one that does most, then the
//! best quality. A shot trains the bow's skill and the fight's as a swing does.

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use super::swing::{self, Swing};
use super::{CombatEvent, Fight, Foe};
use crate::allow::{self, Taker};
use crate::body;
use crate::content::Content;
use crate::content::kinds::creature::DmgKind;
use crate::content::kinds::item::ShootsDef;
use crate::event::{Event, Sink};
use crate::gear;
use crate::ids::InstanceId;
use crate::luck::{SWING_DRAWS, draws, ppb_hit};
use crate::rarity;
use crate::save::dto::TimerDto;
use crate::state::{Rarity, Stack, StackKey, World};
use crate::units::{Chance, Ql};

/// How long a foe takes to come near, in steps: four seconds.
pub const REACH: u32 = 4 * 60;
/// The chance an arrow shot in a fight is found again.
pub const FOUND_AGAIN: Chance = Chance(750_000_000);

/// A foe on its way, and the bow being drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volley {
    /// Until the foe is here.
    pub reach: Countdown,
    /// Until the next shot.
    pub draw: Countdown,
}

/// What the character shoots with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bow<'a> {
    /// The bow.
    pub id: InstanceId,
    /// Its quality.
    pub ql: Ql,
    /// Its rarity.
    pub rarity: Rarity,
    /// How it shoots.
    pub shoots: &'a ShootsDef,
}

/// The bow the character opens a fight with: of the owned ones the one that
/// does most in the time it takes, then the first by `Singles::of_items`.
#[must_use]
pub fn bow<'a>(content: &'a Content, world: &World) -> Option<Bow<'a>> {
    let owned = world.bank.instances.of_items(&content.uses.bows);
    let bows = owned.into_iter().filter_map(|(id, i)| {
        let shoots = content.items.get(i.item).shoots.as_ref()?;
        shoots.draw?;
        let bow = Bow {
            id,
            ql: i.ql,
            rarity: i.rarity,
            shoots,
        };
        Some((does(content, &bow, gear::picked_at(content, i)), bow))
    });
    let best = bows.reduce(|best, next| if next.0 > best.0 { next } else { best });
    best.map(|(_, bow)| bow)
}

/// What `bow` does in the time at quality `ql`, with what its tier adds, to tell the
/// best.
fn does(content: &Content, bow: &Bow<'_>, ql: Ql) -> u64 {
    let (low, high) = bow.shoots.damage;
    let by_ql = content.tuning.combat.ql_damage.at(i64::from(ql.0));
    let both = u64::from(low.0) + u64::from(high.0);
    let rare = body::more(rarity::gives::weapon(content, bow.rarity));
    let does = rare.apply(by_ql.apply(both) * 1_000);
    does / u64::from(bow.shoots.draw.unwrap_or(1).max(1))
}

/// The arrows a fight may use: not locked, no rare find, not switched off
/// ([`crate::allow`]).
fn quiver<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (StackKey, &'a Stack, &'a ShootsDef)> {
    let rule = allow::arrow(content).map(|tag| allow::rule(content, world, Taker::Bow, tag));
    let on = move |item| rule.is_none_or(|rule| !rule.fits(item) || rule.may(item));
    let stacks = world.bank.stacks_of_all(&content.uses.arrows);
    let free = stacks.filter(|(key, s)| !s.locked && key.rarity == Rarity::Common);
    free.filter_map(move |(key, s)| {
        let shoots = content.items.get(key.item).shoots.as_ref()?;
        on(key.item).then_some((key, s, shoots))
    })
}

/// The arrow shot next: the unlocked plain one that does most, then the best.
#[must_use]
pub fn arrow(content: &Content, world: &World) -> Option<StackKey> {
    let arrows = quiver(content, world).filter(|(_, s, _)| s.count > 0);
    let arrows = arrows.map(|(key, s, shoots)| {
        let (low, high) = shoots.damage;
        (low.0 + high.0, s.ql(), std::cmp::Reverse(key))
    });
    arrows.max().map(|(_, _, key)| key.0)
}

/// How many arrows the bank holds that a fight may use.
#[must_use]
pub fn arrows(content: &Content, world: &World) -> u64 {
    quiver(content, world).map(|(_, s, _)| s.count).sum()
}

/// The volley a foe that comes now is met with, if one is.
#[must_use]
pub fn open(content: &Content, world: &World) -> Option<Volley> {
    if world.settings.no_bow {
        return None;
    }
    let bow = bow(content, world)?;
    arrow(content, world)?;
    Some(Volley {
        reach: Countdown::new(REACH),
        draw: Countdown::new(bow.shoots.draw?.max(1)),
    })
}

/// The bow a fight wears: what is kept up between two foes.
#[must_use]
pub fn kept_up(content: &Content, world: &World) -> Option<InstanceId> {
    let used = !world.settings.no_bow && arrow(content, world).is_some();
    bow(content, world).filter(|_| used).map(|b| b.id)
}

/// The character's shot at `foe` with its bow and the arrow `with`.
#[must_use]
pub fn shot(content: &Content, world: &World, foe: &Foe, with: StackKey) -> Option<Swing> {
    let bow = bow(content, world)?;
    let arrow = content.items.get(with.item).shoots.as_ref()?;
    let damage = (
        Ql(bow.shoots.damage.0.0.saturating_add(arrow.damage.0.0)),
        Ql(bow.shoots.damage.1.0.saturating_add(arrow.damage.1.0)),
    );
    let pierce = (damage, DmgKind::Pierce);
    let steps = bow.shoots.draw?.max(1);
    let skill = bow.shoots.skill?;
    let shot = swing::at_foe(content, world, foe, (skill, bow.ql), pierce, steps);
    Some(swing::rarer(content, world, bow.id, shot))
}

/// Steps until the volley's next event.
pub(crate) fn next_due(volley: &Volley) -> u64 {
    u64::from(volley.reach.remaining().min(volley.draw.remaining()))
}

/// Moves its clocks.
pub(crate) fn elapse(volley: &mut Volley, n: u32) {
    volley.reach.advance(n);
    volley.draw.advance(n);
}

/// What is due in the volley: a shot, then the foe is here. Says whether the
/// foe fell.
pub(crate) fn step(
    content: &Content,
    world: &mut World,
    fight: &mut Fight,
    sink: &mut dyn Sink,
) -> bool {
    let (Some(mut volley), Some(foe)) = (fight.volley, fight.foe.as_ref()) else {
        fight.volley = None;
        return false;
    };
    if volley.draw.ready() {
        let with = arrow(content, world).filter(|_| !world.settings.no_bow);
        let shot = with.and_then(|key| Some((key, shot(content, world, foe, key)?)));
        let (Some((key, shot)), Some(bow)) = (shot, bow(content, world)) else {
            // Sold, locked or switched off since: the foe is here.
            fight.volley = None;
            return false;
        };
        let (id, skill) = (bow.id, bow.shoots.skill);
        let d = draws::<SWING_DRAWS>(&mut world.rng.combat).0;
        let hit = shot.roll(content.tuning.combat.crit_mult, [d[0], d[1], d[2], 0]);
        let kept = ppb_hit(d[3], FOUND_AGAIN);
        if !kept {
            world.bank.take(key, 1);
            sink.push(Event::Used { key, count: 1 });
        }
        sink.push(Event::Combat(CombatEvent::Shot {
            hit: hit.hit,
            crit: hit.crit,
            damage: hit.damage,
        }));
        if let Some(skill) = skill {
            let taught = (skill, foe.creature);
            swing::train(
                content,
                world,
                (shot.steps, shot.hit),
                taught,
                hit.hit,
                sink,
            );
        }
        gear::wear(content, world, id, shot.steps, sink);
        let last = arrow(content, world).is_none();
        if last {
            sink.push(Event::Combat(CombatEvent::NoArrows { item: key.item }));
        }
        if super::wounded(content, fight, hit.damage) {
            fight.volley = None;
            return true;
        }
        if last {
            fight.volley = None;
            return false;
        }
        volley.draw = Countdown::new(shot.steps);
    }
    fight.volley = (!volley.reach.ready()).then_some(volley);
    false
}

/// A volley, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolleyDto {
    /// Until the foe is here.
    pub reach: TimerDto,
    /// Until the next shot.
    pub draw: TimerDto,
}

impl VolleyDto {
    /// `volley`, saved.
    #[must_use]
    pub fn of(volley: &Volley) -> VolleyDto {
        VolleyDto {
            reach: TimerDto::of(volley.reach),
            draw: TimerDto::of(volley.draw),
        }
    }

    /// The volley back; none when a clock of it has no length or has run out.
    #[must_use]
    pub fn back(self) -> Option<Volley> {
        let volley = (self.reach.length > 0 && self.draw.length > 0).then(|| Volley {
            reach: self.reach.countdown(),
            draw: self.draw.countdown(),
        });
        volley.filter(|v| next_due(v) > 0)
    }
}
