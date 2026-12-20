//! The built content (`docs/architecture.md` §6, §11): every `.ron` under
//! `files/content/` parsed, merged, expanded, resolved to dense ids and
//! validated, then never changed. Declared by ticket 0201; ticket 0203
//! builds it.

pub mod expand;
pub mod fixtures;
pub mod kinds;
pub mod pack;
pub mod validate;

pub use kinds::tuning::Tuning;
pub use pack::Pack;
/// A problem in a content file, with its file and line.
pub use shuyi_assets::ContentError;

/// One content file handed to the rules: its path and its text (the rules
/// read no files).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentFile<'a> {
    /// The path, from the files' root (`content/tree/skills.ron`).
    pub path: &'a str,
    /// The file's text.
    pub text: &'a str,
}

/// The built content: immutable once built, shared as `Arc<Content>`.
#[derive(Debug, Default)]
pub struct Content {
    /// Every system's numbers.
    pub tuning: Tuning,
}
