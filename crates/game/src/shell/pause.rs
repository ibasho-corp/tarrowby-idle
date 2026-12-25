//! The game's menu, over the world (ADR-0012): what the header's Menu
//! button opens. The world is saved before it opens and holds still under
//! it (the wall clock credits the time on the way back). Its rows are
//! clicks: Resume, Settings, Save, Back to the title, and Quit where the
//! game can (`ctx.platform.can_quit()`); its close mark and a click
//! outside it resume. It reacts to no key.
//!
//! The menu pops with a [`PauseChoice`], which the shell carries out
//! ([`super::Shell`]'s `uncovered`): the menu has no world to save.

use shuyi::prelude::*;
use shuyi::ui::audio::MenuSound;

use crate::Data;
use crate::pointing::{self, Gate};
use crate::skin::glyph::pause as glyph;
use crate::skin::{Look, widget};
use crate::stages::Action;
use crate::view::HoverRef;

use super::modal::hit;

/// What the player chose in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseChoice {
    /// Go on playing.
    Resume,
    /// Open the settings page.
    Settings,
    /// Save now, and stay in the menu.
    Save,
    /// Save and go back to the title.
    Title,
    /// Save and leave the game.
    Quit,
}

impl PauseChoice {
    /// Its row's text key.
    // check-text: not player text, text keys
    const fn key(self) -> &'static str {
        match self {
            PauseChoice::Resume => "menu.resume",
            PauseChoice::Settings => "menu.settings",
            PauseChoice::Save => "menu.save",
            PauseChoice::Title => "menu.title",
            PauseChoice::Quit => "menu.quit",
        }
    }
}

/// How a screen over the world or the title was left: what was chosen there,
/// and where it left the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Left {
    /// What was chosen.
    pub choice: PauseChoice,
    /// Its gate.
    pub gate: Gate,
}

impl Left {
    /// Left by `choice`, the pointer as `gate` has it.
    pub const fn by(choice: PauseChoice, gate: Gate) -> Self {
        Left { choice, gate }
    }
}

/// What the menu shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseView {
    /// Its title.
    pub title: String,
    /// Its close mark.
    pub close: String,
    /// Its rows, each with what it does: a click on the `i`th is its
    /// choice.
    pub rows: Vec<(PauseChoice, String)>,
    /// How the last save went.
    pub note: String,
    /// Whether that save failed.
    pub failed: bool,
    /// What the pointer is over.
    pub hover: Option<HoverRef>,
    /// Whether the pointer holds it down.
    pub held: bool,
}

/// The menu's screen.
#[derive(Clone, Copy, Debug)]
pub struct PauseMenu {
    /// Whether the save made as it opened (or by its Save row) worked.
    saved: bool,
    hover: Option<HoverRef>,
    held: bool,
    gate: Gate,
}

impl PauseMenu {
    /// Its [`Screen::name`].
    // check-text: not player text, the screen's id
    pub const NAME: &str = "pause";

    /// The menu after a save that worked, or didn't.
    pub const fn new(saved: bool) -> Self {
        PauseMenu {
            saved,
            hover: None,
            held: false,
            gate: Gate::NEW,
        }
    }

    /// The same, opened over the screen of `gate`.
    #[must_use]
    pub fn after(mut self, gate: Gate) -> Self {
        self.gate = gate.next();
        self
    }

    /// Its rows on `platform`.
    pub fn choices(platform: &shuyi::ui::platform_facts::PlatformFacts) -> Vec<PauseChoice> {
        let mut rows = vec![
            PauseChoice::Resume,
            PauseChoice::Settings,
            PauseChoice::Save,
            PauseChoice::Title,
        ];
        if platform.can_quit() {
            rows.push(PauseChoice::Quit);
        }
        rows
    }

    /// What it shows.
    pub fn view(&self, ctx: &Ctx<Data>) -> PauseView {
        let note = if self.saved {
            "menu.saved"
        } else {
            "menu.not_saved"
        };
        PauseView {
            title: ctx.text("menu.heading").to_owned(),
            close: ctx.text("modal.close").to_owned(),
            rows: Self::choices(&ctx.platform)
                .into_iter()
                .map(|choice| (choice, ctx.text(choice.key()).to_owned()))
                .collect(),
            note: ctx.text(note).to_owned(),
            failed: !self.saved,
            hover: self.hover,
            held: self.held,
        }
    }
}

impl Screen<Data> for PauseMenu {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn is_overlay(&self) -> bool {
        true
    }

    /// None: it takes the pointer only (ADR-0011).
    fn actions(&self) -> Option<Vec<Action>> {
        Some(Vec::new())
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        let pointer = self.gate.pass(input.pointer(), input.ticks());
        let over = pointer.and_then(|p| p.over);
        pointing::cursor(ctx, over, |on| on.item != hit::OUTSIDE);
        self.hover = over.map(HoverRef::of);
        self.held = pointer.as_ref().is_some_and(HoverRef::held);
        let Some(hit) = pointer
            .and_then(|p| p.clicked)
            .filter(|h| h.widget == widget::MODAL)
        else {
            return Transition::None;
        };
        let choice = match hit.item {
            hit::BOX => return Transition::None,
            hit::OUTSIDE | hit::CLOSE => PauseChoice::Resume,
            row => match usize::try_from(row)
                .ok()
                .and_then(|row| Self::choices(&ctx.platform).get(row).copied())
            {
                Some(choice) => choice,
                None => return Transition::None,
            },
        };
        ctx.audio.menu(match choice {
            PauseChoice::Resume => MenuSound::Cancel,
            _ => MenuSound::Select,
        });
        Transition::pop_with(Left::by(choice, self.gate))
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let skin = crate::skin::of(&ctx.game);
        let look = Look::of(ctx).pointed(self.hover, self.held);
        glyph::paint(skin.as_ref(), &self.view(ctx), &look, buf);
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
