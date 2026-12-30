//! The title, the game's first screen (architecture §13.8): the game's
//! name, a line under it and a menu of rows to click.
//!
//! The menu: **Continue** when a save exists, its note saying how long
//! the world has been played and what it was doing ([`SaveHead`]); **New
//! game**, which asks first when it would replace a save (one that can't be
//! read too), and seeds the
//! world from the wall clock (a fixed seed under the tools, which have no
//! clock); **Quit** where the game can (`ctx.platform.can_quit()`: not on
//! the web, where the player closes the tab, nor on a console, where the
//! home button leaves). There is no row for the engine's options screen,
//! which only a key closes (ADR-0011): the world's Settings page has what
//! it had. The question's answers are clicked too.
//!
//! It builds a [`TitleView`] (plain data), which
//! [`crate::skin::glyph::title`] paints over the title's painted place;
//! tests of what it shows read the view.

use rules::save::SaveError;
use shuyi::prelude::*;
use shuyi::ui::frame::Hit;
use shuyi::ui::platform_facts::{PlatformFacts, StoragePlace};
use shuyi::ui::text::ToArg;
use shuyi::ui::widgets::ask::AskView;
use shuyi::ui::widgets::menu::MenuView;
use shuyi::ui::widgets::{Ask, Menu, MenuEvent, MenuItem};

use crate::fmt::Fmt;
use crate::pointing::{self, Gate};
use crate::session;
use crate::session::run::{self, Run};
use crate::session::saves::{self, LoadError, Loaded, SaveHead};
use crate::session::system::Mail;
use crate::shell::Shell;
use crate::shell::asks;
use crate::shell::guide::Kept;
use crate::shell::pause::Left;
use crate::shell::prefs::Prefs;
use crate::skin::{self, Look, widget};
use crate::sound::{Mood, Sounds};
use crate::stages::Action;
use crate::text::Text;
use crate::view::HoverRef;
use crate::{Data, clock};

/// The seed of a new game where there is no clock (the tools, the
/// Harness, `play.ron`), so every run of them plays the same world.
pub const FIXED_SEED: u64 = 1;

/// A row of the title's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Load the saved game.
    Continue,
    /// Start a new world.
    NewGame,
    /// Leave the game.
    Quit,
}

/// What the title shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleView {
    /// The game's name, as its title.
    pub title: String,
    /// The line under it.
    pub subtitle: String,
    /// What it is made with, in the corner.
    pub made_with: String,
    /// The menu.
    pub menu: MenuView,
    /// Its rows' words, in order.
    pub labels: Vec<String>,
    /// A line under the menu: why Continue failed, if it did.
    pub message: Option<String>,
    /// The question over the title, while it is open (New game over a
    /// save).
    pub asking: Option<AskView<bool>>,
}

/// What the question open over the title is about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Question {
    /// Whether to start over a saved game.
    NewGame,
    /// Whether to import this save's text over a saved game: the seconds
    /// played in it and in the saved one.
    Import(String, u64, u64),
    /// Whether to open the save before the last.
    Previous,
}

/// The title screen.
#[derive(Debug, Default)]
pub struct Title {
    /// The menu, built from the storage on the first frame and whenever
    /// the title is uncovered.
    menu: Option<Menu<Row>>,
    /// The text key of the line under the menu.
    message: Option<&'static str>,
    /// The question open over the title, and what it is about.
    asking: Option<(Ask<bool>, Question)>,
    /// What the system hook left for the next frame.
    pub mail: Vec<Mail>,
    /// Whether the player wants less movement.
    still: bool,
    /// Ticks since it opened: what moves the place behind it.
    now: u64,
    /// What the pointer is over, and whether it holds it down.
    pointed: Option<(HoverRef, bool)>,
    /// What the pointer may do since what is shown last changed.
    gate: Gate,
    /// Whether the log was told how the last run ended.
    begun: bool,
    /// Its music.
    sounds: Sounds,
}

impl Title {
    /// Reads the saved game's head again on the next frame (a save was
    /// imported, or written under the title).
    pub fn refresh(&mut self) {
        self.menu = None;
    }

    /// The menu of `ctx`'s game: Continue when it has a save.
    pub fn menu(ctx: &Ctx<Data>) -> Menu<Row> {
        let mut items = Vec::new();
        if saves::exists(&ctx.storage) {
            let row = MenuItem::keyed("title.continue").with_value(Row::Continue);
            // A head that can't be read costs the note alone.
            items.push(match saves::head(&ctx.storage) {
                Some(head) => row.with_note(continue_note(ctx, &head)),
                None => row,
            });
        }
        items.push(MenuItem::keyed("title.new_game").with_value(Row::NewGame));
        if ctx.platform.can_quit() {
            items.push(MenuItem::keyed("title.quit").with_value(Row::Quit));
        }
        Menu::new(items).without_cancel()
    }

