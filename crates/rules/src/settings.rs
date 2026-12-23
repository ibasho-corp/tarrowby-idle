//! The player's toggles the rules read (`docs/architecture.md` §7.1,
//! `PlaySettings`). Ticket 0204 adds the pins of tag inputs; the body and
//! buffs systems add their own toggles here.

use serde::{Deserialize, Serialize};

use crate::buffs;
use crate::content::kinds::action::Input;
use crate::event::Sink;
use crate::ids::{ActionId, TagId};
use crate::improve;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::StackKey;

/// What the player sets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingCmd {
    /// Pins the stack `action`'s input of `tag` takes (while it qualifies),
    /// or clears the pin with `None`.
    Pin {
        /// The action.
        action: ActionId,
        /// One of its tag inputs.
        tag: TagId,
        /// A stack of an item with that tag, or `None` to clear.
        stack: Option<StackKey>,
    },
    /// Keeps Rested for later, or uses it again.
    KeepRested(bool),
    /// Brings what the character uses back to its best as it works, or not.
    Upkeep(bool),
}

/// Applies `cmd`. An action, tag or stack that doesn't fit is `Unknown`.
pub(crate) fn apply(sim: &mut Sim, cmd: &SettingCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        SettingCmd::KeepRested(on) => {
            buffs::keep(&mut sim.world, on);
            Ok(())
        }
        SettingCmd::Upkeep(on) => {
            sim.world.settings.no_upkeep = !on;
            Ok(())
        }
        SettingCmd::Pin { action, tag, stack } => {
            let content = &sim.content;
            if action.0 >= content.actions.len() {
                return Err(Refusal::Unknown);
            }
            let takes_tag = content
                .actions
                .get(action)
                .inputs
                .iter()
                .any(|i| matches!(i, Input::Tag { tag: t, .. } if *t == tag));
            if !takes_tag && !improve::takes(content, action, tag) {
                return Err(Refusal::Unknown);
            }
            let pins = &mut sim.world.settings.pins;
            match stack {
                Some(key) => {
                    let tagged = key.item.0 < content.items.len()
                        && content.items.get(key.item).tags.contains(&tag);
                    if !tagged {
                        return Err(Refusal::Unknown);
                    }
                    pins.entry(action).or_default().insert(tag, key);
                }
                None => {
                    if let Some(of_action) = pins.get_mut(&action) {
                        of_action.remove(&tag);
                        if of_action.is_empty() {
                            pins.remove(&action);
                        }
                    }
                }
            }
            Ok(())
        }
    }
}
