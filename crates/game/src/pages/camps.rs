//! Goblin camps on the Combat page (tickets 0332 and 0312): the camp that
//! waits or is being cleared, the chests held, and the camps' news.
//!
//! The ground only: every place that shows camps asks here, and there is
//! nothing to show yet. The painter is `skin/glyph/camps.rs`.

use rules::away::AwayReport;
use rules::{Event, Sim};
use serde::Serialize;
use shuyi::ui::frame::Hit;

use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::text::Text;

/// What the page shows of camps, over the creatures of the place shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CampView {}

/// The camp that waits or is fought, and the chests held; none with neither.
pub fn build(_sim: &Sim, _text: &Text<'_>, _fmt: &Fmt) -> Option<CampView> {
    None
}

/// What a click on `hit` asks of the camp, if it is the camp's.
pub fn input(_view: &CampView, _hit: Hit) -> Option<Intent> {
    None
}

/// What `event` is in words, with its icon.
pub fn news(_event: &Event, _sim: &Sim, _text: &Text<'_>) -> Option<(String, String)> {
    None
}

/// The away report's lines on camps.
pub fn told(_report: &AwayReport, _sim: &Sim, _text: &Text<'_>) -> Vec<String> {
    Vec::new()
}
