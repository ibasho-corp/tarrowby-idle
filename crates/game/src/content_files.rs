//! The content files into the rules (architecture §13.1): every `.ron`
//! under `content/` of the game's files, public and private layers alike,
//! read as text and handed to [`rules::Content::build`] in path order. A
//! problem names the file as the bundle shows it, so a private file is
//! marked; `cargo shuyi check` lists them like any bad file.
//!
//! The game passes what the rules can't know: its title, which no content
//! id or text may hold, and whether the build has private content, which
//! turns the stand-ins' warnings (an item nothing gives, a skill with no
//! action) into errors.

use std::borrow::Cow;

use rules::content::{BuildOptions, Content, ContentFile};
use shuyi::assets::bundle::NotText;
use shuyi::prelude::*;

use crate::app_info::APP;

/// The content's folder in the game's files.
// check-text: not player text, a folder
pub const DIR: &str = "content";

/// The content files' extension.
// check-text: not player text, a file extension
const EXT: &str = ".ron";

/// Builds the content of `bundle`: every problem of every file, or the
/// content.
pub fn build(bundle: &Bundle) -> Result<Content, Vec<ContentError>> {
    // check-text: not a data name, the game's title, which no content may hold
    build_without(bundle, vec![APP.name.to_owned()])
}

/// [`build`], refusing an id or a text that holds a `forbidden` term. The
/// tests hand it the other games' names, a list that must not ship.
pub fn build_without(
    bundle: &Bundle,
    forbidden: Vec<String>,
) -> Result<Content, Vec<ContentError>> {
    let mut errors: Vec<ContentError> = Vec::new();
    let mut read: Vec<(String, Cow<'static, str>)> = Vec::new();
    for path in bundle.files_under(DIR) {
        if !path.ends_with(EXT) {
            continue;
        }
        let shown = bundle.display_path(path);
        match bundle.file(path) {
            Some(text) => read.push((shown, text)),
            None => errors.push(NotText { path: shown }.into()),
        }
    }
    let files: Vec<ContentFile<'_>> = read
        .iter()
        .map(|(path, text)| ContentFile { path, text })
        .collect();
    let options = BuildOptions {
        forbidden,
        strict: read.iter().any(|(shown, _)| bundle.is_private(shown)),
        phase: 0,
    };
    match Content::build_with(&files, &options) {
        Ok(content) if errors.is_empty() => Ok(content),
        Ok(_) => Err(errors),
        Err(more) => {
            errors.extend(more);
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // check-text: not player text, test files (a table's paths are sorted)
    static GOOD: &[(&str, &[u8])] = &[
        (
            "content/a.ron",
            b"(text: {\"group.crafting\": \"Crafting\"})",
        ),
        (
            "content/b.ron",
            b"(groups: [(id: \"crafting\", sort: 2, icon: \"x\")])",
        ),
        ("en.ron", b"{}"),
    ];

    // check-text: not player text, test files
    static BAD: &[(&str, &[u8])] = &[
        (
            "content/a.ron",
            b"(groups: [(id: \"crafting\", sort: 2, icon: \"x\", hue: 1)])",
        ),
        ("content/b.ron", b"\xff\xfe"),
        (
            "content/c.ron",
            b"(text: {\"group.x\": \"The Test Title\"})",
        ),
    ];

    fn bundle(files: &'static [(&'static str, &'static [u8])]) -> Bundle {
        // check-text: not player text, a layer's name
        Bundle::new(vec![Layer::table("files", files)])
    }

    #[test]
    fn every_content_file_is_read() {
        let content = build(&bundle(GOOD)).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(content.groups.len(), 1);
        assert_eq!(content.text.len(), 1);
    }

    #[test]
    fn every_bad_file_is_reported_with_its_shown_path() {
        let errors = build(&bundle(BAD)).err().unwrap_or_default();
        let files: Vec<&str> = errors.iter().map(|e| e.file.as_str()).collect();
        // check-text: not player text, the files' shown paths
        assert_eq!(
            files,
            ["files/content/b.ron", "files/content/a.ron"],
            "{errors:?}"
        );
        assert_eq!(errors[1].line, Some(1));
    }

    #[test]
    fn the_game_builds_its_own_content() {
        let content =
            crate::stages::own(&crate::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
        for warning in &content.warnings {
            assert!(warning.warning, "{warning}");
        }
    }
}
