//! What brings a worn thing back to its best, in words (ticket 0231). The
//! Upgrade tab of a workbench page, which raises a thing past its best, comes
//! with ticket 0221.

use rules::content::Content;
use rules::ids::TagId;

use crate::text::Text;

/// What `tag` is, in a sentence: `fat or oil`.
pub fn stuff(content: &Content, tag: TagId, text: &Text<'_>) -> String {
    text.get(&format!("tag.{}.some", content.tags.name(tag)))
}
