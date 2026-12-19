//! The title, the game's first screen: the game's name in a box, a line
//! under it, and the help. Confirm starts the first stage, if the game has
//! one ([`stages::start`]); Cancel leaves the game, where the game can
//! (`ctx.platform.can_quit()`: not on the web, where the player closes the
//! tab, nor on a console, where the home button leaves).
//!
//! It builds a [`TitleView`] (plain data) and paints it with glyphs:
//! tests of what it shows read the view. Its rows follow the console's
//! height ([`block_top`]): on the default console of 24 rows the box is at
//! row 8, on a Playdate's 15 at row 3.

use shuyi::prelude::text::{StyledText, print_centered_styled};
use shuyi::prelude::*;

use crate::{Data, stages, stages::Action};

/// What the title shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleView {
    /// The game's name, as its title.
    pub title: String,
    /// The line under it.
    pub subtitle: String,
    /// How to start the first stage, if the game has one, and the stages
    /// in order if it has more ([`stages::play`]); its key in a key span.
    pub play: Option<StyledText>,
    /// The help line: empty where the game can't quit, since Cancel is the
    /// only thing it would name. Its keys are key spans, which the
    /// palette's `key` colour paints.
    pub help: StyledText,
}

/// The play line's row, counted from the box's top row.
pub const PLAY: i32 = 7;

/// The box's top row: the block (the box, the subtitle and the play line)
/// centred in the console's height, so a short console keeps it all.
pub fn block_top(buf: &GlyphBuffer) -> i32 {
    ((i32::from(buf.height()) - PLAY - 1) / 2).max(0)
}

/// The title screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Title;

impl Title {
    /// What it shows.
    pub fn view(ctx: &Ctx<Data>) -> TitleView {
        TitleView {
            title: ctx.text("title.name").to_owned(),
            subtitle: ctx.text("title.subtitle").to_owned(),
            play: stages::play(ctx),
            help: if ctx.platform.can_quit() {
                ctx.text_styled("title.help", &[])
            } else {
                StyledText::new()
            },
        }
    }
}

impl Screen<Data> for Title {
    // check-text: not player text, the screen's id
    fn name(&self) -> &'static str {
        "title"
    }

    /// Confirm, if there is a stage to start, and Cancel to leave.
    fn actions(&self) -> Option<Vec<Action>> {
        let play = (!stages::names().is_empty()).then_some(Action::Confirm);
        Some(play.into_iter().chain([Action::Cancel]).collect())
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        if ctx.platform.can_quit() && input.actions.contains(&Action::Cancel) {
            return Transition::Quit;
        }
        if input.actions.contains(&Action::Confirm)
            && let Some(stage) = stages::start(ctx)
        {
            return Transition::Push(stage);
        }
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let c = |e| ctx.palette.engine(e);
        let bg = c(EngineColor::Background);
        buf.fill_rect(buf.bounds(), Cell::new(' ', bg, bg));
        let view = Self::view(ctx);
        let top = block_top(buf);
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
        if let Some(play) = &view.play {
            let colors = ctx.palette.text_colors_on(c(EngineColor::Text), bg);
            print_centered_styled(buf, top + PLAY, play, colors);
        }
        let last = i32::from(buf.height()) - 1;
        let colors = ctx.palette.text_colors_on(c(EngineColor::TextDim), bg);
        print_centered_styled(buf, last, &view.help, colors);
    }
}
