//! Four things the build needs from outside the code.
//!
//! The folder of the game's files the program embeds (`src/lib.rs`): `files`,
//! unless `cargo shuyi export --edition <name>` builds an edition with a
//! content root of its own (`shuyi.ron`'s `editions`), which it hands over as
//! `SHUYI_CONTENT`. A public demo built from its own folder holds none of the
//! full game's files. It is watched, so a file added to it or removed
//! rebuilds the game, as a file changed in it does.
//!
//! The folder of its private files, laid over those (the engine's ADR-0111):
//! `private/files/` of the game's folder whenever it is there (a checkout of
//! the private repository, `cargo shuyi private-assets`), else an empty
//! folder. An edition with its own content root gets the empty one too.
//!
//! The music, which the engine plays from a folder `music/` beside the
//! game, not from the files it embeds (ADR-0014): the tracks of the private
//! checkout, `private/music/`, are copied to `music/` in the game's folder
//! (git-ignored), where a game run from there, the web build and an export
//! find them. They are watched too.
//!
//! The web shell's JS plugins (storage and controllers) are functions the
//! page gives the game when it runs, not linked in: on the web the binary
//! links with `--allow-undefined`, so `rust-lld` leaves them as imports
//! (`cargo shuyi web` builds it). Not in `.cargo/config.toml`'s
//! `rustflags`: a `RUSTFLAGS` variable, as CI sets, replaces those. Only
//! on the web (`wasm32-unknown-unknown`): under WASI no page gives them.

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=SHUYI_CONTENT");
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let content = std::env::var("SHUYI_CONTENT").ok();
    let files = content.clone().unwrap_or_else(|| format!("{here}/files"));
    println!("cargo:rerun-if-changed={files}");
    println!("cargo:rustc-env=SHUYI_FILES={files}");
    let root = Path::new(&here).join("../..");
    let private = content.is_none().then(|| private_files(&root)).flatten();
    let music = root.join("private/music");
    if private.is_some() && music.is_dir() {
        println!("cargo:rerun-if-changed={}", music.display());
        lay_music(&music, &root.join("music"));
    }
    let private = private.unwrap_or_else(no_private_files);
    println!("cargo:rustc-env=SHUYI_PRIVATE_FILES={}", private.display());
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH");
    let os = std::env::var("CARGO_CFG_TARGET_OS");
    if arch.as_deref() == Ok("wasm32") && os.as_deref() == Ok("unknown") {
        println!("cargo:rustc-link-arg=--allow-undefined");
    }
}

/// The checkout's `private/files/`, watched, if it is there. Else it watches
/// what a checkout made later changes: the checkout's index, or the folder
/// `private/` (made empty when the game has a pin, for `cargo shuyi
/// private-assets` to clone into). A watched path that doesn't exist would
/// rebuild the crate on every build.
fn private_files(root: &Path) -> Option<PathBuf> {
    let checkout = root.join("private");
    let files = checkout.join("files");
    if files.is_dir() {
        println!("cargo:rerun-if-changed={}", files.display());
        return Some(files);
    }
    let index = checkout.join(".git/index");
    if index.is_file() {
        println!("cargo:rerun-if-changed={}", index.display());
    } else if checkout.is_dir()
        || (root.join("private.rev").is_file() && std::fs::create_dir_all(&checkout).is_ok())
    {
        println!("cargo:rerun-if-changed={}", checkout.display());
    }
    None
}

/// Makes `to` hold the tracks of `from` and no other: a track whose size
/// and time say it is there already is left. A copy that fails is a warning,
/// and the game plays without that track.
fn lay_music(from: &Path, to: &Path) {
    let tracks = |dir: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let ogg = |path: &PathBuf| path.extension().is_some_and(|e| e == "ogg");
        entries.map(|entry| entry.path()).filter(ogg).collect()
    };
    let wanted = tracks(from);
    for old in tracks(to) {
        if !wanted.iter().any(|w| w.file_name() == old.file_name()) {
            let _ = std::fs::remove_file(old);
        }
    }
    for track in wanted {
        let Some(name) = track.file_name() else {
            continue;
        };
        let copy = to.join(name);
        let made = |path: &Path| {
            let meta = std::fs::metadata(path).ok()?;
            Some((meta.len(), meta.modified().ok()?))
        };
        let same = made(&track)
            .zip(made(&copy))
            .is_some_and(|(new, old)| new.0 == old.0 && new.1 <= old.1);
        if same {
            continue;
        }
        let copied = std::fs::create_dir_all(to).and_then(|()| std::fs::copy(&track, &copy));
        if let Err(e) = copied {
            println!("cargo:warning=music: {}: {e}", copy.display());
        }
    }
}

/// An empty folder of the build's own: a `shuyi::files!` path must exist.
fn no_private_files() -> PathBuf {
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    let empty = Path::new(&out).join("no-private-files");
    let _ = std::fs::create_dir_all(&empty);
    empty
}
