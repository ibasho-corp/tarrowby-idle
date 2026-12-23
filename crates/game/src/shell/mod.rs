//! The shell: the one root screen while a world is loaded (architecture
//! §13.4, ADR-0008). It owns the live [`Session`], the player's view of it
//! ([`state::UiState`]) and the last [`ShellView`] built, and keeps every
//! modal inside itself, so the world never stops under a dialog.
//!
//! Each frame, in order: the world moves onto new content after a hot
//! reload; the session plays the frame's ticks and the wall clock (and
//! the save is written when it asks); the view is built; input becomes
//! [`intent::Intent`]s; the intents become commands, a page change, a
//! modal, or (the header's Menu button) a save and the game's menu
//! ([`pause`]). It reads the pointer alone, never a key (ADR-0011), but
//! for what is typed in a search box.
//! Time spent under the menu is credited when the shell is back on
//! top: the wall clock's gap. The view is built again, so the tools'
//! scene (`play.ron`'s `/scene/data/...`) shows the frame's outcome.
//!
//! It draws through the skin of the game's files ([`crate::skin::of`]),
//! laid out by [`crate::skin::glyph::shell`]; tests
//! read [`Shell::view`], never its cells.

#[cfg(feature = "tools")]
pub mod cheats;
pub mod guide;
pub mod hint;
pub mod intent;
pub mod layout;
pub mod modal;
pub mod pause;
pub mod scroll;
pub mod state;
pub mod toasts;

use std::sync::Arc;

use rules::away::AwayReport;
use rules::event::StopReason;
use rules::kitchen::KitchenCmd;
use rules::state::Activity;
use rules::work::familiarity;
use rules::{ActionId, Command, Content, Event, Refusal};
use shuyi::prelude::*;
use shuyi::ui::input::PointerInput;
use shuyi::ui::storage::StorageError;

use crate::credits::CreditsScreen;
use crate::fmt::Fmt;
use crate::pages::search::SearchBox;
use crate::pages::settings::{self, Notice};
use crate::pages::{bank, bench_list, combat, kitchen, upgrade, workbench};
use crate::session::{FrameOut, Session, saves};
use crate::skin::{Look, widget};
use crate::sound::{self, Mood, Sounds, phrase};
use crate::stages::Action;
use crate::text::Text;
use crate::view::overlay::ToastKind;
use crate::view::sidebar::{self, SidebarParts};
use crate::view::{HoverRef, PageView, ScrollView, ShellView, header};
use crate::{Data, clock};

use intent::{Intent, ModalOpen, SelectRef};
use layout::{Head, Region, ShellLayout};
use pause::{PauseChoice, PauseMenu};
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
    /// What is heard.
    sounds: Sounds,
    /// The clicks a debug channel asked for, one a frame.
    #[cfg(feature = "tools")]
    script: std::collections::VecDeque<cheats::Click>,
}

impl Shell {
    /// Its [`Screen::name`].
    // check-text: not player text, the screen's id
    pub const NAME: &str = "shell";

