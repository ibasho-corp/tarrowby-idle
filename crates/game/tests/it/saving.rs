//! Saves as the player meets them (ticket 0241): a save that fails is told
//! of and never left behind unasked, a file brought in is checked, asked
//! about and answered, and a stored game that can't be read is never lost
//! to a New game nor passed over in silence.

use game::session::run::Run;
use game::session::{Session, pack, saves};
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::pause::PauseChoice;
use game::skin::laid::{self, What};
use game::skin::widget;
use game::view::overlay::{ModalBody, ToastKind};
use game::view::{PageView, ShellView};
use rules::save::{SAVE_VERSION, SaveFile, SaveMeta};
use rules::state::Until;
use rules::{Command, Event};
use shuyi::core::made::{ContentHash, Made};
use shuyi::prelude::SystemEvent;
use shuyi::prelude::test::Harness;
use shuyi::ui::profiles::ProfileStore;
use shuyi::ui::storage::{MemoryStorage, Storage, StorageError};

#[path = "../../../rules/tests/saves/maxed.rs"]
mod maxed;

use crate::{choose_in_menu, click_hit, click_key, in_the_world, played, title_view};

/// The game in the Harness.
type H = Harness<game::Data>;

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

fn view(h: &H) -> ShellView {
    shell(h).view().clone()
}

/// The words of text key `key`.
fn text(h: &H, key: &str) -> String {
    h.ctx().text(key).to_owned()
}

/// The question or the notice open over the world.
fn asked(h: &H) -> Option<String> {
    match view(h).modal?.body {
        ModalBody::Confirm(confirm) => Some(confirm.question),
        other => panic!("{other:?}"),
    }
}

/// Whether a toast says `words`.
fn said(h: &H, words: &str) -> bool {
    view(h).toasts.iter().any(|t| t.text == words)
}

/// A storage that holds nothing and stores nothing: a full disk, or, when it
/// can't be read either, a folder that can't be opened.
#[derive(Debug)]
struct Broken {
    /// Whether it can be read.
    reads: bool,
}

impl Broken {
    fn down() -> StorageError {
        StorageError::Backend("down".to_owned())
    }
}

impl Storage for Broken {
    fn read(&self, _: &str) -> Result<Option<String>, StorageError> {
        if self.reads {
            Ok(None)
        } else {
            Err(Self::down())
        }
    }
    fn write(&mut self, _: &str, _: &str) -> Result<(), StorageError> {
        Err(Self::down())
    }
    fn delete(&mut self, _: &str) -> Result<(), StorageError> {
        Err(Self::down())
    }
    fn list(&self) -> Result<Vec<String>, StorageError> {
        Err(Self::down())
    }
}

/// Puts `storage` under the game in place of its own.
fn stand_on(h: &mut H, storage: impl Storage + 'static) {
    let profile = h.ctx().storage.profile();
    h.ctx_mut().storage = ProfileStore::new(Box::new(storage), profile);
}

/// The text of a world of `seed` played for `steps`.
fn other_save(h: &H, seed: u64, steps: u32) -> String {
    let mut other = Session::new_game(h.ctx().game.own.clone(), seed);
    other.frame(steps, None);
    other.save_text(None)
}

/// A game stored by a version of the game that isn't out yet.
fn of_a_later_game(h: &H) -> String {
    let version = |n: u32| format!("(version:{n},");
    let own = other_save(h, 1, 1);
    let later = own.replacen(&version(SAVE_VERSION), &version(99), 1);
    assert_ne!(later, own, "its version isn't where it was");
    later
}

/// Whether the open world is of `seed`.
fn is_of(h: &H, seed: u64) -> bool {
    shell(h).session().sim.world.seed == seed
}

#[test]
fn a_save_that_fails_is_told_of_until_one_works() {
    let mut h = in_the_world();
    stand_on(&mut h, Broken { reads: true });
    h.system(SystemEvent::FocusLost);
    h.steps(2);
    let failing = text(&h, "save.failing");
    assert_eq!(view(&h).toasts[0].text, failing);
    // It stays, whatever else comes and however long it takes.
    h.steps(900);
    let toasts = view(&h).toasts;
    assert_eq!(toasts.iter().filter(|t| t.text == failing).count(), 1);
    // A click goes to where the save can be exported.
    click_hit(&mut h, widget::TOAST, 0);
    assert_eq!(shell(&h).ui().page, PageRef::Settings);
    assert!(said(&h, &failing));
    stand_on(&mut h, MemoryStorage::new());
    h.system(SystemEvent::FocusLost);
    h.steps(2);
    assert!(!said(&h, &failing));
}

