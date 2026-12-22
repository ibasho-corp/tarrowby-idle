//! The title, the game's first screen (architecture §13.8): the game's
//! name, a line under it and a menu of rows to click.
//!
//! The menu: **Continue** when a save exists, its note saying how long
//! the world has been played and what it was doing ([`SaveHead`]); **New
//! game**, which asks first when it would replace a save, and seeds the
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

use shuyi::prelude::*;
use shuyi::ui::widgets::ask::AskView;
use shuyi::ui::widgets::menu::MenuView;
use shuyi::ui::widgets::{Ask, Menu, MenuEvent, MenuItem};

use crate::fmt::Fmt;
use crate::session;
use crate::session::saves::{self, SaveHead};
use crate::skin::{self, Look, widget};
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

/// The title screen.
#[derive(Debug, Default)]
pub struct Title {
    /// The menu, built from the storage on the first frame and whenever
    /// the title is uncovered.
    menu: Option<Menu<Row>>,
    /// The text key of the line under the menu.
    message: Option<&'static str>,
    /// The question open over the title.
    asking: Option<Ask<bool>>,
    /// Ticks since it opened: what moves the place behind it.
    now: u64,
    /// What the pointer is over, and whether it holds it down.
    pointed: Option<(HoverRef, bool)>,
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
        if let Some(head) = saves::head(&ctx.storage) {
            items.push(
                MenuItem::keyed("title.continue")
                    .with_value(Row::Continue)
                    .with_note(continue_note(ctx, &head)),
            );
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
            asking: self.asking.as_ref().map(|ask| ask.view(ctx)),
        }
    }

    /// Does what `row` says.
    fn choose(&mut self, ctx: &mut Ctx<Data>, row: Row) -> Transition<Data> {
        self.message = None;
        match row {
            Row::Continue => {
                if let Ok(loaded) = saves::load(&ctx.storage, &ctx.game.own, clock::now_ms()) {
                    return Transition::Push(session::open(ctx, loaded.session));
                }
                self.message = Some("title.load_failed");
                Transition::None
            }
            Row::NewGame if saves::head(&ctx.storage).is_some() => {
                let answers = [(true, "title.replace_yes"), (false, "title.replace_no")];
                self.asking = Some(
                    Ask::new("title.replace", answers)
                        .keyed(widget::MODAL)
                        .focused_on(false)
                        .cancelled_by(false),
                );
                Transition::None
            }
            Row::NewGame => Self::new_game(ctx),
            Row::Quit => Transition::Quit,
        }
    }

    /// Starts a new world and saves it at once, so Continue finds it.
    fn new_game(ctx: &mut Ctx<Data>) -> Transition<Data> {
        // A failed write shows as no Continue later; the world plays on.
        match crate::stages::start(ctx) {
            Some(shell) => Transition::Push(shell),
            None => Transition::None,
        }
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
        Some(
            [
                Action::UP,
                Action::DOWN,
                Action::LEFT,
                Action::RIGHT,
                Action::CONFIRM,
                Action::CANCEL,
            ]
            .to_vec(),
        )
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        crate::sound::title(ctx);
        self.now = self.now.saturating_add(u64::from(input.ticks()));
        self.pointed = input
            .pointer()
            .and_then(|p| Some((HoverRef::of(p.over?), HoverRef::held(p))));
        let menu = self.menu.get_or_insert_with(|| Self::menu(ctx));
        if let Some(asking) = &mut self.asking {
            let mut answer = asking.point(input.pointer(), &mut ctx.audio);
            for &action in &input.actions {
                answer = answer.or_else(|| asking.handle(action, &mut ctx.audio));
            }
            if answer.is_some() {
                self.asking = None;
            }
            return match answer {
                Some(true) => Self::new_game(ctx),
                _ => Transition::None,
            };
        }
        let mut event = menu.point_with_sound(input.pointer(), &mut ctx.audio);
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

    fn uncovered(&mut self, _: &mut Ctx<Data>, _: Option<ScreenResult>) -> Transition<Data> {
        self.refresh();
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let held = self.pointed.is_some_and(|(_, held)| held);
        let look = Look::of(ctx)
            .pointed(self.pointed.map(|(over, _)| over), held)
            .at(self.now);
        let skin = skin::of(&ctx.game);
        skin::glyph::title::paint(skin.as_ref(), &self.view(ctx), &look, buf);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
