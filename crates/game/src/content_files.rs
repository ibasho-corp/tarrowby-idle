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
use std::sync::{Mutex, PoisonError};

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

/// The files a content is built from: the path each is shown by, and its text.
type Files = Vec<(String, Cow<'static, str>)>;

/// A content built, and the files it came from.
struct Kept(Mutex<Option<(Files, Content)>>);

impl Kept {
    /// What it kept if every file of `bundle` is still the same, else
    /// [`build`]'s answer, kept if it is a content. A copy each time, never
    /// the same one: a content of its own is how the skin and an open world
    /// tell one game's files from another's.
    fn get(&self, bundle: &Bundle) -> Result<Content, Vec<ContentError>> {
        let (files, bad) = read(bundle);
        if !bad.is_empty() {
            return build(bundle);
        }
        // Held while it builds: who asks meanwhile waits for this one.
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, content)) = kept.as_ref().filter(|(from, _)| *from == files) {
            return Ok(content.clone());
        }
        let content = build(bundle)?;
        *kept = Some((files, content.clone()));
        Ok(content)
    }
}

/// [`build`], or what it built last if the files are the same: a game opened
/// again in one process (each of the tests' Harnesses) doesn't read and
/// check them all again.
pub fn build_once(bundle: &Bundle) -> Result<Content, Vec<ContentError>> {
    static LAST: Kept = Kept(Mutex::new(None));
    LAST.get(bundle)
}

/// Every content file of `bundle`, in path order, and those that aren't text.
fn read(bundle: &Bundle) -> (Files, Vec<ContentError>) {
    let mut errors: Vec<ContentError> = Vec::new();
    let mut read: Files = Vec::new();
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
    (read, errors)
}

/// [`build`], refusing an id or a text that holds a `forbidden` term. The
/// tests hand it the other games' names, a list that must not ship.
pub fn build_without(
    bundle: &Bundle,
    forbidden: Vec<String>,
) -> Result<Content, Vec<ContentError>> {
    let (read, mut errors) = read(bundle);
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
    fn a_content_is_built_again_only_when_a_file_changed() {
        // check-text: not player text, test files
        static OTHER: &[(&str, &[u8])] = &[(
            "content/a.ron",
            b"(text: {\"group.x\": \"X\", \"group.y\": \"Y\"})",
        )];
        let kept = Kept(Mutex::new(None));
        let get = |files| kept.get(&bundle(files));
        let texts = |files| get(files).map_or(0, |c| c.text.len());
        assert_eq!((texts(GOOD), texts(GOOD)), (1, 1));
        let from = |files| {
            let kept = kept.0.lock().unwrap_or_else(PoisonError::into_inner);
            let (files, _) = read(&bundle(files));
            kept.as_ref().is_some_and(|(from, _)| *from == files)
        };
        assert!(from(GOOD) && !from(OTHER));
        assert_eq!(texts(OTHER), 2);
        assert!(from(OTHER) && !from(GOOD));
        // One more file that isn't text is told of, though the rest is as kept.
        // check-text: not player text, a test's names
        let more = Layer::table("more", &[("content/c.ron", b"\xff\xfe")]);
        let mut with = vec![Layer::table("files", OTHER)];
        with.push(more);
        assert!(kept.get(&Bundle::new(with)).is_err());
        // Bad files say so each time, whatever was kept.
        for _ in 0..2 {
            assert_eq!(get(BAD).err().unwrap_or_default().len(), 2);
        }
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
        // The stand-ins too: a build of them alone only warns of it.
        let early = rules::content::opens::early(&content);
        assert!(early.is_empty(), "opens before what it needs: {early:#?}");
    }
}
