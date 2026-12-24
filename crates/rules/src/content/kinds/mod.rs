//! One file per content kind: its raw shape (`Raw…`, as content writes it)
//! and its built row (`…Def`, resolved to dense ids). Each is filled by its
//! system's ticket (`docs/architecture.md` §2.1, §6, §11).

pub mod action;
pub mod animal;
pub mod area;
pub mod casket;
pub mod char;
pub mod creature;
pub mod crop;
pub mod improve;
pub mod item;
pub mod loot;
pub mod material;
pub mod page;
pub mod pet;
pub mod project;
pub mod recipe;
pub mod road;
pub mod shop;
pub mod skill;
pub mod track;
pub mod tuning;