#[test]
fn leaving_after_a_failed_save_asks_first() {
    for choice in [PauseChoice::Title, PauseChoice::Quit] {
        let mut h = in_the_world();
        stand_on(&mut h, Broken { reads: true });
        choose_in_menu(&mut h, choice);
        assert_eq!(h.screens(), ["title", "shell"], "{choice:?}");
        h.steps(1);
        assert_eq!(asked(&h), Some(text(&h, "leave.ask")));
        // Stay is the one most mean to press.
        let buttons = view(&h).modal.unwrap().buttons;
        assert!(!buttons[0].lit && buttons[1].lit);
        click_hit(&mut h, widget::MODAL, 1);
        assert_eq!(asked(&h), None);
        assert_eq!(h.screens(), ["title", "shell"]);
        choose_in_menu(&mut h, choice);
        h.steps(1);
        click_hit(&mut h, widget::MODAL, 0);
        if choice == PauseChoice::Title {
            assert_eq!(h.screens(), ["title"]);
        } else {
            assert!(h.quit_requested(), "{:?}", h.screens());
        }
    }
}

#[test]
fn a_dropped_save_replaces_the_game_only_once_told_to() {
    let mut h = in_the_world();
    played(&mut h);
    h.steps(120);
    let new = other_save(&h, 42, 7_200);
    h.drop_file("Old Farm.RON", new.clone().into_bytes());
    h.steps(1);
    let question = asked(&h).expect("it asks");
    assert!(
        question.contains("2m"),
        "how long it was played: {question}"
    );
    assert!(!is_of(&h, 42));
    // Keep my game.
    click_hit(&mut h, widget::MODAL, 1);
    assert!(!is_of(&h, 42) && asked(&h).is_none());
    // Replace: the game it replaces is the previous save, as it is now.
    h.drop_file("save.ron", new.into_bytes());
    h.steps(1);
    let before = shell(&h).session().sim.world.now.0;
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(1);
    assert!(is_of(&h, 42));
    assert!(said(&h, &text(&h, "import.done")), "{:?}", view(&h).toasts);
    let prev = h.ctx().storage.read(saves::PREV).unwrap().unwrap();
    let (prev, _) = Session::load(h.ctx().game.own.clone(), &prev, None).unwrap();
    assert!(prev.sim.world.now.0 >= before);
}

/// A game only just begun has nothing to lose: neither the world nor the title
/// asks before a save takes its place.
#[test]
fn a_save_replaces_a_game_under_a_minute_old_at_once() {
    let mut h = in_the_world();
    h.steps(120);
    let new = other_save(&h, 42, 7_200);
    h.drop_file("save.ron", new.into_bytes());
    h.steps(1);
    assert_eq!(asked(&h), None);
    assert!(is_of(&h, 42));
    assert!(said(&h, &text(&h, "import.done")), "{:?}", view(&h).toasts);
    // A minute old, the one that came asks.
    let next = other_save(&h, 43, 600);
    h.drop_file("save.ron", next.into_bytes());
    h.steps(1);
    assert!(asked(&h).is_some() && is_of(&h, 42));
    let mut title = game::game().harness();
    for seed in [5, 6] {
        let save = other_save(&title, seed, 600);
        title.drop_file("save.ron", save.into_bytes());
        title.steps(1);
        assert!(title_view(&title).asking.is_none());
        assert_eq!(
            title_view(&title).message,
            Some(text(&title, "import.done"))
        );
    }
    click_key(&mut title, "title.continue");
    assert!(is_of(&title, 6));
}

/// The words the next frame of `h` paints.
fn painted(h: &mut H) -> Vec<String> {
    laid::watch();
    h.steps(1);
    let words = laid::taken().into_iter().filter_map(|one| match one.what {
        What::Words(text) => Some(text),
        _ => None,
    });
    words.collect()
}

/// The lines of the log that name skills that were cut, the newest first.
fn cut_lines(h: &H) -> Vec<String> {
    let of = text(h, "load.cut").replace("{skills}", "");
    let PageView::Log(log) = view(h).page else {
        panic!("not the log");
    };
    let lines = log.rows.into_iter().map(|row| row.text);
    lines.filter(|line| line.starts_with(&of)).collect()
}

