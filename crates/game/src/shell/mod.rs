//! The shell: the one root screen while a world is loaded (architecture
//! §13.4, ADR-0008). It owns the live [`Session`], the player's view of it
//! ([`state::UiState`]) and the last [`ShellView`] built, and keeps every
//! modal inside itself, so the world never stops under a dialog.
//!
//! Each frame, in order: the world moves onto new content after a hot
//! reload; the session plays the frame's ticks and the wall clock (and
//! the save is written when it asks); the view is built; input becomes
//! [`intent::Intent`]s; the intents become commands, a page change, a
//! modal, or (`Cancel` at the top) a save and the engine's pause menu.
//! Time spent under the pause menu is credited when the shell is back on
//! top: the wall clock's gap. The view is built again, so the tools'
//! scene (`play.ron`'s `/scene/data/...`) shows the frame's outcome.
//!
//! It draws through the glyph skin ([`crate::skin::glyph::shell`]); tests
//! read [`Shell::view`], never its cells.

#[cfg(feature = "tools")]
pub mod cheats;
pub mod focus;
pub mod intent;
pub mod layout;
pub mod modal;
pub mod state;
pub mod toasts;

use std::sync::Arc;

use rules::event::StopReason;
use rules::{Content, Event, Refusal};
use shuyi::prelude::*;
use shuyi::ui::frame::Hit;
use shuyi::ui::frame::color::KEY;
use shuyi::ui::screens::run::{PauseMenu, RunChoice};
use shuyi::ui::storage::StorageError;

use crate::fmt::Fmt;
use crate::pages::settings::Notice;
use crate::pages::{bank, combat};
use crate::session::{FrameOut, Session, saves};
use crate::skin::glyph::GlyphSkin;
use crate::skin::{Ink, Look, widget};
use crate::stages::Action;
use crate::text::Text;
use crate::view::sidebar::{self, SidebarParts};
use crate::view::{FocusRegion, ShellView, header, help_spans};
use crate::{Data, clock};

use focus::Focus;
use intent::{Intent, ModalOpen, SelectRef};
use layout::{Region, ShellLayout};
use state::UiState;

/// The live world's screen.
#[derive(Debug)]
pub struct Shell {
    session: Session,
    /// What the player is looking at.
    ui: UiState,
    /// The view last built.
    view: ShellView,
    /// The content the world was last moved onto.
    own: Arc<Content>,
    /// Why the last save failed, until one works.
    save_failed: Option<StorageError>,
}

impl Shell {
    /// Its [`Screen::name`].
    // check-text: not player text, the screen's id
    pub const NAME: &str = "shell";

