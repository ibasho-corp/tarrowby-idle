//! Commands: the only way the world changes (`docs/architecture.md` §7.3).
//! Every variant is declared here from the start; each system's sub-enum is
//! empty until its ticket fills it.

use serde::{Deserialize, Serialize};

use crate::ids::{ActionId, InstanceId};
use crate::state::{StackKey, Until};
use crate::{
    bank_cmd, body, combat, farm, gear, kitchen, projects, queue, ranch, settings, shop, tracks,
};

/// What the player (or the game, for time) asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Live play: this many steps pass.
    Advance {
        /// Steps to simulate.
        steps: u32,
    },
    /// Time the game did not run: opens an away run (capped by the rules).
    Away {
        /// Wall seconds away.
        seconds: u64,
    },
    /// Simulates up to this many steps of the open away run.
    CatchUp {
        /// Steps to simulate.
        steps: u32,
    },
    /// Starts an action.
    Start {
        /// The action.
        action: ActionId,
        /// The item it works on (improve, repair, enchant).
        target: Option<InstanceId>,
        /// When it stops by itself.
        until: Until,
    },
    /// Stops what the character is doing.
    Stop,
    /// Selling, locking, splitting in the bank.
    Bank(bank_cmd::BankCmd),
    /// Equipping and unequipping.
    Gear(gear::GearCmd),
    /// Buying.
    Shop(shop::ShopCmd),
    /// Eating and larder rules.
    Body(body::BodyCmd),
    /// Work orders.
    Queue(queue::QueueCmd),
    /// Fighting.
    Fight(combat::FightCmd),
    /// Stations and assemblies.
    Project(projects::ProjectCmd),
    /// Plots.
    Farm(farm::FarmCmd),
    /// Pens and animals.
    Ranch(ranch::RanchCmd),
    /// Tracks.
    Track(tracks::TrackCmd),
    /// The kitchen.
    Kitchen(kitchen::KitchenCmd),
    /// The player's toggles the rules read.
    Setting(settings::SettingCmd),
    /// Tests, play.ron and the tools only.
    #[cfg(feature = "cheats")]
    Cheat(crate::cheat::CheatCmd),
}

/// Something the bank holds: a stack or an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Holding {
    /// A stack.
    Stack(StackKey),
    /// An instance.
    Instance(InstanceId),
}
