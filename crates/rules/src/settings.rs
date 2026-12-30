//! The player's toggles the rules read (`docs/architecture.md` §7.1,
//! `PlaySettings`). Ticket 0204 adds the pins of tag inputs; the body and
//! buffs systems add their own toggles here.

use serde::{Deserialize, Serialize};

use crate::allow::{self, Allow, Taker};
use crate::autosell::{self, AutoSell};
use crate::buffs;
use crate::content::Content;
use crate::content::kinds::action::{ActionKind, Input};
use crate::event::Sink;
use crate::gear::pick::{self, ToolPick};
use crate::ids::{ActionId, ItemId, SkillId, TagId, ToolKind};
use crate::improve;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Pick, StackKey};
use crate::units::BANDS;
use crate::veins;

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
    /// Which units `action` takes first, or that it takes those of one quality
    /// band only.
    Pick {
        /// The action: one that [`picks`].
        action: ActionId,
        /// Which units.
        pick: Pick,
    },
    /// Says what may be used where any of a kind is taken ([`crate::allow`]).
    Allow {
        /// Who takes it.
        taker: Taker,
        /// Any of what.
        tag: TagId,
        /// What changes.
        what: Allow,
    },
    /// Keeps Rested for later, or uses it again.
    KeepRested(bool),
    /// Brings what the character uses back to its best as it works, or not.
    Upkeep(bool),
    /// Mines veins as they are found, or leaves them for the player.
    MineVeins(bool),
    /// Looks for the ore an action mines at the rock face, or not.
    Look {
        /// The action.
        action: ActionId,
        /// Looked for or not.
        on: bool,
    },
    /// Cuts up corpses between fights, or not.
    Butcher(bool),
    /// Opens fights with the bow, or not.
    Bow(bool),
    /// Sells what a recipe makes as it is made, or not ([`crate::autosell`]).
    AutoSell {
        /// The recipe.
        action: ActionId,
        /// What changes.
        what: AutoSell,
    },
    /// Says which tool of a kind is used ([`crate::gear::pick`]).
    Tool {
        /// The kind.
        kind: ToolKind,
        /// For whose work; for all, over every skill's own, with `None`.
        skill: Option<SkillId>,
        /// Which one: `None` goes back to the pick for all work, or for all
        /// work to the best one.
        pick: Option<ToolPick>,
    },
}

/// Whether the player chooses which units `action` takes: it makes, burns,
/// builds or upgrades with materials that stack. What feeds a gathering or a
/// prayer changes nothing by its quality: there the worst go first.
#[must_use]
pub fn picks(content: &Content, action: ActionId) -> bool {
    let def = content.actions.get(action);
    match def.kind {
        ActionKind::Improve => true,
        ActionKind::Make | ActionKind::Burn | ActionKind::Build => {
            let of_project = def.project.map(|p| &content.projects.get(p).parts);
            let of_project = of_project.into_iter().flatten().flat_map(|p| &p.inputs);
            let stacks = |item: ItemId| content.items.get(item).stack;
            def.inputs
                .iter()
                .chain(of_project)
                .any(|input| match input {
                    Input::Item { item, .. } => stacks(*item),
                    Input::Tag { tag, .. } => {
                        let of = content.items_with_tag.get(tag).into_iter().flatten();
                        of.copied().any(stacks)
                    }
                })
        }
        _ => false,
    }
}

/// Applies `cmd`. An action, tag or stack that doesn't fit is `Unknown`.
pub(crate) fn apply(sim: &mut Sim, cmd: &SettingCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        SettingCmd::Allow { taker, tag, what } => allow::apply(sim, (taker, tag), what),
        SettingCmd::Tool { kind, skill, pick } => pick::apply(sim, (kind, skill), pick),
        SettingCmd::AutoSell { action, what } => autosell::apply(sim, action, what, sink),
        SettingCmd::KeepRested(on) => {
            buffs::keep(&mut sim.world, on);
            Ok(())
        }
        SettingCmd::Upkeep(on) => {
            sim.world.settings.no_upkeep = !on;
            Ok(())
        }
        SettingCmd::Pick { action, pick } => {
            let content = &sim.content;
            let known = action.0 < content.actions.len() && picks(content, action);
            let band = !matches!(pick, Pick::Only(band) if usize::from(band.0) >= BANDS);
            if !known || !band {
                return Err(Refusal::Unknown);
            }
            // Work goes from one road to the next: they share it.
            let same = crate::roads::same_grade(content, action);
            let picks = &mut sim.world.settings.picks;
            for action in same.into_iter().chain([action]) {
                if pick == Pick::default() {
                    picks.remove(&action);
                } else {
                    picks.insert(action, pick);
                }
            }
            Ok(())
        }
        SettingCmd::MineVeins(on) => {
            sim.world.veins.leave = !on;
            Ok(())
        }
        SettingCmd::Look { action, on } => {
            let content = std::sync::Arc::clone(&sim.content);
            let known = veins::look(&content, &mut sim.world, action, on);
            known.then_some(()).ok_or(Refusal::Unknown)
        }
        SettingCmd::Butcher(on) => {
            sim.world.settings.no_butcher = !on;
            Ok(())
        }
        SettingCmd::Bow(on) => {
            sim.world.settings.no_bow = !on;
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
