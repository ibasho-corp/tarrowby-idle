//! No other game's name ships (ADR-0010). The names are in `deny.ron`
//! beside these tests, not among the game's files, which are packed whole:
//! a list there would put every name in the package. And all a player reads is
//! in American English.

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

/// A key written twice in one file keeps only its last words, and says nothing.
#[test]
fn no_words_are_written_twice() {
    let bundle = shipped();
    let texts = bundle.files_under("content/text");
    let texts = texts.into_iter().chain(std::iter::once("en.ron"));
    let mut files = 0;
    for path in texts {
        let words = bundle.bytes(path).unwrap_or_else(|| panic!("no {path}"));
        let words = String::from_utf8_lossy(&words).into_owned();
        let mut seen = std::collections::BTreeSet::new();
        for line in words.lines() {
            let key = line.trim_start().strip_prefix('"');
            let Some((key, _)) = key.and_then(|k| k.split_once("\":")) else {
                continue;
            };
            assert!(seen.insert(key.to_owned()), "{path}: {key}");
        }
        files += 1;
    }
    assert!(files > 0);
}

/// "Out of iron lump" is no English, and what a text names may be one thing or a mass:
/// "no iron lump left" and "no wool left" both are.
#[test]
fn nothing_named_runs_out_of() {
    let words = own_words();
    let said = |words: &String| words.to_lowercase().contains("out of {");
    let wrong: Vec<_> = words.iter().filter(|(_, words)| said(words)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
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

/// British spellings and words, each the start of one or a whole one (with a
/// space after it). `spelt` is a grain, and `pease pudding` a dish.
const BRITISH: &str = "armour colour flavour harbour honour favour labour \
    neighbour humour rumour vapour odour savour parlour vigour behaviour \
    splendour endeavour smoulder mould plough grey centre metre litre fibre \
    theatre sombre lustre defence offence pretence licence practise cosy tyre \
    kerb storey draught cheque catalogue programme towards_ afterwards_ \
    backwards_ forwards_ upwards_ downwards_ whilst_ amongst_ learnt_ dreamt_ \
    leant_ leapt_ spoilt_ travelled travelling traveller cancelled cancelling \
    jeweller jewelled marvellous labelled levelled modelled woollen skilful \
    wilful fulfil_ fulfils_ enrol_ aluminium sceptic pyjama devilled ochre \
    organis recognis realis specialise customis minimis maximis optimis \
    apologis summaris analyse paralyse biscuit beetroot courgette aubergine \
    swede sultana treacle gammon rasher rubbish fortnight mince_ minced_meat \
    plait broad_bean lucerne maize \
    round_the_ round_you_ round_your_ round_it_";

/// The names that keep a British spelling: a great beast's, and a goose's.
const PROPER: [&str; 2] = ["grey matriarch", "greylag"];

/// What of [`BRITISH`] is in `text`.
fn british(text: &str) -> Vec<String> {
    let mut text = text.to_lowercase();
    for name in PROPER {
        text = text.replace(name, "");
    }
    // Words alone, a space before and after each.
    let words = text.split(|c: char| !c.is_alphabetic());
    let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
    let text = format!(" {} ", words.join(" "));
    let all = BRITISH.split_whitespace().map(|w| w.replace('_', " "));
    all.filter(|w| text.contains(&format!(" {w}"))).collect()
}

/// Ways of saying that a thing does what a person does, each with its plain word
/// (`docs/design/naming.md` §5, tickets 0670 to 0672), as pieces of a text in lower
/// case.
const NOT_PLAIN: [(&str, &str); 14] = [
    ("teach", "skill / hr"),
    ("lesson", "skill / hr"),
    ("you learned from", "you gained skill"),
    ("its work is", "faster"),
    ("better hand", "a higher skill"),
    ("waits for you", "there is still time"),
    ("waits for a better", "needs a higher skill"),
    ("waits for its turn", "starts after"),
    ("as long as you like", "no time limit"),
    ("hungry", "uses up"),
    ("whole again", "heals fully"),
    ("happy to", "can"),
    ("patient", "slow"),
    ("willing", "can"),
];

/// The only texts that call people patients: those round Healing's list.
const PATIENTS: [(&str, &str); 3] = [
    ("bench.patients.count", "{shown} of {all} patients"),
    ("bench.patients.none", "No patients match"),
    ("bench.patients.search", "Search patients"),
];

/// Whether `text`, of the text `key`, calls an animal's color a coat. A dish and a
/// glaze may have one.
fn says_coat(key: &str, text: &str) -> bool {
    // `{coat}` is a value's name, which nobody reads.
    let read = text
        .split('{')
        .map(|t| t.split_once('}').map_or(t, |(_, after)| after));
    let read = read.collect::<Vec<_>>().join(" ");
    let mut words = read.split(|c: char| !c.is_alphanumeric());
    let coat = words.any(|w| ["coat", "coats"].contains(&w.to_lowercase().as_str()));
    coat && !key.starts_with("item.")
}

#[test]
fn no_text_has_a_thing_do_what_a_person_does() {
    let content = game::content_files::build(&shipped()).unwrap_or_else(|e| panic!("{e:?}"));
    let texts = own_words().into_iter().chain(content.text.clone());
    let mut found = Vec::new();
    for (key, text) in texts {
        let low = text.to_lowercase();
        // The Shop's tab has this name; no other text may say it.
        let name = key == "shop.lessons" && text == "Lessons";
        // Healing's list counts and searches patients (Nick, 2026-12-25).
        let healed = PATIENTS.contains(&(key.as_str(), text.as_str()));
        let not_plain = NOT_PLAIN.iter().filter(|(said, _)| low.contains(said));
        let not_plain = not_plain.filter(|(said, _)| !(healed && *said == "patient"));
        for (said, plain) in not_plain.filter(|_| !name) {
            found.push(format!("{key}: \"{text}\" says {said:?}: {plain}"));
        }
        if says_coat(&key, &text) {
            found.push(format!("{key}: \"{text}\": an animal has a color"));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
    assert!(says_coat("coats.new", "New coat: black") && !says_coat("item.vase.about", "A coat"));
}

/// Nick, 2026-12-23: "unless it is a proper noun use American English".
/// Ids keep their spelling: only what is read is looked at.
#[test]
fn all_a_player_reads_is_american_english() {
    let content = game::stages::own(&shipped()).unwrap_or_else(|e| panic!("{e:?}"));
    let own = own_words();
    assert!(own.len() > 900 && content.text.len() > 250, "all of it");
    let mut found = Vec::new();
    for (key, text) in own.iter().chain(&content.text) {
        let words = british(text);
        if !words.is_empty() {
            found.push(format!("{key}: {text} ({words:?})"));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_british_word_is_found_and_an_american_one_is_not() {
    assert_eq!(british("Light armour."), ["armour"]);
    assert_eq!(british("Goes towards home"), ["towards "]);
    assert_eq!(british("Broad beans"), ["broad bean"]);
    assert_eq!(british("The Grey Matriarch's gray pelt"), [""; 0]);
    assert_eq!(british("Armor, spelt bread, minced garlic"), [""; 0]);
}

/// Words the game no longer says, each with the word it says instead
/// (`docs/design/naming.md` §5, ticket 0776): whole words, in lower case.
const DROPPED: [(&str, &str); 27] = [
    ("for good", "permanent"),
    ("loot", "drops"),
    ("lantern cart", "trader"),
    ("footwork", "balanced"),
    ("onslaught", "aggressive"),
    ("fineness", "goods quality"),
    ("vigor", "growth"),
    ("foe", "creature"),
    ("foes", "creature"),
    ("blow", "hit"),
    ("blows", "hit"),
    ("swing", "attack"),
    ("swings", "attack"),
    ("aim", "accuracy"),
    ("defeated", "killed"),
    ("by itself", "automatically"),
    ("by themselves", "automatically"),
    ("fell", "chop"),
    ("felled", "chop"),
    ("felling", "chop"),
    ("fetches", "sells for"),
    ("let go", "set free"),
    ("raw brick", "unfired brick"),
    ("raw bricks", "unfired brick"),
    ("offline time", "offline progress"),
    ("do the rounds", "what the button does"),
    ("skill rises", "skill gain"),
];

/// What of [`DROPPED`] is in `text`, each with the word to say.
fn dropped(text: &str) -> Vec<(&'static str, &'static str)> {
    let low = text.to_lowercase();
    // What is in braces is a value's name, which nobody reads.
    let read = low
        .split('{')
        .map(|t| t.split_once('}').map_or(t, |(_, after)| after));
    let read = read.collect::<Vec<_>>().join(" | ");
    let words = read.split(|c: char| !(c.is_alphabetic() || c == '|'));
    let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
    let text = format!(" {} ", words.join(" "));
    let all = DROPPED.into_iter();
    all.filter(|(said, _)| text.contains(&format!(" {said} ")))
        .collect()
}

/// One word for one thing, in every text of the game.
#[test]
fn no_text_says_a_dropped_word() {
    let content = game::content_files::build(&shipped()).unwrap_or_else(|e| panic!("{e:?}"));
    let texts = own_words().into_iter().chain(content.text.clone());
    let mut found = Vec::new();
    for (key, text) in texts {
        // What a skill of an old save was called then.
        if key.starts_with("was.") {
            continue;
        }
        for (said, say) in dropped(&text) {
            found.push(format!("{key}: \"{text}\" says {said:?}: {say}"));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_dropped_word_is_found_whole_and_outside_braces() {
    assert_eq!(dropped("+5%, for good."), [("for good", "permanent")]);
    assert_eq!(dropped("Loot"), [("loot", "drops")]);
    assert_eq!(dropped("{blow}, Foewatch, sells for {loot}"), [("", ""); 0]);
}