    /// The shell of `session`, on the first page that shows.
    pub fn new(session: Session) -> Self {
        let own = session.sim.content.clone();
        let mut ui = UiState::on(sidebar::first_page(&session.sim));
        ui.bank.seen = Some(bank::holdings(&session.sim, false));
        ui.pantry.seen = Some(bank::holdings(&session.sim, true));
        Shell {
            session,
            ui,
            view: ShellView::default(),
            own,
            save_failed: None,
            sounds: Sounds::default(),
            #[cfg(feature = "tools")]
            script: std::collections::VecDeque::new(),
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
        let kept = self.ui.guide.kept;
        *self = Shell::new(session);
        self.ui.guide.kept = kept;
    }

    /// The shell's regions on `ctx`'s console, the page under `head`.
    pub fn layout(ctx: &Ctx<Data>, head: Head) -> ShellLayout {
        let spec = ctx.console;
        let cells = Rect::new(0, 0, i32::from(spec.cols), i32::from(spec.rows));
        let cell = (i32::from(spec.cell_w), i32::from(spec.cell_h));
        ShellLayout::in_region(Region::new(cells, cell), head)
    }

    /// Builds the view of the world and the player's state now.
    pub fn rebuild(&mut self, ctx: &Ctx<Data>) {
        let Shell {
            session, ui, view, ..
        } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        let fmt = Fmt::of(ctx);
        if kitchen::shown(sim, ui) {
            kitchen::settle(sim, &mut ui.kitchen);
        } else {
            // What was learned is no news once the player looks elsewhere.
            ui.kitchen.last = None;
            if crate::pages::page_of(sim, ui).is_some_and(|(_, p)| kitchen::lists_recipes(p)) {
                bench_list::settle(sim, ui, &text, workbench::list_cells(&text));
            }
        }
        upgrade::settle(sim, ui);
        let page = intent::page_view(&ui.page, &text, sim, ui);
        let layout = Self::layout(ctx, Head::of(&page));
        let rows = sidebar::rows(sim, &ui.folded);
        let guide = ui.guide.view(sim, &text);
        let shown = SidebarParts::of(&layout.sidebar, guide.is_some()).list_rows(rows.len());
        let side = ScrollView::new(ui.sidebar_scroll, shown, rows.len());
        ui.sidebar_scroll = side.first;
        let scroll = crate::skin::glyph::scroll::window(&page, ui.scroll(), &layout);
        if ui.scroll() != scroll.first {
            ui.scrolls.insert(ui.page.clone(), scroll.first);
        }
        let modal = modal::shown(sim, ui, &layout.modal, &text, &fmt);
        ui.modal_scroll = modal.as_ref().map_or(0, |m| m.scroll.first);
        *view = ShellView {
            sidebar: sidebar::build(sim, &rows, &ui.folded, &ui.page, side, &text, &fmt),
            header: header::build(sim, &ui.page, &text, &fmt),
            page,
            scroll,
            hint: String::new(),
            toasts: ui.toasts.views(&text, &fmt),
            floaters: ui.toasts.floater_views(),
            guide,
            modal,
            hover: ui.hover,
            held: ui.held,
        };
        if !matches!(sim.world.activity, Activity::Idle) {
            ui.stopped = None;
        }
        view.header.stopped = ui.stopped.as_ref().map(|why| {
            let why = toasts::stop_words(why, sim, &text);
            text.ctx().text_with("toast.stopped", &[("why", &why)])
        });
        let aim = guide::target(&ui.guide, sim, &view.sidebar.rows, ui.page.id(), &view.page);
        if let Some(note) = &mut view.guide {
            note.target = aim.filter(|_| view.modal.is_none());
        }
        view.hint = hint::of(view, &text);
    }

    /// The intents of this frame's pointer, `other` when a button besides
    /// the first went down (a right-click). A scroll bar takes it first,
    /// then a modal, then what it landed on.
    fn input(&mut self, pointer: &PointerInput, other: bool, layout: &ShellLayout) -> Vec<Intent> {
        let Shell { ui, view, .. } = self;
        let barred = scroll::pointer(view, layout, ui, pointer);
        ui.hover = pointer.over.filter(|_| ui.grab.is_none()).map(HoverRef::of);
        ui.held = HoverRef::held(pointer);
        let mut intents = Vec::new();
        if barred {
            if pointer.pressed {
                // As a press anywhere on the page does.
                ui.bench.menu = None;
                ui.room_mut().menu = None;
            }
            return intents;
        }
        if let Some(modal) = &view.modal {
            intents.extend(modal::pointer(modal, ui, pointer));
        }
        if let Some(hit) = pointer.clicked {
            let item = usize::try_from(hit.item).unwrap_or(usize::MAX);
            match hit.widget {
                widget::TOAST => ui.toasts.dismiss(item),
                widget::GUIDE if hit.item == guide::item::CLOSE => {
                    intents.push(Intent::PutGuideAway);
                }
                widget::GUIDE => intents.push(Intent::Guide),
                widget::SIDEBAR => intents.extend(sidebar::row_intent(&view.sidebar, item)),
                widget::HEADER if hit.item == header::MENU => intents.push(Intent::Pause),
                widget::HEADER if hit.item == header::RESTED => {
                    let kept = view.header.rested.as_ref().is_some_and(|r| r.kept);
                    let keep = rules::settings::SettingCmd::KeepRested(!kept);
                    intents.push(Intent::Run(Command::Setting(keep)));
                }
                widget::HEADER if hit.item == header::MEAL => {
                    intents.push(Intent::Open(intent::PageRef::Pantry));
                }
                widget::HEADER if hit.item == header::STOP => {
                    intents.push(Intent::Run(Command::Stop));
                }
                _ => {}
            }
        }
        if view.modal.is_none() {
            if other && intent::page_item_menu(&view.page, ui, pointer.over) {
                return intents;
            }
            intents.extend(intent::page_pointer(&view.page, ui, pointer));
        }
        if let Some(on) = pointer.clicked {
            self.sounds.click(on, &intents);
        }
        intents
    }

    /// Carries out `intents`: the last of them that pauses saves and
    /// opens the game's menu.
    fn run(&mut self, ctx: &mut Ctx<Data>, intents: Vec<Intent>) -> Transition<Data> {
        let (mut pause, mut credits) = (false, false);
        for intent in intents {
            match intent {
                Intent::Run(command) => match self.apply(&command) {
                    Ok(events) => {
                        self.sounds.ran(&command);
                        self.show_events(ctx, &events);
                    }
                    Err(refusal) => self.refused(ctx, &refusal),
                },
                Intent::Open(page) => {
                    self.leave_bank();
                    self.ui.page = page;
                    self.ui.bench.leave();
                    self.ui.shop.pick = None;
                }
                Intent::Guide => {
                    self.leave_bank();
                    let Shell { session, ui, .. } = self;
                    guide::go(ui, &session.sim);
                    ui.shop.pick = None;
                }
                Intent::Go(place) => {
                    guide::go_to(&mut self.ui, &self.session.sim, &place);
                }
                Intent::Upgrade(thing) => {
                    self.leave_bank();
                    upgrade::go(&mut self.ui, &self.session.sim, thing);
                }
                Intent::PutGuideAway => {
                    self.ui.guide.kept.away = true;
                    self.ui.guide.kept.write(ctx);
                }
                Intent::Tab(tab) => {
                    let page = self.ui.page.clone();
                    self.ui.selection.remove(&page);
                    self.ui.scrolls.remove(&page);
                    self.ui.tabs.insert(page, tab);
                    self.ui.bench.leave();
                }
                Intent::Select(SelectRef::Body(i) | SelectRef::Detail(i)) => {
                    self.ui.selection.insert(self.ui.page.clone(), i);
                }
                Intent::Modal(modal) => self.ui.open(modal),
                Intent::Close => self.ui.modal = None,
                Intent::Pause => pause = true,
                Intent::Fold(group) => self.ui.fold(&group),
                Intent::Export => {
                    saves::offer(ctx, &self.session, clock::now_ms());
                    self.ui.notice = Some(Notice::Exported);
                }
                Intent::Import => {
                    saves::ask(ctx);
                    self.ui.notice = Some(Notice::Asked);
                }
                Intent::SwitchToast(kind) => {
                    let on = self.ui.toasts.off.contains(&kind);
                    self.ui.toasts.set_on(kind, on);
                }
                // A setting that can't be written holds until the game
                // closes.
                Intent::Fullscreen(on) => {
                    let _ = ctx.change_settings(|s| s.fullscreen = on);
                }
                Intent::Volume(group, volume) => {
                    settings::set_volume(ctx, group, volume);
                    self.sample(group);
                }
                Intent::Mute(group) => {
                    settings::mute(ctx, group);
                    self.sample(group);
                }
                Intent::Credits => credits = true,
            }
        }
        if pause {
            return self.menu(ctx);
        }
        if credits {
            self.let_go();
            return Transition::Push(Box::new(CreditsScreen::default()));
        }
        Transition::None
    }

    /// Has the world do `command`. A dish cooked to learn it keeps in mind
    /// the work it takes the place of; anything else done instead forgets it. (Bringing
    /// a thing back to its best goes back by the rules, also while the game is
    /// closed.)
    fn apply(&mut self, command: &Command) -> Result<Vec<Event>, Refusal> {
        let was = kitchen::again(&self.session.sim);
        let events = self.session.apply(command)?;
        match command {
            Command::Kitchen(KitchenCmd::Cook { .. }) => self.ui.kitchen.back = was,
            Command::Start { .. } | Command::Stop | Command::Fight(_) => {
                self.ui.kitchen.back = None;
            }
            _ => {}
        }
        Ok(events)
    }

    /// Goes back to the work a dish took the place of, now that it is
    /// learned or couldn't be cooked. Work that can't go on says why, as if it had stopped.
    fn go_back(&mut self) {
        let idle = matches!(self.session.sim.world.activity, Activity::Idle);
        let Some(back) = self.ui.kitchen.back.take().filter(|_| idle) else {
            return;
        };
        if let Err(why) = self.session.apply(&back) {
            self.ui.stopped = Some(rules::work::stop_of(&why));
        }
    }

    /// The search box of the page shown.
    fn search(&mut self) -> &mut SearchBox {
        match self.view.page {
            PageView::Bank(_) => &mut self.ui.room_mut().search,
            _ => &mut self.ui.bench.search,
        }
    }

    /// What was in the bank or the pantry has been seen, once the player
    /// looks elsewhere; its item menu closes and its search takes no more
    /// typing.
    fn leave_bank(&mut self) {
        bank::seen_all(&mut self.ui, &self.session.sim);
        let room = self.ui.room_mut();
        room.menu = None;
        room.search.typing = None;
    }

    /// Lets go of what the pointer was over: another screen covers it.
    fn let_go(&mut self) {
        self.ui.hover = None;
        self.ui.held = false;
        self.ui.grab = None;
    }

    /// Plays what says how loud the sound group at `group` of
    /// [`settings::VOLUMES`] is now.
    fn sample(&mut self, group: usize) {
        if let Some((id, _)) = settings::VOLUMES.get(group) {
            self.sounds.say(sound::sample(id));
        }
    }

    /// Saves, and opens the game's menu, which says how the save went.
    fn menu(&mut self, ctx: &mut Ctx<Data>) -> Transition<Data> {
        self.save(ctx);
        self.let_go();
        Transition::Push(Box::new(PauseMenu::new(self.save_failed.is_none())))
    }

    /// Shows what a frame did: its events as toasts and floaters; an away
    /// run that closed as its report (or a toast, for a short one).
    fn show_frame(&mut self, ctx: &Ctx<Data>, out: FrameOut) {
        self.show_events(ctx, &out.events);
        if let Some(report) = out.away_over {
            let learned = self.learned_away(&report);
            if let Some((why, _)) = &report.stopped
                && !(learned.is_some() && *why == StopReason::UntilMet)
            {
                self.ui.stopped = Some(why.clone());
            }
            match modal::after_away(report) {
                Ok(open) => {
                    self.ui.toasts.clear();
                    self.ui.open(open);
                }
                Err(part) => self.ui.toasts.add(part),
            }
            // After the card, which clears the toasts.
            if let Some(action) = learned {
                self.show_events(ctx, &[Event::Learned { action }]);
            }
            self.go_back();
        }
    }

    /// The dish that was cooked to learn it as the player left, and is
    /// learned: the report counts it as work done.
    fn learned_away(&self, report: &AwayReport) -> Option<ActionId> {
        let sim = &self.session.sim;
        let action = report
            .activity_at_start
            .filter(|_| report.completions > 0)?;
        let def = sim.content.actions.get(action);
        let once = familiarity::completions(&sim.world, action) == 1;
        let new = def.hidden && once && !sim.world.kitchen.learned.contains(&action);
        new.then_some(action)
    }

    /// Shows `events` as toasts and floaters, and a kill's drops on the
    /// combat page's loot line; the work stopping on a full
    /// bank opens the bank-full notice, if nothing else is open.
    fn show_events(&mut self, ctx: &Ctx<Data>, events: &[Event]) {
        let Shell {
            session,
            ui,
            sounds,
            ..
        } = self;
        let sim = &session.sim;
        let once = |e: &Event| matches!(e, Event::Learned { .. } | Event::Restored { .. });
        let learned = events.iter().any(once);
        for event in events {
            // One dish cooked to learn it, or a thing back at its best: nothing went wrong.
            if let Event::Stopped { why } = event
                && !(learned && *why == StopReason::UntilMet)
            {
                ui.stopped = Some(why.clone());
            }
            if let Event::Learned { action } = event
                && !ui.kitchen.moved
            {
                ui.kitchen.last = Some(sim.content.actions.get(*action).id.clone());
            }
        }
        let text = Text::over(ctx, &sim.content.text);
        combat::note(&mut ui.loot, sim, events);
        sounds.events(sim, events);
        ui.toasts.events(events, sim, &text, &Fmt::of(ctx));
        // A kill's drops are laid out on the page itself.
        if matches!(self.view.page, PageView::Combat(_)) {
            ui.toasts.drop_kind(ToastKind::Got);
        }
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
        if events.iter().any(|e| matches!(e, Event::Stopped { .. })) {
            self.go_back();
        }
    }

    /// Shows why a command was refused: a toast, and for a full bank its
    /// notice.
    fn refused(&mut self, ctx: &Ctx<Data>, refusal: &Refusal) {
        self.sounds.say(phrase::DENIED);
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
        let clicking =
            !self.script.is_empty() || ctx.debug_view.on().any(|id| id.starts_with(cheats::CLICK));
        for id in on {
            // Time passes once the clicks asked for with it are played.
            if id == cheats::AWAY_1H && clicking {
                continue;
            }
            ctx.debug_view.set(&id, false);
            cheats::run(&mut self.session, &id);
        }
        let clicks: Vec<String> = ctx
            .debug_view
            .on()
            .filter(|id| id.starts_with(cheats::CLICK))
            .map(str::to_owned)
            .collect();
        for id in clicks {
            ctx.debug_view.set(&id, false);
            self.script.extend(cheats::clicks(&id));
        }
        let shows: Vec<String> = ctx
            .debug_view
            .on()
            .filter(|id| id.starts_with(cheats::SHOW))
            .map(str::to_owned)
            .collect();
        for id in shows {
            ctx.debug_view.set(&id, false);
            let Shell { session, ui, .. } = self;
            let text = Text::over(ctx, &session.sim.content.text);
            cheats::show(ui, &session.sim, &text, &id);
        }
    }

    /// The intents of the script's next click, as the pointer's gives
    /// them.
    #[cfg(feature = "tools")]
    fn scripted(&mut self, layout: &ShellLayout) -> Vec<Intent> {
        let Some(click) = self.script.pop_front() else {
            return Vec::new();
        };
        if let Some(words) = click.typed() {
            words.clone_into(&mut self.search().query);
            return Vec::new();
        }
        let Some((pointer, other)) = click.pointer(&self.view) else {
            return Vec::new();
        };
        self.input(&pointer, other, layout)
    }
}

impl Screen<Data> for Shell {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    /// None: it reads the pointer alone (ADR-0011).
    fn actions(&self) -> Option<Vec<Action>> {
        Some(Vec::new())
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data> {
        if !Arc::ptr_eq(&self.own, &ctx.game.own) {
            self.own = ctx.game.own.clone();
            // Its action's number may be another's now.
            self.ui.kitchen.back = None;
            // A world that doesn't move stays on its old content.
            let _ = self.session.reload(self.own.clone());
        }
        #[cfg(feature = "tools")]
        self.cheats(ctx);
        let out = self.session.frame(input.ticks(), clock::now_ms());
        if out.save_now {
            self.save(ctx);
        }
        self.ui.toasts.hold = matches!(self.ui.modal, Some(ModalOpen::Away(_)))
            || self.session.sim.world.away.is_some();
        self.ui.toasts.tick(input.ticks());
        let kept = self.ui.guide.kept;
        self.ui.guide.tick(&self.session.sim, input.ticks());
        if self.ui.guide.kept != kept {
            self.ui.guide.kept.write(ctx);
        }
        self.show_frame(ctx, out);
        self.rebuild(ctx);
        if self.search().type_into(input, ctx) {
            self.ui.scrolls.remove(&self.ui.page);
        }
        let layout = Self::layout(ctx, Head::of(&self.view.page));
        // The mouse's other buttons come as presses of their own.
        let other = input.pressed_chords().iter().any(|c| c.key.is_mouse());
        #[cfg_attr(
            not(feature = "tools"),
            expect(unused_mut, reason = "the click script's")
        )]
        let mut intents = if let Some(pointer) = input.pointer() {
            self.input(pointer, other, &layout)
        } else {
            self.ui.hover = None;
            self.ui.held = false;
            Vec::new()
        };
        #[cfg(feature = "tools")]
        intents.extend(self.scripted(&layout));
        let transition = self.run(ctx, intents);
        self.rebuild(ctx);
        self.sounds
            .frame(ctx, input.ticks(), Mood::of(&self.view.page));
        transition
    }