/// A save with skills that were cut (ticket 0715) says so in the log, each by its name
/// and whole, and with one toast. The game saved after it says nothing, nor does a new one.
#[test]
fn skills_that_were_cut_are_named_in_the_log_once() {
    let mut h = in_the_world();
    h.show_debug("click_sidebar_log");
    h.steps(2);
    assert_eq!(cut_lines(&h), [""; 0], "a new game has none");
    let own = h.ctx().game.own.clone();
    let renames = include_str!("../../files/content/tree/old_ids.ron");
    let cut: Vec<(&str, &str)> = own
        .text
        .iter()
        .filter_map(|(key, name)| Some((key.strip_prefix("was.")?, name.as_str())))
        .filter(|(id, _)| !renames.contains(&format!("from: \"{id}\"")))
        .collect();
    assert!(cut.len() > 10, "{cut:?}");
    let session = Session::new_game(own.clone(), 42);
    let made = Made::new("tests", ContentHash(own.fingerprint));
    let mut old = SaveFile::of(&session.sim, &made, &SaveMeta::default());
    for (id, _) in &cut {
        old.world.skills.insert((*id).to_owned(), 18_700_000);
    }
    // One at the level all begin at has nothing to tell of.
    old.world.skills.insert("rake".to_owned(), 1_000_000);
    h.drop_file("save.ron", old.to_text().into_bytes());
    h.steps(1);
    assert!(is_of(&h, 42));
    let toast = text(&h, "load.joined_all");
    assert!(said(&h, &toast), "{:?}", view(&h).toasts);
    let shown = painted(&mut h);
    assert!(shown.contains(&toast), "the toast is cut: {shown:?}");
    h.show_debug("click_sidebar_log");
    h.steps(2);
    let lines = cut_lines(&h);
    for (id, name) in &cut {
        let told = lines.iter().filter(|line| line.contains(name)).count();
        assert_eq!(told, usize::from(*id != "rake"), "{name}: {lines:?}");
    }
    let shown = painted(&mut h);
    for line in &lines {
        assert!(shown.contains(line), "{line:?} is cut: {shown:?}");
    }
    // Saved and loaded again.
    let again = shell(&h).session().save_text(None);
    let mut h = in_the_world();
    h.drop_file("save.ron", again.into_bytes());
    h.steps(1);
    assert!(is_of(&h, 42) && !said(&h, &toast));
    h.show_debug("click_sidebar_log");
    h.steps(2);
    assert_eq!(cut_lines(&h), [""; 0], "once");
}

#[test]
fn a_file_that_is_no_save_is_answered_in_the_world_and_on_the_title() {
    let mut h = in_the_world();
    let later = of_a_later_game(&h);
    for (name, bytes, key) in [
        ("save.ron", b"no".to_vec(), "import.not_a_save"),
        ("save.ron", vec![0xff, 0xfe], "import.not_a_save"),
        ("notes.txt", b"hello".to_vec(), "import.not_a_save"),
        ("save.ron", later.into_bytes(), "import.newer"),
    ] {
        // A toast kind turned off hides none of it.
        let off = &mut h.screen_mut::<Shell>().unwrap().ui_mut().toasts;
        off.clear();
        off.set_on(ToastKind::Refused, false);
        h.drop_file(name, bytes.clone());
        h.steps(1);
        assert!(said(&h, &text(&h, key)), "{name}: {:?}", view(&h).toasts);
        assert_eq!(asked(&h), None);
        let mut title = game::game().harness();
        title.drop_file(name, bytes);
        title.steps(1);
        let want = text(&title, key);
        assert_eq!(title_view(&title).message, Some(want), "{name}");
    }
}

#[test]
fn the_title_imports_at_once_with_no_game_and_asks_over_one() {
    let mut h = game::game().harness();
    let first = other_save(&h, 5, 36_000);
    h.drop_file("save.ron", first.into_bytes());
    h.steps(1);
    assert_eq!(title_view(&h).message, Some(text(&h, "import.done")));
    let second = other_save(&h, 6, 7_200);
    h.drop_file("save.ron", second.into_bytes());
    h.steps(1);
    let question = title_view(&h).asking.expect("it asks").text;
    assert!(
        question.contains("2m") && question.contains("10"),
        "{question}"
    );
    click_key(&mut h, "import.no");
    assert_eq!(saves::head(&h.ctx().storage).unwrap().played_steps, 36_000);
    let second = other_save(&h, 6, 7_200);
    h.drop_file("save.ron", second.into_bytes());
    h.steps(1);
    click_key(&mut h, "import.yes");
    click_key(&mut h, "title.continue");
    assert!(is_of(&h, 6));
}