    /// What it shows.
    pub fn view(&self, ctx: &Ctx<Data>) -> TitleView {
        let menu = match &self.menu {
            Some(menu) => menu.view(),
            None => Self::menu(ctx).view(),
        };
        TitleView {
            title: ctx.text("title.name").to_owned(),
            subtitle: ctx.text("title.subtitle").to_owned(),
            made_with: ctx.text("title.made_with").to_owned(),
            labels: menu.items.iter().map(|i| ctx.label(&i.label)).collect(),
            menu,
            message: self.message.map(|key| ctx.text(key).to_owned()),
            asking: self.asking.as_ref().map(|(ask, about)| match about {
                Question::Import(_, time, now) => {
                    let fmt = Fmt::of(ctx);
                    let (time, now) = (fmt.duration_secs(*time), fmt.duration_secs(*now));
                    let args: [(&str, &dyn ToArg); 2] = [("time", &time), ("now", &now)];
                    ask.view_with_keys(ctx, ctx.help_keys(), &args)
                }
                _ => ask.view(ctx),
            }),
        }
    }

    /// What the pointer is over.
    pub fn pointed(&self) -> Option<HoverRef> {
        self.pointed.map(|(over, _)| over)
    }

    /// Does what `row` says.
    fn choose(&mut self, ctx: &mut Ctx<Data>, row: Row) -> Transition<Data> {
        self.message = None;
        match row {
            Row::Continue => {
                let now = clock::now_ms();
                match saves::load(&ctx.storage, &ctx.game.own, now) {
                    Ok(loaded) => return self.play(ctx, loaded),
                    // It may only be locked for a moment, so the player says.
                    Err(LoadError::Storage(_))
                        if saves::load_prev(&ctx.storage, &ctx.game.own, now).is_ok() =>
                    {
                        let answers = [(true, "title.prev_yes"), (false, "title.prev_no")];
                        self.ask("title.prev", answers, Question::Previous);
                    }
                    Err(why) => self.message = Some(load_failed(&why, &ctx.platform)),
                }
                Transition::None
            }
            Row::NewGame if saves::exists(&ctx.storage) => {
                let answers = [(true, "title.replace_yes"), (false, "title.replace_no")];
                self.ask("title.replace", answers, Question::NewGame);
                Transition::None
            }
            Row::NewGame => self.new_game(ctx),
            Row::Quit => {
                run::log(ctx, run::over(Run::Quit, None));
                Transition::Quit
            }
        }
    }

    /// Asks the question of text key `key`, its second answer the safe one.
    fn ask(&mut self, key: &'static str, answers: [(bool, &'static str); 2], about: Question) {
        let ask = Ask::new(key, answers)
            .keyed(widget::MODAL)
            .focused_on(false)
            .cancelled_by(false);
        self.asking = Some((ask, about));
        self.gate.change(None);
    }

    /// Opens a game just loaded, this window's from now on.
    fn play(&self, ctx: &mut Ctx<Data>, mut loaded: Loaded) -> Transition<Data> {
        saves::claim(&mut ctx.storage, &mut loaded.session);
        let mut shell = session::open_loaded(ctx, loaded);
        shell.follow(self.gate);
        Transition::Push(shell)
    }

    /// Does what a question about `about` was answered Yes to.
    fn answered(&mut self, ctx: &mut Ctx<Data>, about: Question) -> Transition<Data> {
        match about {
            Question::NewGame => self.new_game(ctx),
            Question::Import(text, ..) => {
                self.import(ctx, &text);
                Transition::None
            }
            Question::Previous => {
                match saves::load_prev(&ctx.storage, &ctx.game.own, clock::now_ms()) {
                    Ok(loaded) => self.play(ctx, loaded),
                    Err(why) => {
                        self.message = Some(load_failed(&why, &ctx.platform));
                        Transition::None
                    }
                }
            }
        }
    }

    /// Makes the save `text` the saved game.
    fn import(&mut self, ctx: &mut Ctx<Data>, text: &str) {
        let content = ctx.game.own.clone();
        let result = saves::import(&mut ctx.storage, &content, text, clock::now_ms());
        self.message = Some(match result {
            Ok((session, _)) => {
                Kept::imported(&session).write(ctx);
                "import.done"
            }
            Err(_) => "import.not_stored",
        });
        self.refresh();
    }

    /// Does what the system hook left.
    fn read_mail(&mut self, ctx: &mut Ctx<Data>) {
        for mail in std::mem::take(&mut self.mail) {
            match mail {
                Mail::Say(key) => self.message = Some(key),
                Mail::Import { text, .. } if !saves::exists(&ctx.storage) => {
                    self.import(ctx, &text);
                }
                Mail::Import { played, text } => {
                    let steps = saves::head(&ctx.storage).map(|h| h.played_steps);
                    if !asks::import_asks(steps) {
                        self.import(ctx, &text);
                        continue;
                    }
                    let now = steps.unwrap_or(0) / session::STEPS_PER_SECOND;
                    let answers = [(true, "import.yes"), (false, "import.no")];
                    // One that can't be read has no time to name.
                    let key = if steps.is_some() {
                        "import.ask"
                    } else {
                        "import.ask_unread"
                    };
                    self.ask(key, answers, Question::Import(text, played, now));
                }
            }
        }
    }

    /// Starts a new world and saves it at once, so Continue finds it.
    fn new_game(&self, ctx: &mut Ctx<Data>) -> Transition<Data> {
        // A failed write is told of and tried again; the world plays on.
        match crate::stages::start(ctx) {
            Some(mut world) => {
                let world_shell = world.as_any_mut();
                if let Some(shell) = world_shell.and_then(|w| w.downcast_mut::<Shell>()) {
                    shell.follow(self.gate);
                }
                Transition::Push(world)
            }
            None => Transition::None,
        }
    }
}

