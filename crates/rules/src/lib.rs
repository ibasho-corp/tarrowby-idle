//! The game's rules, pure and deterministic over the engine's
//! [`TurnRules`](shuyi_core::TurnRules): skills, items, actions, the bank,
//! combat and the passive systems, moved only by [`Command`]s. Time is a
//! command too (`Advance`, `Away`, `CatchUp`), so the same seed and the same
//! commands always give the same game, live or away.
//!
//! The shape of every file here is `docs/architecture.md` §2.1; ticket 0201
//! declared each one as a compiling stub (§3), and each later ticket fills
//! its own.
#![cfg_attr(not(test), deny(clippy::float_arithmetic))]

pub mod units;

pub mod ids;
pub mod loot;
pub mod luck;

pub mod content;

pub mod command;
pub mod event;
pub mod refusal;
pub mod sim;
pub mod state;
pub(crate) mod time;

pub mod allow;
pub mod autosell;
pub mod away;
pub mod bank_cmd;
pub mod body;
pub mod buffs;
pub mod bundle;
pub mod butchery;
pub mod caskets;
#[cfg(feature = "cheats")]
pub mod cheat;
pub mod choice;
pub mod combat;
pub mod draughts;
pub mod farm;
pub mod fed;
pub mod fires;
pub mod gear;
pub mod ghosts;
pub mod grove;
pub mod hold;
pub mod home;
pub mod hunt;
pub mod improve;
pub mod in_use;
pub mod kitchen;
pub mod lessons;
pub mod medicine;
pub mod mods;
pub mod pets;
pub mod projects;
pub mod queue;
pub mod ranch;
pub mod rarity;
pub mod records;
pub mod roads;
pub mod settings;
pub mod shelf;
pub mod shop;
pub mod tales;
pub mod tracks;
pub mod trade;
pub mod trail;
pub mod veins;
pub mod wardrobe;
pub mod work;

pub mod bots;
pub mod save;

pub use command::{Command, Holding};
pub use content::Content;
pub use event::{Event, Sink, StopReason, VecSink};
pub use ids::*;
pub use refusal::Refusal;
pub use sim::{Never, Sim};
pub use state::World;
pub use units::{Chance, Coins, Grams, Mult, Power, Pts, Ql, Steps, Worth};