#[test]
fn a_bad_head_hides_no_save_and_new_game_still_asks() {
    let mut h = in_the_world();
    choose_in_menu(&mut h, PauseChoice::Title);
    h.ctx_mut().storage.write(saves::HEAD, "garbage").unwrap();
    let mut h = again(h);
    click_key(&mut h, "title.new_game");
    assert!(title_view(&h).asking.is_some());
    click_key(&mut h, "title.replace_no");
    click_key(&mut h, "title.continue");
    assert_eq!(h.screens(), ["title", "shell"]);
}

/// The game started again on what `h` stored.
fn again(h: H) -> H {
    let profile = h.ctx().storage.profile();
    let spec = game::game();
    let mut ctx = spec.ctx().unwrap_or_else(|e| panic!("{e:?}"));
    ctx.storage = ProfileStore::new(h.into_storage(), profile);
    let game = spec.game(ctx).unwrap_or_else(|e| panic!("{e}"));
    spec.harness_on(game)
}

#[test]
fn a_damaged_save_opens_the_one_before_it_and_says_so() {
    let mut h = in_the_world();
    h.steps(60);
    // The second save makes the first the previous one.
    choose_in_menu(&mut h, PauseChoice::Title);
    h.ctx_mut()
        .storage
        .write(saves::AUTO, "(version:1")
        .unwrap();
    click_key(&mut h, "title.continue");
    h.steps(1);
    assert_eq!(asked(&h), Some(text(&h, "load.from_prev")));
    click_hit(&mut h, widget::MODAL, 0);
    assert_eq!(asked(&h), None);
    // What was damaged is kept, and the next save goes through.
    choose_in_menu(&mut h, PauseChoice::Title);
    let kept = h.ctx().storage.read(saves::KEPT).unwrap();
    assert_eq!(kept.as_deref(), Some("(version:1"));
}

#[test]
fn each_reason_a_save_cannot_open_is_its_own() {
    let mut h = game::game().harness();
    let later = of_a_later_game(&h);
    for (stored, key) in [(later.as_str(), "title.newer"), ("no", "title.damaged")] {
        h.ctx_mut().storage.write(saves::AUTO, stored).unwrap();
        h = again(h);
        click_key(&mut h, "title.continue");
        assert_eq!(title_view(&h).message, Some(text(&h, key)));
    }
    stand_on(&mut h, Broken { reads: false });
    click_key(&mut h, "title.continue");
    assert_eq!(title_view(&h).message, Some(text(&h, "title.no_storage")));
}

#[test]
fn a_game_open_in_another_window_holds_still_here_until_told_to_go_on() {
    let mut h = in_the_world();
    let fell = h.ctx().game.own.actions.find("fell_birch").unwrap().0;
    let start = Command::Start {
        action: fell,
        target: None,
        until: Until::Forever,
    };
    let shell_of = |h: &mut H| h.screen_mut::<Shell>().unwrap().ui_mut().elsewhere = true;
    assert_eq!(
        h.screen_mut::<Shell>().unwrap().session_mut().apply(&start),
        Ok(Vec::<Event>::new())
    );
    h.steps(5);
    shell_of(&mut h);
    // The other window's save.
    let theirs = other_save(&h, 77, 60_000);
    h.ctx_mut().storage.write(saves::AUTO, &theirs).unwrap();
    h.steps(1);
    let at = shell(&h).session().sim.world.now;
    h.steps(200);
    assert_eq!(shell(&h).session().sim.world.now, at);
    assert_eq!(asked(&h), Some(text(&h, "elsewhere.body")));
    // It has no way round: a click outside, or on Stop, does nothing.
    click_hit(&mut h, widget::HEADER, game::view::header::STOP);
    assert!(!shell(&h).session().sim.world.activity.is_idle());
    assert_eq!(asked(&h), Some(text(&h, "elsewhere.body")));
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(1);
    assert!(is_of(&h, 77) && asked(&h).is_none());
    assert!(shell(&h).session().sim.world.now.0 >= 60_000);
}