/// The text key of why a saved game couldn't be loaded, and what can be done
/// about it on `platform`.
// check-text: not player text, text keys
pub fn load_failed(why: &LoadError, platform: &PlatformFacts) -> &'static str {
    let web = matches!(platform.storage_place, StoragePlace::Browser { .. });
    match why {
        LoadError::Save(SaveError::Newer { .. }) if web => "title.newer_web",
        LoadError::Save(SaveError::Newer { .. }) => "title.newer",
        LoadError::Storage(_) if web => "title.no_storage_web",
        LoadError::Storage(_) => "title.no_storage",
        LoadError::Save(_) | LoadError::Missing if platform.can_drop_files() => {
            "title.damaged_drop"
        }
        LoadError::Save(_) | LoadError::Missing => "title.damaged",
    }
}

/// The Continue row's note: the time played, and the action being
/// worked if any.
fn continue_note(ctx: &Ctx<Data>, head: &SaveHead) -> String {
    let time = Fmt::of(ctx).duration_secs(head.played_steps / session::STEPS_PER_SECOND);
    match &head.doing {
        Some(action) => {
            // check-text: not player text, a content text key
            let name = Text::of(ctx).get(&format!("action.{action}"));
            ctx.text_with(
                "title.continue_doing",
                &[("time", &time), ("action", &name)],
            )
        }
        None => ctx.text_with("title.continue_note", &[("time", &time)]),
    }
}

impl Screen<Data> for Title {
    // check-text: not player text, the screen's id
    fn name(&self) -> &'static str {
        "title"
    }

    /// The menu's moves, and the question's.
    fn actions(&self) -> Option<Vec<Action>> {
        Some(Action::ALL.to_vec())
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        self.sounds.frame(ctx, input.ticks(), Mood::Home);
        self.now = self.now.saturating_add(u64::from(input.ticks()));
        if !std::mem::replace(&mut self.begun, true) && ctx.platform.can_quit() {
            let head = saves::head(&ctx.storage);
            if let Some(line) = head.and_then(|h| run::last(&h)) {
                run::log(ctx, line);
            }
        }
        self.read_mail(ctx);
        let pointer = self.gate.pass(input.pointer(), input.ticks());
        let pointer = pointer.as_ref();
        self.pointed = pointer.and_then(|p| Some((HoverRef::of(p.over?), HoverRef::held(p))));
        let asks = self.asking.is_some();
        let over = pointer.and_then(|p| p.over);
        pointing::cursor(ctx, over, |on| {
            on.item != Hit::AREA && (on.widget == widget::MODAL || !asks)
        });
        if self.menu.is_none() {
            self.still = Prefs::read(ctx).still;
        }
        let menu = self.menu.get_or_insert_with(|| Self::menu(ctx));
        if let Some((asking, _)) = &mut self.asking {
            let mut answer = asking.point(pointer, &mut ctx.audio);
            for &action in &input.actions {
                answer = answer.or_else(|| asking.handle(action, &mut ctx.audio));
            }
            let asked = answer.and_then(|yes| Some((yes, self.asking.take()?.1)));
            if asked.is_some() {
                self.gate.change(None);
            }
            return match asked {
                Some((true, about)) => self.answered(ctx, about),
                _ => Transition::None,
            };
        }
        let mut event = menu.point_with_sound(pointer, &mut ctx.audio);
        for &action in &input.actions {
            if event.is_some() {
                break;
            }
            event = menu.handle_with_sound(action, &mut ctx.audio);
        }
        match event {
            Some(MenuEvent::Chosen(row)) => self.choose(ctx, row),
            _ => Transition::None,
        }
    }

    fn uncovered(&mut self, _: &mut Ctx<Data>, how: Option<ScreenResult>) -> Transition<Data> {
        let left = how.and_then(ScreenResult::take::<Left>);
        self.gate = left.map_or(self.gate, |left| left.gate).next();
        self.refresh();
        // The world had its own music meanwhile.
        self.sounds = Sounds::default();
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        crate::skin::laid::begin();
        let held = self.pointed.is_some_and(|(_, held)| held);
        let look = Look::of(ctx)
            .pointed(self.pointed.map(|(over, _)| over), held)
            .at(self.now)
            .still(self.still);
        let skin = skin::of(&ctx.game);
        skin::glyph::title::paint(skin.as_ref(), &self.view(ctx), &look, buf);
        skin::ground::lay(ctx, buf);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
