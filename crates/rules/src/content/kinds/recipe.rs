//! Cooking recipes for the kitchen.
//! Declared by ticket 0201; filled by the kitchen ticket.

use serde::Deserialize;

/// A recipe as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawRecipe {}

/// A recipe, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecipeDef {}
