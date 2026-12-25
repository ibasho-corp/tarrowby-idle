//! Blood draughts (ticket 0395): one drunk helps one skill for a while of
//! work in it, and waits while anything else is done.
//!
//! One is at work at a time. Another of the same kind adds its time to it;
//! one of another kind takes its place, and what was left of it is lost: the
//! page asks before that. Its clock runs only in its skill's own work
//! (`pets::at_work`), so a night of other things costs nothing of it.

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::event::{Event, Sink};
use crate::ids::{ItemId, SkillId};
use crate::mods::{Modifier, RawModifier};
use crate::pets;
use crate::rarity;
use crate::refusal::Refusal;
use crate::save::dto::{BuffsDto, Loader, TimerDto};
use crate::sim::Sim;
use crate::state::{StackKey, World};
use crate::time::Hooks;
use crate::units::{Dec, Steps};

/// The text key of a draught that can't be drunk because it is locked.
pub const REFUSED_LOCKED: &str = "refused.draught_locked";

/// What the player asks of draughts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraughtCmd {
    /// Drinks one: more time of the same kind, or in place of the one at work.
    Drink(StackKey),
}

/// What happened with a draught.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum DraughtEvent {
    /// One was drunk.
    Drunk {
        /// Which.
        item: ItemId,
    },
    /// The one at work is used up.
    Over {
        /// Which.
        item: ItemId,
    },
}

/// The draught at work (`World.buffs.draught`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draught {
    /// Which.
    pub item: ItemId,
    /// The work in its skill it still helps.
    pub left: Countdown,
}

/// An item's draught part as content writes it:
/// `draught: (skill: "mining", lasts: "12h", mods: [(target: Effective(Skill("mining")), op: Add("8"))])`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawDraught {
    /// The skill whose work it runs in.
    pub skill: String,
    /// How long it lasts.
    pub lasts: Dec<Steps>,
    /// What it gives.
    pub mods: Vec<RawModifier>,
}

/// An item's draught part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraughtDef {
    /// The skill whose work it runs in.
    pub skill: SkillId,
    /// How long it lasts, in steps (at least 1).
    pub lasts: u32,
    /// What it gives.
    pub mods: Vec<Modifier>,
}

/// Builds `raw`.
pub fn resolve(raw: &RawDraught, at: &Origin, cx: &mut Cx) -> DraughtDef {
    DraughtDef {
        skill: cx.skill(at, &raw.skill),
        lasts: raw.lasts.0.clamp_u32().max(1),
        mods: cx.mods(at, &raw.mods),
    }
}

/// How long one of `key` helps: a rare one longer, as a rare meal gives more.
#[must_use]
pub fn lasts(content: &Content, key: StackKey) -> Option<u32> {
    let def = content.items.get(key.item).draught.as_ref()?;
    let (more, _) = rarity::gives::meal(content, key.rarity);
    Some(Steps(more.apply(def.lasts.into())).clamp_u32().max(1))
}

/// Applies `cmd`: `Unknown` for what is no draught or isn't held.
pub(crate) fn apply(sim: &mut Sim, cmd: &DraughtCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let DraughtCmd::Drink(key) = *cmd;
    let item = key.item;
    if item.0 >= sim.content.items.len() {
        return Err(Refusal::Unknown);
    }
    let lasts = lasts(&sim.content, key).ok_or(Refusal::Unknown)?;
    let world = &mut sim.world;
    let stack = world.bank.stack(key).filter(|s| s.count > 0);
    if stack.ok_or(Refusal::Unknown)?.locked {
        return Err(Refusal::Rule(REFUSED_LOCKED));
    }
    let same = world.buffs.draught.filter(|d| d.item == item);
    let left = same.map_or(0, |d| d.left.remaining());
    world.bank.take(key, 1);
    sink.push(Event::Used { key, count: 1 });
    let left = Countdown::new(left.saturating_add(lasts));
    world.buffs.draught = Some(Draught { item, left });
    sink.push(Event::Draught(DraughtEvent::Drunk { item }));
    Ok(())
}

/// The time left of the draught at work, if its skill is being worked.
fn runs(sim: &Sim) -> Option<u32> {
    let draught = sim.world.buffs.draught?;
    let def = sim.content.items.get(draught.item).draught.as_ref()?;
    let at = pets::at_work(&sim.content, &sim.world);
    (at == Some(def.skill)).then(|| draught.left.remaining())
}

/// This system's clock in the time loop: the draught at work running out.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due: |sim| runs(sim).map_or(u64::MAX, u64::from),
    elapse: |sim, n| {
        if runs(sim).is_some()
            && let Some(draught) = &mut sim.world.buffs.draught
        {
            draught.left.advance(Steps(n).clamp_u32());
        }
    },
    fire: |sim, sink| {
        if let Some(Draught { item, .. }) = sim.world.buffs.draught.take() {
            sink.push(Event::Draught(DraughtEvent::Over { item }));
        }
    },
};

/// What the draught at work gives: a source of `mods::lasting`.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
    let item = world.buffs.draught.map(|d| content.items.get(d.item));
    let def = item.and_then(|item| item.draught.as_ref());
    def.into_iter().flat_map(|d| &d.mods).map(|m| (m, 1))
}

/// [`Draught`], saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraughtDto {
    /// The item id.
    pub item: String,
    /// The work it still helps.
    pub left: TimerDto,
}

impl DraughtDto {
    /// `draught`, saved.
    #[must_use]
    pub fn of(draught: &Draught, content: &Content) -> DraughtDto {
        DraughtDto {
            item: content.items.names.name(draught.item).to_owned(),
            left: TimerDto::of(draught.left),
        }
    }

    /// The draught back; one this content doesn't have is kept as an orphan,
    /// and none is one that has run out.
    pub fn back(self, load: &mut Loader<'_>) -> Option<Draught> {
        let left = self.left.countdown();
        let Some(item) = load.item(&self.item) else {
            load.orphan(format!("draught:{}", self.item), &self.left);
            return None;
        };
        (left.remaining() > 0).then_some(Draught { item, left })
    }
}

/// Puts the draught of the item `id` an earlier load didn't know back, if none
/// is at work.
pub(crate) fn adopt(buffs: &mut BuffsDto, id: &str, text: &str) -> bool {
    let left = ron::from_str::<TimerDto>(text);
    left.is_ok_and(|left| {
        let free = buffs.draught.is_none();
        if free {
            let item = id.to_owned();
            buffs.draught = Some(DraughtDto { item, left });
        }
        free
    })
}
