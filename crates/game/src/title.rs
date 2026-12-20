//! The title, the game's first screen (architecture §13.8): the game's
//! name in a box, a line under it, a menu, and the help.
//!
//! The menu: **Continue** when a save exists, its note saying how long
//! the world has been played and what it was doing ([`SaveHead`]); **New
//! game**, which asks first when it would replace a save, and seeds the
//! world from the wall clock (a fixed seed under the tools, which have no
//! clock); **Options**, the engine's options screen; **Quit** where the
//! game can (`ctx.platform.can_quit()`: not on the web, where the player
//! closes the tab, nor on a console, where the home button leaves).
//! Cancel leaves too, where the game can.
//!
//! It builds a [`TitleView`] (plain data) and paints it with glyphs:
//! tests of what it shows read the view. Its rows follow the console's
//! height ([`block_top`]): the box, the subtitle and the menu stay
//! together in the middle, on a console of 15 rows too.

use shuyi::prelude::text::{StyledText, print_centered_styled};
use shuyi::prelude::*;
use shuyi::ui::screens::options::{OptionRow, OptionsScreen};
use shuyi::ui::widgets::ask::{self, AskView};
use shuyi::ui::widgets::menu::{self, MenuView};
use shuyi::ui::widgets::{Ask, Menu, MenuEvent, MenuItem};

use crate::fmt::Fmt;
use crate::session::saves::{self, SaveHead};
use crate::session::{self, Session};
use crate::stages::Action;
use crate::text::Text;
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
    /// The engine's options.
    Options,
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
    /// The menu.
    pub menu: MenuView,
    /// A line under the menu: why Continue failed, if it did.
    pub message: Option<String>,
    /// The question over the title, while it is open (New game over a
    /// save).
    pub asking: Option<AskView<bool>>,
    /// The help line; its keys are key spans, which the palette's `key`
    /// colour paints. It names Cancel only where the game can quit.
    pub help: StyledText,
}

/// The menu's top row, counted from the box's top row.
pub const MENU: i32 = 6;

/// The box's top row for a menu `menu_rows` tall: the block (the box,
/// the subtitle and the menu) centred in the console's height, so a short
/// console keeps it all.
pub fn block_top(buf: &GlyphBuffer, menu_rows: i32) -> i32 {
    ((i32::from(buf.height()) - MENU - menu_rows - 1) / 2).max(0)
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
        items.push(MenuItem::keyed("title.options").with_value(Row::Options));
        if ctx.platform.can_quit() {
            items.push(MenuItem::keyed("title.quit").with_value(Row::Quit));
        }
        Menu::new(items)
    }

    /// What it shows.
    pub fn view(&self, ctx: &Ctx<Data>) -> TitleView {
        let menu = match &self.menu {
            Some(menu) => menu.view(),
            None => Self::menu(ctx).view(),
        };
        let help = if ctx.platform.can_quit() {
            "title.help_quit"
        } else {
            "title.help"
        };
        TitleView {
            title: ctx.text("title.name").to_owned(),
            subtitle: ctx.text("title.subtitle").to_owned(),
            menu,
            message: self.message.map(|key| ctx.text(key).to_owned()),
            asking: self.asking.as_ref().map(|ask| ask.view(ctx)),
            help: ctx.text_styled(help, &[]),
        }
    }

    /// Does what `row` says.
    fn choose(&mut self, ctx: &mut Ctx<Data>, row: Row) -> Transition<Data> {
        self.message = None;
        match row {
            Row::Continue => {
                if let Ok(loaded) = saves::load(&ctx.storage, &ctx.game.own, clock::now_ms()) {
                    return Transition::Push(session::open(loaded.session));
                }
                self.message = Some("title.load_failed");
                Transition::None
            }
            Row::NewGame if saves::head(&ctx.storage).is_some() => {
                self.asking = Some(Ask::yes_no("title.replace", "title.replace_keys"));
                Transition::None
            }
            Row::NewGame => Self::new_game(ctx),
            Row::Options => Transition::Push(Box::new(OptionsScreen::new(option_rows))),
            Row::Quit => Transition::Quit,
        }
    }

    /// Starts a new world and saves it at once, so Continue finds it.
    fn new_game(ctx: &mut Ctx<Data>) -> Transition<Data> {
        let now = clock::now_ms();
        let mut session = Session::new_game(ctx.game.own.clone(), now.unwrap_or(FIXED_SEED));
        // A failed write shows as no Continue later; the world plays on.
        let _ = saves::write(&mut ctx.storage, &session.prepare_save(now));
        Transition::Push(session::open(session))
    }
}

/// The Continue row's note: the time played, and the action being
/// worked if any.
fn continue_note(ctx: &Ctx<Data>, head: &SaveHead) -> String {
    let time = Fmt::of(ctx).duration_steps(head.played_steps);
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

/// The options the title offers: the window and the volumes.
pub fn option_rows(_: &Ctx<Data>) -> Vec<OptionRow<Data>> {
    vec![
        OptionRow::fullscreen(),
        OptionRow::master_volume(),
        OptionRow::music_volume(),
        OptionRow::sound_volume(),
        OptionRow::restore_defaults(),
    ]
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
        let menu = self.menu.get_or_insert_with(|| Self::menu(ctx));
        if let Some(asking) = &mut self.asking {
            for &action in &input.actions {
                match asking.handle(action, &mut ctx.audio) {
                    Some(true) => {
                        self.asking = None;
                        return Self::new_game(ctx);
                    }
                    Some(false) => {
                        self.asking = None;
                        return Transition::None;
                    }
                    None => {}
                }
            }
            return Transition::None;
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
            Some(MenuEvent::Cancelled) if ctx.platform.can_quit() => Transition::Quit,
            _ => Transition::None,
        }
    }

    fn uncovered(&mut self, _: &mut Ctx<Data>, _: Option<ScreenResult>) -> Transition<Data> {
        self.refresh();
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let c = |e| ctx.palette.engine(e);
        let bg = c(EngineColor::Background);
        buf.fill_rect(buf.bounds(), Cell::new(' ', bg, bg));
        let view = self.view(ctx);
        let (menu_w, menu_h) = menu::glyph::size(ctx, &view.menu);
        let top = block_top(buf, menu_h);
        let width = i32::try_from(view.title.chars().count()).unwrap_or(0) + 6;
        let x = (i32::from(buf.width()) - width).max(0) / 2;
        buf.draw_box(
            Rect::new(x, top, width, 3),
            BoxStyle::Double,
            c(EngineColor::Border),
            bg,
        );
        print_centered(buf, top + 1, &view.title, c(EngineColor::Highlight), bg);
        print_centered(buf, top + 4, &view.subtitle, c(EngineColor::TextDim), bg);
        let menu_x = (i32::from(buf.width()) - menu_w).max(0) / 2;
        menu::glyph::paint(ctx, &view.menu, buf, menu_x, top + MENU);
        if let Some(message) = &view.message {
            let y = top + MENU + menu_h;
            print_centered(buf, y, message, c(EngineColor::Warning), bg);
        }
        let last = i32::from(buf.height()) - 1;
        let colors = ctx.palette.text_colors_on(c(EngineColor::TextDim), bg);
        print_centered_styled(buf, last, &view.help, colors);
        if let Some(asking) = &view.asking {
            ask::glyph::paint_in(ctx, asking, buf);
        }
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