    /// The shell of `session`, on the first page that shows.
    pub fn new(session: Session) -> Self {
        let own = session.sim.content.clone();
        let mut ui = UiState::on(sidebar::first_page(&session.sim));
        ui.bank.seen = Some(bank::holdings(&session.sim));
        Shell {
            session,
            ui,
            view: ShellView::default(),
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

    /// The view last built: what the frame shows.
    pub fn view(&self) -> &ShellView {
        &self.view
    }

    /// What the player is looking at.
    pub fn ui(&self) -> &UiState {
        &self.ui
    }

    /// What the player is looking at, to change (tests and tools).
    pub fn ui_mut(&mut self) -> &mut UiState {
        &mut self.ui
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

    /// Replaces the world with `session`'s (an imported save), on its
    /// first page.
    pub fn replace(&mut self, session: Session) {
        *self = Shell::new(session);
    }

    /// The shell's regions on `ctx`'s console.
    pub fn layout(ctx: &Ctx<Data>) -> ShellLayout {
        let spec = ctx.console;
        let cells = Rect::new(0, 0, i32::from(spec.cols), i32::from(spec.rows));
        let cell = (i32::from(spec.cell_w), i32::from(spec.cell_h));
        ShellLayout::in_region(Region::new(cells, cell))
    }

    /// Builds the view of the world and the player's state now.
    pub fn rebuild(&mut self, ctx: &Ctx<Data>) {
        let Shell {
            session, ui, view, ..
        } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        let fmt = Fmt::of(ctx);
        let rows = sidebar::rows(sim, &ui.folded);
        let footer = sidebar::char_lines(sim, &text, fmt.decimal()).len();
        let shown = SidebarParts::of(&Self::layout(ctx).sidebar, footer).list_rows();
        ui.sidebar.set_len(rows.len());
        let window = ui.sidebar.window(shown);
        let focused = (ui.focus == Focus::Sidebar).then(|| ui.sidebar.focus());
        let page = intent::page_view(&ui.page, &text, sim, ui);
        let help = match ui.focus.region() {
            FocusRegion::Sidebar => "shell.help_sidebar",
            _ => "shell.help",
        };
        *view = ShellView {
            sidebar: sidebar::build(
                sim,
                &rows,
                &ui.folded,
                &ui.page,
                window.start,
                shown,
                focused,
                &text,
                &fmt,
            ),
            header: header::build(sim, &ui.page, &text, &fmt),
            page,
            help: help_spans(&ctx.text_styled(help, &[])),
            toasts: ui.toasts.views(&text, &fmt),
            floaters: ui.toasts.floater_views(),
            modal: modal::shown(sim, ui, &text, &fmt),
            focus: ui.focus.view(ui.sidebar.focus()),
        };
    }

    /// The intents of this frame's input, the keys' focus moved on the
    /// way: the pointer first (hover moves the focus only on a frame it
    /// moved), then each action in turn. While the page takes typing
    /// (`typing`, the bank's search box), the actions are the box's.
    fn input(&mut self, input: &FrameInput<Action>, typing: bool) -> Vec<Intent> {
        let Shell { ui, view, .. } = self;
        let mut intents = Vec::new();
        let shown = usize::from(view.sidebar.shown);
        if let Some(pointer) = input.pointer() {
            // A modal takes the pointer first; a toast's click takes it
            // away.
            if let Some(modal) = &view.modal {
                intents.extend(modal::pointer(modal, ui, pointer));
            }
            if let Some(hit) = pointer.clicked.filter(|h| h.widget == widget::TOAST) {
                ui.toasts
                    .dismiss(usize::try_from(hit.item).unwrap_or(usize::MAX));
            }
            let sidebar_row = |hit: Option<Hit>| {
                hit.filter(|h| h.widget == widget::SIDEBAR)
                    .and_then(|h| usize::try_from(h.item).ok())
            };
            if pointer.moved
                && let Some(row) = sidebar_row(pointer.over)
            {
                ui.focus = Focus::Sidebar;
                ui.sidebar = std::mem::take(&mut ui.sidebar).at(row);
            }
            if let Some(row) = sidebar_row(pointer.clicked) {
                ui.focus = Focus::Sidebar;
                ui.sidebar = std::mem::take(&mut ui.sidebar).at(row);
                intents.extend(focus::row_intent(&view.sidebar, row));
            }
            if pointer.wheel != 0 && sidebar_row(pointer.over).is_some() {
                ui.sidebar.scroll_by(-pointer.wheel, shown, |_| true);
            }
            if view.modal.is_none() {
                intents.extend(intent::page_pointer(&view.page, ui, pointer));
            }
        }
        let page_regions = intent::page_regions(&view.page);
        let actions: &[Action] = if typing { &[] } else { &input.actions };
        for &action in actions {
            let closable = view.modal.as_ref().map(crate::view::ModalView::closable);
            if closable.is_none() {
                if action == Action::CANCEL && intent::page_close(&view.page, ui) {
                    continue;
                }
                if action == Action::ItemMenu
                    && intent::page_item_menu(&view.page, ui, input.pointer().and_then(|p| p.over))
                {
                    continue;
                }
            }
            if action == Action::CANCEL {
                intents.push(if closable == Some(true) {
                    Intent::Close
                } else {
                    Intent::Pause
                });
                continue;
            }
            // Under a modal the keys reach nothing else.
            if closable.is_some() {
                continue;
            }
            if let Some(page) = intent::shortcut(action) {
                if view.sidebar.rows.iter().any(|row| row.id == page.id()) {
                    intents.push(Intent::Open(page));
                }
                continue;
            }
            if matches!(action, Action::NextRegion | Action::PrevRegion) {
                let regions = focus::regions(page_regions);
                ui.focus = focus::step_region(ui.focus, &regions, action == Action::NextRegion);
                continue;
            }
            if ui.focus == Focus::Sidebar {
                intents.extend(
                    focus::sidebar_action(&view.sidebar, ui, action, page_regions)
                        .unwrap_or_default(),
                );
            } else {
                match intent::page_action(&view.page, ui, action) {
                    Some(more) => intents.extend(more),
                    None if action == Action::LEFT => ui.focus = Focus::Sidebar,
                    None => {}
                }
            }
        }
        intents
    }

    /// Carries out `intents`: the last of them that pauses saves and
    /// opens the pause menu.
    fn run(&mut self, ctx: &mut Ctx<Data>, intents: Vec<Intent>) -> Transition<Data> {
        let mut pause = false;
        for intent in intents {
            match intent {
                Intent::Run(command) => match self.session.apply(&command) {
                    Ok(events) => self.show_events(ctx, &events),
                    Err(refusal) => self.refused(ctx, &refusal),
                },
                Intent::Open(page) => {
                    self.ui.page = page;
                    self.ui.bank.menu = None;
                    self.ui.shop.pick = None;
                }
                Intent::Tab(tab) => {
                    let page = self.ui.page.clone();
                    self.ui.selection.remove(&page);
                    self.ui.scrolls.remove(&page);
                    self.ui.tabs.insert(page, tab);
                }
                Intent::Select(SelectRef::Body(i) | SelectRef::Detail(i)) => {
                    self.ui.selection.insert(self.ui.page.clone(), i);
                }
                Intent::Modal(modal) => self.ui.open(modal),
                Intent::Close => self.ui.modal = None,
                Intent::Pause => pause = true,
                Intent::Scroll(rows) => self.ui.scroll(rows),
                Intent::Fold(group) => self.ui.fold(&group),
                Intent::Export => {
                    saves::offer(ctx, &self.session, clock::now_ms());
                    self.ui.notice = Some(Notice::Exported);
                }
                Intent::Import => {
                    saves::ask(ctx);
                    self.ui.notice = Some(Notice::Asked);
                }
                Intent::ToggleToast(kind) => {
                    let on = self.ui.toasts.off.contains(&kind);
                    self.ui.toasts.set_on(kind, on);
                }
            }
        }
        if pause {
            self.save(ctx);
            return Transition::Push(Box::new(PauseMenu::new()));
        }
        Transition::None
    }

    /// Shows what a frame did: its events as toasts and floaters; an away
    /// run that closed as its report (or a toast, for a short one).
    fn show_frame(&mut self, ctx: &Ctx<Data>, out: FrameOut) {
        self.show_events(ctx, &out.events);
        if let Some(report) = out.away_over {
            match modal::after_away(report) {
                Ok(open) => self.ui.open(open),
                Err(part) => self.ui.toasts.add(part),
            }
        }
    }

    /// Shows `events` as toasts and floaters, and a kill's drops on the
    /// combat page's loot line; the work stopping on a full
    /// bank opens the bank-full notice, if nothing else is open.
    fn show_events(&mut self, ctx: &Ctx<Data>, events: &[Event]) {
        let Shell { session, ui, .. } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        combat::note(&mut ui.loot, sim, events);
        ui.toasts.events(events, sim, &text, &Fmt::of(ctx));
        let full = events.iter().any(|e| {
            matches!(
                e,
                Event::Stopped {
                    why: StopReason::BankFull
                }
            )
        });
        if full && ui.modal.is_none() {
            ui.open(ModalOpen::StorageFull);
        }
    }

    /// Shows why a command was refused: a toast, and for a full bank its
    /// notice.
    fn refused(&mut self, ctx: &Ctx<Data>, refusal: &Refusal) {
        let Shell { session, ui, .. } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        let why = toasts::refusal_words(refusal, sim, &text);
        ui.toasts.add(toasts::Part::Refused(why));
        if *refusal == Refusal::BankFull && ui.modal.is_none() {
            ui.open(ModalOpen::StorageFull);
        }
    }

    /// Runs the cheat channels turned on, each once.
    #[cfg(feature = "tools")]
    fn cheats(&mut self, ctx: &mut Ctx<Data>) {
        let on: Vec<String> = ctx
            .debug_view
            .on()
            .filter(|id| cheats::ALL.contains(id))
            .map(str::to_owned)
            .collect();
        for id in on {
            if id == cheats::CLICK_FIRST {
                continue;
            }
            ctx.debug_view.set(&id, false);
            cheats::run(&mut self.session, &id);
        }
    }

    /// The intents of the click channel, once, as a click on the frame's
    /// view gives them: the first card's, or a workbench's button.
    #[cfg(feature = "tools")]
    fn debug_click(&self, ctx: &mut Ctx<Data>) -> Vec<Intent> {
        use crate::view::PageView;
        if !ctx.debug_view.is_on(cheats::CLICK_FIRST) {
            return Vec::new();
        }
        ctx.debug_view.set(cheats::CLICK_FIRST, false);
        match &self.view.page {
            PageView::Cards(view) => crate::pages::cards::click(view, 0),
            PageView::Workbench(view) => crate::pages::workbench::press(view),
            _ => Vec::new(),
        }
    }
}

impl Screen<Data> for Shell {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn actions(&self) -> Option<Vec<Action>> {
        Some(vec![
            Action::UP,
            Action::DOWN,
            Action::LEFT,
            Action::RIGHT,
            Action::CONFIRM,
            Action::CANCEL,
            Action::NextRegion,
            Action::PrevRegion,
            Action::NextTab,
            Action::PrevTab,
            Action::ItemMenu,
            Action::Bulk,
            Action::Search,
            Action::GoBank,
            Action::GoShop,
            Action::GoCharacter,
            Action::GoCombat,
            Action::GoLog,
        ])
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        if !Arc::ptr_eq(&self.own, &ctx.game.own) {
            self.own = ctx.game.own.clone();
            // A world that doesn't move stays on its old content.
            let _ = self.session.reload(self.own.clone());
        }
        #[cfg(feature = "tools")]
        self.cheats(ctx);
        let out = self.session.frame(input.ticks(), clock::now_ms());
        if out.save_now {
            self.save(ctx);
        }
        self.ui.toasts.tick(input.ticks());
        self.show_frame(ctx, out);
        self.rebuild(ctx);
        let typing =
            self.ui.page == intent::PageRef::Bank && bank::type_search(&mut self.ui, input, ctx);
        #[cfg_attr(
            not(feature = "tools"),
            expect(unused_mut, reason = "the click channel's")
        )]
        let mut intents = self.input(input, typing);
        #[cfg(feature = "tools")]
        intents.extend(self.debug_click(ctx));
        let transition = self.run(ctx, intents);
        self.rebuild(ctx);
        transition
    }

    /// Back on top: from the pause menu's "back to the title", save and
    /// leave; else go on (the wall clock credits the time it was covered).
    fn uncovered(&mut self, ctx: &mut Ctx<Data>, result: Option<ScreenResult>) -> Transition<Data> {
        if result.and_then(ScreenResult::take::<RunChoice>) == Some(RunChoice::Title) {
            self.save(ctx);
            return Transition::Pop;
        }
        self.rebuild(ctx);
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let look = Look::of(ctx);
        let key = ctx.palette.lookup(KEY).unwrap_or(look.ink(Ink::Ochre));
        let layout = ShellLayout::of(buf);
        crate::skin::glyph::shell::paint(GlyphSkin::game(), &self.view, &layout, &look, key, buf);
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