#[test]
fn notifications_turned_off_stay_off() {
    let mut h = in_the_world();
    let toasts = |h: &H| shell(h).ui().toasts.off.clone();
    let row = settings_row(&h);
    click_hit(&mut h, widget::SIDEBAR, row);
    let coins = 2 + game::pages::settings::FIRST_TOAST;
    click_hit(&mut h, widget::BUTTON, coins);
    let off = toasts(&h);
    assert_eq!(off.iter().copied().collect::<Vec<_>>(), [ToastKind::Coins]);
    choose_in_menu(&mut h, PauseChoice::Title);
    let mut h = again(h);
    click_key(&mut h, "title.continue");
    assert_eq!(toasts(&h), off);
    // A new game is another world, not another player.
    choose_in_menu(&mut h, PauseChoice::Title);
    click_key(&mut h, "title.new_game");
    click_key(&mut h, "title.replace_yes");
    assert_eq!(toasts(&h), off);
}

/// The sidebar's row of the settings page.
fn settings_row(h: &H) -> u32 {
    let rows = view(h).sidebar.rows;
    let at = (0u32..).zip(rows.iter());
    at.into_iter()
        .find_map(|(n, row)| (row.id == "settings").then_some(n))
        .unwrap_or(u32::MAX)
}

/// What the log says of how runs ended.
fn ends(h: &H) -> Vec<String> {
    let lines = h.log().lines().map(|line| line.text.clone());
    lines
        .filter(|l| l.contains("this run ends") || l.contains("the last run"))
        .collect()
}

/// The log says how a run ended, and the next start says it of one that ended
/// without a word (ticket 0655).
#[test]
fn the_log_says_how_each_run_ended() {
    // The window is asked to close.
    let stands = |h: &H| saves::head(&h.ctx().storage).unwrap().run;
    let mut h = in_the_world();
    assert_eq!(ends(&h), [""; 0]);
    // From the first save on.
    assert_eq!(stands(&h), Run::Open);
    h.system(SystemEvent::QuitRequested);
    let said = ends(&h);
    assert!(
        said.len() == 1 && said[0].contains("asked to close"),
        "{said:?}"
    );
    assert_eq!(stands(&h), Run::Asked);
    // The player quits from the menu, after a run that closed.
    let mut h = again(h);
    h.steps(1);
    assert_eq!(ends(&h), [""; 0]);
    click_key(&mut h, "title.continue");
    assert_eq!(stands(&h), Run::Open);
    choose_in_menu(&mut h, PauseChoice::Quit);
    assert!(h.quit_requested());
    assert_eq!(ends(&h), ["this run ends: the player quit"]);
    assert_eq!(stands(&h), Run::Quit);
    // It is gone while it plays.
    let mut h = again(h);
    h.steps(1);
    click_key(&mut h, "title.continue");
    shell_page(&mut h, "bank");
    h.system(SystemEvent::FocusLost);
    let mut h = again(h);
    h.steps(1);
    let said = ends(&h);
    assert!(said.len() == 1, "{said:?}");
    assert!(
        said[0].contains("ended without closing") && said[0].contains("page bank"),
        "{said:?}"
    );
    // Back at the title it closed the world.
    click_key(&mut h, "title.continue");
    choose_in_menu(&mut h, PauseChoice::Title);
    assert_eq!(stands(&h), Run::Title);
    // Once a run.
    assert_eq!(ends(&h).len(), 1);
}

/// Shows the page `id`.
fn shell_page(h: &mut H, id: &str) {
    if let Some(shell) = h.screen_mut::<Shell>() {
        shell.ui_mut().page = PageRef::from_id(id);
    }
    h.steps(1);
}

/// ADR-0021: a site keeps a few of them in about 5 MB (architecture §12), of the text
/// that is stored: packed.
#[test]
fn a_maxed_save_stays_under_512_kb() {
    let made = Made::new("tests", ContentHash(1));
    let plain = maxed::save(made).to_text();
    let stored = pack::pack(&plain);
    let sizes = format!("{} bytes stored, {} plain", stored.len(), plain.len());
    eprintln!("{sizes}");
    assert!(stored.len() < 512 * 1024, "{sizes}");
    // Far from what is too much to unpack.
    assert!(plain.len() < pack::MOST / 3, "{sizes}");
    assert_eq!(pack::unpack(&stored).as_deref(), Ok(&*plain));
}
