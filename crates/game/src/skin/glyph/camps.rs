//! The painter of goblin camps on the Combat page (tickets 0332 and 0312,
//! `pages/camps.rs`).
//!
//! The ground only: it paints nothing yet.

use shuyi::ui::frame::PxRect;

use crate::pages::camps::CampView;
use crate::skin::Kit;

/// The camp and the chests at the top of `r`, over the place's creatures; says
/// how high they are.
pub fn paint(_kit: &mut Kit<'_>, _camp: &CampView, _r: PxRect) -> i32 {
    0
}

/// The mark of a camp on its place's picture `at` on the path.
pub fn on_path(_kit: &mut Kit<'_>, _at: PxRect) {}