    /// Back on top from the game's menu: does what was chosen there, and
    /// goes on (the wall clock credits the time it was covered).
    fn uncovered(&mut self, ctx: &mut Ctx<Data>, result: Option<ScreenResult>) -> Transition<Data> {
        match result.and_then(ScreenResult::take::<PauseChoice>) {
            Some(PauseChoice::Save) => return self.menu(ctx),
            Some(PauseChoice::Title) => {
                self.save(ctx);
                return Transition::Pop;
            }
            Some(PauseChoice::Quit) => {
                self.save(ctx);
                return Transition::Quit;
            }
            Some(PauseChoice::Settings) => {
                self.run(ctx, vec![Intent::Open(intent::PageRef::Settings)]);
            }
            Some(PauseChoice::Resume) | None => {}
        }
        self.rebuild(ctx);
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let now = self.session.sim.world.now.0;
        let (over, held) = (self.view.hover, self.view.held);
        #[cfg(feature = "tools")]
        let (over, held) = match ctx.debug_view.on().find_map(cheats::pretended) {
            Some((over, held)) => (Some(over), held),
            None => (over, held),
        };
        let look = Look::of(ctx).pointed(over, held).at(now);
        let layout = ShellLayout::of(buf, Head::of(&self.view.page));
        let skin = crate::skin::of(&ctx.game);
        crate::skin::glyph::shell::paint(skin.as_ref(), &self.view, &layout, &look, buf);
        #[cfg(feature = "tools")]
        if ctx.debug_view.is_on(cheats::LOOK_KIT) {
            let rims = bank::rarity_names(&Text::of(ctx));
            crate::skin::glyph::specimen::paint(skin.as_ref(), &rims, &look, buf);
        }
        #[cfg(feature = "tools")]
        if let Some(page) = ctx.debug_view.on().find_map(cheats::motions) {
            let content = &self.session.sim.content;
            crate::skin::glyph::specimen::motions(skin.as_ref(), content, page, &look, buf);
        }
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
