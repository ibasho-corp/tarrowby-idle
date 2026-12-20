//! The screen that holds the live world until the shell lands (ticket
//! 0403 replaces it with `Shell`, which owns the [`Session`] the same
//! way). Each frame it reloads the world onto new content after a hot
//! reload, drives the session with the frame's ticks and the wall clock,
//! and writes the save when the session asks. Cancel saves and goes back
//! to the title.
//!
//! It shows one line: how long the world has been played, and the help.
//! Its view is [`SessionView`], plain data.

use std::sync::Arc;

use rules::Content;
use shuyi::prelude::text::{StyledText, print_centered_styled};
use shuyi::prelude::*;
use shuyi::ui::storage::StorageError;

use crate::fmt::Fmt;
use crate::session::{Session, saves};
use crate::stages::Action;
use crate::{Data, clock};

/// What the screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    /// How long the world has been played.
    pub played: String,
    /// While an away run is open: how far the catch-up is.
    pub catching_up: Option<String>,
    /// The help line.
    pub help: StyledText,
}

/// The live world's screen.
#[derive(Debug)]
pub struct SessionScreen {
    session: Session,
    /// The content the world was last moved onto.
    own: Arc<Content>,
    /// Why the last save failed, until one works.
    save_failed: Option<StorageError>,
}

impl SessionScreen {
    /// The screen of `session`, whose world is on `own`.
    pub fn new(session: Session) -> Self {
        let own = session.sim.content.clone();
        Self {
            session,
            own,
            save_failed: None,
        }
    }

    /// The session.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The session, to change.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// Why the last save failed, until one works.
    pub fn save_failed(&self) -> Option<&StorageError> {
        self.save_failed.as_ref()
    }

    /// Writes the save into `ctx`'s storage now.
    pub fn save(&mut self, ctx: &mut Ctx<Data>) {
        let write = self.session.prepare_save(clock::now_ms());
        self.saved(saves::write(&mut ctx.storage, &write));
    }

    /// Notes how a save went.
    pub fn saved(&mut self, result: Result<(), StorageError>) {
        self.save_failed = result.err();
    }

    /// Replaces the world with `session`'s (an imported save).
    pub fn replace(&mut self, session: Session) {
        self.own = session.sim.content.clone();
        self.session = session;
    }

    /// What it shows.
    pub fn view(&self, ctx: &Ctx<Data>) -> SessionView {
        let fmt = Fmt::of(ctx);
        let played = fmt.duration_steps(self.session.sim.world.now.0);
        let catching_up = self.session.sim.world.away.as_ref().map(|run| {
            let done = run.total.0 - run.left.0;
            let percent = done
                .saturating_mul(100)
                .checked_div(run.total.0)
                .unwrap_or(100);
            ctx.text_with("session.catching_up", &[("percent", &percent)])
        });
        SessionView {
            played: ctx.text_with("session.played", &[("time", &played)]),
            catching_up,
            help: ctx.text_styled("session.help", &[]),
        }
    }
}

impl Screen<Data> for SessionScreen {
    // check-text: not player text, the screen's id
    fn name(&self) -> &'static str {
        "session"
    }

    fn actions(&self) -> Option<Vec<Action>> {
        Some(vec![Action::CANCEL])
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        if !Arc::ptr_eq(&self.own, &ctx.game.own) {
            self.own = ctx.game.own.clone();
            // A world that doesn't move stays on its old content.
            let _ = self.session.reload(self.own.clone());
        }
        let out = self.session.frame(input.ticks(), clock::now_ms());
        if out.save_now {
            self.save(ctx);
        }
        if input.actions.contains(&Action::CANCEL) {
            self.save(ctx);
            return Transition::Pop;
        }
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let c = |e| ctx.palette.engine(e);
        let bg = c(EngineColor::Background);
        buf.fill_rect(buf.bounds(), Cell::new(' ', bg, bg));
        let view = self.view(ctx);
        let middle = i32::from(buf.height()) / 2;
        print_centered(buf, middle, &view.played, c(EngineColor::Text), bg);
        if let Some(line) = &view.catching_up {
            print_centered(buf, middle + 1, line, c(EngineColor::TextDim), bg);
        }
        let colors = ctx.palette.text_colors_on(c(EngineColor::TextDim), bg);
        print_centered_styled(buf, i32::from(buf.height()) - 1, &view.help, colors);
    }

    fn state_hash(&self) -> Option<shuyi::core::hash::StateHash> {
        Some(self.session.sim.hash())
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
