//! Blood draughts (ticket 0395): one drunk helps one skill for a while of
//! work in it.
//!
//! The ground only: what is drunk is saved and its modifiers count, but
//! nothing can be drunk yet. Ticket 0395 fills [`apply`] and [`HOOKS`].

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::event::Sink;
use crate::ids::{ItemId, SkillId};
use crate::mods::{Modifier, RawModifier};
use crate::refusal::Refusal;
use crate::save::dto::{BuffsDto, Loader, TimerDto};
use crate::sim::Sim;
use crate::state::World;
use crate::time::Hooks;
use crate::units::{Dec, Steps};

/// What the player asks of draughts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraughtCmd {
    /// Drinks one, in place of the one at work.
    Drink(ItemId),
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

/// Applies `cmd`: nothing can be drunk yet.
pub(crate) fn apply(_sim: &mut Sim, cmd: &DraughtCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match cmd {
        DraughtCmd::Drink(_) => Err(Refusal::NotYet),
    }
}

/// This system's clock in the time loop.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;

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
