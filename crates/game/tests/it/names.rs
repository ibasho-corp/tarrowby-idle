//! No other game's name ships (ADR-0010). The names are in `deny.ron`
//! beside these tests, not among the game's files, which are packed whole:
//! a list there would put every name in the package.

use shuyi::prelude::Bundle;

/// The other games themselves: these are looked for in every file.
const GAMES: [&str; 2] = ["wurm", "melvor"];

/// The names no content may hold.
fn denied() -> Vec<String> {
    ron::from_str(include_str!("../deny.ron")).unwrap_or_else(|e| panic!("deny.ron: {e}"))
}

/// The games' names in `bytes`, in any case. In a file that isn't text,
/// only a run of letters and signs counts: four bytes of a picture's data
/// can spell anything.
fn games_in(bytes: &[u8]) -> Vec<&'static str> {
    let binary = std::str::from_utf8(bytes).is_err();
    let least = if binary { 8 } else { 1 };
    let words: Vec<String> = bytes
        .split(|b| binary && !(b' '..=b'~').contains(b))
        .filter(|run| run.len() >= least)
        .map(|run| String::from_utf8_lossy(run).to_lowercase())
        .collect();
    GAMES
        .into_iter()
        .filter(|game| words.iter().any(|w| w.contains(game)))
        .collect()
}

/// The game's files as they ship: the public ones, and the private ones
/// over them when they are checked out.
fn shipped() -> Bundle {
    game::game().bundle()
}

#[test]
fn no_shipped_file_names_another_game() {
    let bundle = shipped();
    let paths = bundle.files_under("");
    assert!(paths.contains(&"content/improve.ron"), "{}", paths.len());
    let mut found = Vec::new();
    for path in paths {
        let Some(bytes) = bundle.bytes(path) else {
            panic!("{path} is listed and not there");
        };
        for game in games_in(&bytes)
            .into_iter()
            .chain(games_in(path.as_bytes()))
        {
            found.push(format!("{}: {game}", bundle.display_path(path)));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn no_content_holds_a_denied_name() {
    let denied = denied();
    assert!(denied.len() > 100, "{}", denied.len());
    if let Err(errors) = game::content_files::build_without(&shipped(), denied) {
        panic!("{errors:#?}");
    }
}

/// The game's own words, by key.
fn own_words() -> std::collections::BTreeMap<String, String> {
    let words = shipped()
        .bytes("en.ron")
        .unwrap_or_else(|| panic!("no words"));
    ron::de::from_bytes(&words).unwrap_or_else(|e| panic!("en.ron: {e}"))
}

/// Each stands alone, in a notice and on its page (naming.md §5).
#[test]
fn why_something_cant_be_done_is_a_sentence_of_its_own() {
    let words = own_words();
    let refused = words.iter().filter(|(key, _)| key.starts_with("refused."));
    let small: Vec<_> = refused
        .filter(|(_, words)| words.starts_with(char::is_lowercase))
        .collect();
    assert!(small.is_empty(), "{small:#?}");
}

#[test]
fn a_name_is_found_in_any_case_and_file() {
    assert_eq!(games_in(b"// after WURMpedia"), ["wurm"]);
    assert_eq!(games_in(b"\x89PNG\xff\0Made like Melvor's\0"), ["melvor"]);
    assert_eq!(games_in(b"\xff\x02wurm\x01"), [""; 0]);
    assert_eq!(games_in(b"a worm"), [""; 0]);
}

/// Nick, ticket 0382: a list of places where one after the other is an `Old`
/// something reads as one place. What is gathered (a birch, an ore) is no
/// place: only what is walked for its finds.
#[test]
fn no_two_places_of_a_list_start_with_the_same_word() {
    let content = game::stages::own(&shipped()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut seen = std::collections::BTreeMap::new();
    for (_, def) in content.actions.iter().filter(|(_, def)| def.only_finds()) {
        let name = &content.text[&format!("action.{}", def.id)];
        let first = name.split(' ').next().unwrap_or(name).to_lowercase();
        if let Some(other) = seen.insert((def.skill, first), name) {
            panic!("{other} and {name}");
        }
    }
    let areas = content.areas.iter();
    let areas = areas.map(|(_, area)| &content.text[&format!("area.{}", area.id)]);
    let first = areas.map(|name| name.split(' ').next().unwrap_or(name));
    let mut first: Vec<&str> = first.filter(|w| *w != "The").collect();
    first.sort_unstable();
    let all = first.len();
    first.dedup();
    assert_eq!(first.len(), all, "{first:?}");
}
