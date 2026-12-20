//! Shops and their offers.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A shop as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawShop {}

/// A shop, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShopDef {}
