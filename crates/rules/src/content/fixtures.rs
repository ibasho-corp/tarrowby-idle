//! Content built in code for the rules' tests, which never read files.
//! Ticket 0203 fills `tiny`; system tickets grow it, append-only.

use std::sync::Arc;

use super::Content;

/// A tiny content for tests: empty until ticket 0203 fills it.
#[must_use]
pub fn tiny() -> Arc<Content> {
    Arc::new(Content::default())
}
