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

pub mod again;
pub mod amount;
pub mod asks;
#[cfg(feature = "tools")]
pub mod cheats;
pub mod finds;
pub mod guide;
pub mod hint;
pub mod intent;
pub mod layout;
pub mod modal;
pub mod news;
pub mod off;
pub mod pause;
pub mod pets;
pub mod prefs;
pub mod scroll;
pub mod state;
pub mod toasts;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use rules::away::AwayReport;
use rules::bank_cmd::BankCmd;
use rules::combat::CombatEvent;
use rules::event::StopReason;
use rules::state::Activity;
use rules::units::Pts;
use rules::{Command, Content, Event, ItemId, Refusal, Sim};
use shuyi::prelude::*;
use shuyi::ui::input::PointerInput;
use shuyi::ui::player_files::Folder;
use shuyi::ui::storage::StorageError;

use crate::credits::CreditsScreen;
use crate::fmt::Fmt;
use crate::pages::almanac::left::LeftPage;
use crate::pages::almanac::{Entry, book};
use crate::pages::bank_hold::HoldUi;
use crate::pages::in_use;
use crate::pages::kit_list;
use crate::pages::search::SearchBox;
use crate::pages::settings::{self, Notice};
use crate::pages::{
    self, bank, bank_select, bank_sort, bench_list, bundles, collection, combat, ends, kitchen,
    need, roads, upgrade, workbench, yard,
};
use crate::pointing::{self, Gate};
use crate::session::run::{self as ended, Run};
use crate::session::saves::{self, Wrote};
use crate::session::system::Mail;
use crate::session::{FrameOut, STEPS_PER_SECOND, Session};
use crate::skin::measure::Measure;
use crate::skin::{Look, widget};
use crate::sound::{self, Mood, Sounds, phrase};
use crate::stages::Action;
use crate::text::Text;
use crate::title::load_failed;
use crate::view::header::HeaderView;
use crate::view::sidebar::{self, SidebarParts};
use crate::view::{HoverRef, PageView, ScrollView, ShellView, header};
use crate::{Data, clock};
use rules::save::LoadNotes;

use intent::{Intent, ModalOpen, SelectRef};
use layout::{Head, Region, ShellLayout};
use modal::ConfirmOpen;
use pause::{Left, PauseChoice, PauseMenu};
use prefs::Prefs;
use state::{Lost, Shown, UiState};

/// How many skills that were cut a line of the log names: as many as fit in it.
const CUT_IN_LINE: usize = 4;

/// The live world's screen.
#[derive(Debug)]
pub struct Shell {
    session: Session,
    /// What the player is looking at.
    ui: UiState,
    /// Commands that go on, one in each frame ([`Intent::RunAll`]). All of them are done
    /// before the player leaves the page, the game or the screen: none ever meets another
    /// game ([`Shell::finish`]).
    rest: VecDeque<Command>,
    /// The view last built.
    view: ShellView,
    /// The content the world was last moved onto.
    own: Arc<Content>,
    /// Why the last save failed, until one works.
    save_failed: Option<StorageError>,
    /// What the system hook left for the next frame.
    pub mail: Vec<Mail>,
    /// The screens' settings last written.
    prefs: Prefs,
    /// What is heard.
    sounds: Sounds,
    /// What the pointer may do since the screen last changed.
    gate: Gate,
    /// The screen last built.
    shown: Option<Shown>,
    /// The game's menu or the credits lie over it, or did till this frame.
    covered: bool,
    /// The clicks a debug channel asked for, one a frame.
    #[cfg(feature = "tools")]
    script: std::collections::VecDeque<cheats::Click>,
}

/// Says in `header` when the work under way stops, or why the last one did.
fn stops(header: &mut HeaderView, ui: &UiState, sim: &Sim, text: &Text<'_>, fmt: &Fmt) {
    if let Some(active) = &mut header.active {
        active.ends = ui.ends.strip(sim, text, fmt);
        active.then = ui.ends.then(sim, text);
    }
    header.stopped = ui.stopped.as_ref().map(|why| {
        let why = toasts::stop_words(why, sim, text);
        match ui.stopped {
            Some(StopReason::UntilMet) => text.get("stop.met"),
            _ => text.ctx().text_with("toast.stopped", &[("why", &why)]),
        }
    });
    header.finished = ui.stopped == Some(StopReason::UntilMet);
    let want = ui.stopped.as_ref().and_then(need::Want::of_stop);
    let lack = want.map(|want| need::plain(sim, want, true, text));
    header.lack = lack.filter(need::NeedView::leads);
}

/// Before a page is built: what the player's state on the pages is, as `sim` is now.
fn settle(sim: &rules::Sim, ui: &mut UiState, text: &Text<'_>) {
    if kitchen::shown(sim, ui) {
        kitchen::settle(sim, &mut ui.kitchen);
    } else {
        // What was learned is no news once the player looks elsewhere.
        ui.kitchen.last = None;
        if kitchen::shows_recipes(sim, ui) {
            bench_list::settle(sim, ui, text, workbench::list_cells(text));
        }
    }
    upgrade::settle(sim, ui);
    book::settle(sim, ui, text);
    bank::settle(sim, ui, text);
}

impl Shell {
    /// Its [`Screen::name`].
    // check-text: not player text, the screen's id
    pub const NAME: &str = "shell";

    /// The shell of `session`, on the page of what runs, else on the first
    /// that shows.
    pub fn new(session: Session) -> Self {
        let own = session.sim.content.clone();
        let mut ui = UiState::on(sidebar::first_page(&session.sim));
        if let Some(place) = pages::running_at(&session.sim) {
            guide::go_to(&mut ui, &session.sim, &place);
        }
        ui.news = news::News::read(session.opened(), &session.sim);
        ui.bank.seen = Some(bank::holdings(&session.sim, false));
        ui.pantry.seen = Some(bank::holdings(&session.sim, true));
        yard::settle(&session.sim, &mut ui.homestead.yard, false);
        Shell {
            session,
            ui,
            view: ShellView::default(),
            own,
            save_failed: None,
            rest: VecDeque::new(),
            mail: Vec::new(),
            prefs: Prefs::default(),
            sounds: Sounds::default(),
            gate: Gate::default(),
            shown: None,
            covered: false,
            #[cfg(feature = "tools")]
            script: std::collections::VecDeque::new(),
        }
    }

    /// Goes on from the screen before with its pointer.
    pub fn follow(&mut self, gate: Gate) {
        self.gate = gate.next();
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
        self.save_as(ctx, Run::Open);
    }

    /// Writes the save into `ctx`'s storage now, which says the world stands
    /// as `run`.
    fn save_as(&mut self, ctx: &mut Ctx<Data>, run: Run) {
        let write = self.prepare_save(clock::now_ms(), run);
        self.saved(saves::write(&mut ctx.storage, &write));
    }

    /// Notes how a save went. One that failed is told of until one works;
    /// one another window's game stands in place of stops the play here.
    pub fn saved(&mut self, result: Result<Wrote, StorageError>) {
        self.session.written(&result);
        self.ui.elsewhere |= matches!(result, Ok(Wrote::Taken));
        self.save_failed = result.err();
    }

    /// The save to write at wall time `now_ms`, the guide's place in it: a
    /// file imported elsewhere goes on from there. Its head says how the world
    /// stands, `run`, and the page shown.
    pub fn prepare_save(&mut self, now_ms: Option<u64>, run: Run) -> saves::Write {
        self.keep();
        let mut write = self.session.prepare_save(now_ms);
        write.head.run = run;
        self.ui.page.id().clone_into(&mut write.head.page);
        write
    }

    /// Has the next save say where the guide stands and what was told of.
    fn keep(&mut self) {
        self.session.keep_guide(self.ui.guide.kept.text());
        self.session.keep_opened(self.ui.news.text());
    }

    /// The time without a frame up to `now_ms`, in milliseconds, while the world
    /// was the screen shown and played here: under the menu it has none.
    pub fn gap(&self, now_ms: Option<u64>) -> Option<u64> {
        let plays = !self.covered && !self.ui.elsewhere;
        (self.session.since_frame(now_ms)).filter(|_| plays)
    }

    /// What the player set about the screens, as `prefs` has it.
    pub fn set_prefs(&mut self, prefs: Prefs) {
        prefs.put(&mut self.ui);
        self.prefs = prefs;
    }

    /// Replaces the world with `session`'s (an imported save, or another
    /// window's), its guide where `guide` has it. How the player set the
    /// screens stays.
    pub fn replace(&mut self, session: Session, guide: guide::Kept) {
        let (prefs, gate) = (Prefs::of(&self.ui), self.gate);
        *self = Shell::new(session);
        self.follow(gate);
        self.ui.guide.kept = guide;
        self.set_prefs(prefs);
    }

    /// Says what a load changed: that it is the save before the last
    /// (`from_prev`), that the work stopped, that the clock was moved back.
    pub fn tell_load(&mut self, ctx: &Ctx<Data>, notes: &LoadNotes, from_prev: bool) {
        if from_prev {
            let ago = self.session.saved_ago_ms();
            self.ui.later = Some(match ago {
                Some(ms) => {
                    let time = Fmt::of(ctx).duration_secs(ms / 1_000);
                    ctx.text_with("load.from_prev_ago", &[("time", &time)])
                }
                None => ctx.text("load.from_prev").to_owned(),
            });
        }
        if notes.stopped {
            self.tell(ctx, "load.stopped", false);
        }
        if self.session.clock_back() {
            self.tell(ctx, "load.clock_back", false);
        }
        self.tell_gone(ctx, notes);
    }

    /// Says which skills are part of another now, which were cut, and what the
    /// things that are no more were sold for: lines of the log, and one toast.
    fn tell_gone(&mut self, ctx: &Ctx<Data>, notes: &LoadNotes) {
        let Shell { session, ui, .. } = self;
        let text = Text::over(ctx, &session.sim.content.text);
        let fmt = Fmt::of(ctx);
        let mut note = |words: String| {
            let part = toasts::Part::Told(words, true);
            let icon = part.icon();
            ui.toasts.note(&part, icon);
        };
        for (was, now) in &notes.joined {
            let was = text.get(&format!("was.{was}"));
            let now = text.get(&format!("skill.{now}"));
            let words = [("was", &was as _), ("now", &now as _)];
            note(ctx.text_with("load.joined", &words));
        }
        // The newest line is on top, so the last names go first.
        for some in notes.cut.chunks(CUT_IN_LINE).rev() {
            let names = some.iter().map(|id| text.get(&format!("was.{id}")));
            let names = names.collect::<Vec<_>>().join(", ");
            note(ctx.text_with("load.cut", &[("skills", &names)]));
        }
        let mut all = 0u64;
        for (item, count, paid) in &notes.gone {
            let item = text.get(&format!("gone.{item}"));
            let count = fmt.count(i64::try_from(*count).unwrap_or(i64::MAX));
            let coins = Fmt::purse(paid.0);
            let words = [
                ("item", &item as _),
                ("count", &count as _),
                ("coins", &coins as _),
            ];
            note(ctx.text_with("load.gone", &words));
            all = all.saturating_add(paid.0);
        }
        if notes.lessons.0 > 0 {
            let coins = Fmt::purse(notes.lessons.0);
            note(ctx.text_with("load.lessons", &[("coins", &coins)]));
        }
        if !notes.gone.is_empty() {
            let coins = Fmt::purse(all);
            let words = ctx.text_with("load.gone_all", &[("coins", &coins)]);
            ui.toasts.show(toasts::Part::Told(words, true));
        } else if !(notes.joined.is_empty() && notes.cut.is_empty()) {
            let words = ctx.text("load.joined_all").to_owned();
            ui.toasts.show(toasts::Part::Told(words, true));
        }
    }

    /// Says the line of text key `key`, `good` news or not.
    fn tell(&mut self, ctx: &Ctx<Data>, key: &str, good: bool) {
        let words = ctx.text(key).to_owned();
        self.ui.toasts.add(toasts::Part::Told(words, good));
    }

    /// Does what the system hook left.
    fn read_mail(&mut self, ctx: &mut Ctx<Data>) {
        for mail in std::mem::take(&mut self.mail) {
            match mail {
                Mail::Say(key) => self.tell(ctx, key, false),
                Mail::Import { played, text } => {
                    let now = self.session.sim.world.now.0;
                    if !asks::import_asks(Some(now)) {
                        self.import(ctx, &text);
                        continue;
                    }
                    let fmt = Fmt::of(ctx);
                    let now = now / STEPS_PER_SECOND;
                    let (time, now) = (fmt.duration_secs(played), fmt.duration_secs(now));
                    let ask = ConfirmOpen {
                        title: ctx.text("import.title").to_owned(),
                        question: ctx.text_with("import.ask", &[("time", &time), ("now", &now)]),
                        facts: Vec::new(),
                        copper: None,
                        yes: ctx.text("import.yes").to_owned(),
                        no: ctx.text("import.no").to_owned(),
                        then: Intent::Replace(text),
                    };
                    self.ui.open(ModalOpen::Confirm(Box::new(ask)));
                }
            }
        }
    }

    /// Imports the save `text` in place of the open world, which is saved
    /// first and so becomes the previous save.
    fn import(&mut self, ctx: &mut Ctx<Data>, text: &str) {
        self.finish(ctx);
        self.save(ctx);
        let content = ctx.game.own.clone();
        match saves::import(&mut ctx.storage, &content, text, clock::now_ms()) {
            Ok((session, notes)) => {
                let guide = guide::Kept::imported(&session);
                guide.write(ctx);
                self.replace(session, guide);
                self.tell_load(ctx, &notes, false);
                self.tell(ctx, "import.done", true);
            }
            Err(_) => self.tell(ctx, "import.not_stored", false),
        }
    }

    /// Goes on here with the game another window saved.
    fn play_here(&mut self, ctx: &mut Ctx<Data>) {
        match saves::load(&ctx.storage, &ctx.game.own, clock::now_ms()) {
            Ok(mut loaded) => {
                saves::claim(&mut ctx.storage, &mut loaded.session);
                self.replace(loaded.session, guide::Kept::read(ctx));
                self.tell_load(ctx, &loaded.notes, loaded.from_prev);
            }
            Err(why) => self.tell(ctx, load_failed(&why, &ctx.platform), false),
        }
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
            session,
            ui,
            view,
            gate,
            shown: screen,
            ..
        } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        let fmt = Fmt::of(ctx);
        settle(sim, ui, &text);
        // What was built comes up where the player sees it: not under a report of
        // the time away, nor while that is worked through.
        let covered = ui.modal.is_some() || sim.world.away.is_some();
        if ui.page == intent::PageRef::Homestead && !covered {
            yard::settle(sim, &mut ui.homestead.yard, true);
        }
        let page = ends::page(sim, ui, &text, &fmt);
        let layout = Self::layout(ctx, Head::of(&page));
        let shut = sidebar::shut(sim, &ui.folded, &ui.unfolded);
        let rows = sidebar::rows(sim, &shut);
        let guide = ui.guide.view(sim, &text);
        let shown = SidebarParts::of(&layout.sidebar, guide.is_some()).list_rows(rows.len());
        lead(ui, sim, &rows, (guide.is_some(), shown));
        let rows_shown = ScrollView::new(ui.sidebar_scroll, shown, rows.len());
        ui.sidebar_scroll = rows_shown.first;
        let look = Look::of(ctx);
        let measure = Measure::new(look.letters(), layout.page.cell);
        let mut scroll = crate::skin::glyph::scroll::window(&page, ui.scroll(), &layout, measure);
        let found = ui.aim.as_ref().and_then(|(id, _)| page.find(id));
        if let (Some((_, seen @ false)), Some((_, at))) = (&mut ui.aim, found) {
            // Brought in sight, once.
            *seen = true;
            let row = crate::skin::glyph::scroll::row_of(&page, at, &layout);
            scroll.first = scroll.to_show(row);
        }
        if let PageView::Homestead(page) = &page
            && std::mem::take(&mut ui.homestead.reveal)
            && let Some(row) = page.trays.iter().position(|t| t.selected)
        {
            scroll.first = scroll.to_show(row);
        }
        if ui.scroll() != scroll.first {
            ui.scrolls.insert(ui.page.clone(), scroll.first);
        }
        let side = crate::skin::glyph::scroll::side(&page, ui.side_scroll, &layout, measure);
        ui.side_scroll = side.0.first;
        let modal = modal::shown(sim, ui, &layout.modal, &text, &fmt);
        ui.modal_scroll = modal.as_ref().map_or(0, |m| m.scroll.first);
        let over = (modal.is_some(), sim.world.away.is_some());
        came_up(ui, screen, gate, over);
        let picked = ui.bench.picked.get(&bench_list::place(ui));
        let picked = picked.map(String::as_str);
        *view = ShellView {
            sidebar: sidebar::build(sim, &rows, &shut, &ui.page, rows_shown, &text, &fmt),
            header: header::build(sim, (&ui.page, ui.tab(), picked), &text, &fmt),
            page,
            scroll,
            side,
            hint: String::new(),
            // None lies over a window, not even in the frame it comes up in.
            toasts: match &modal {
                Some(_) => Vec::new(),
                None => ui.toasts.views(&text, &fmt),
            },
            floaters: ui.toasts.floater_views(),
            find: finds::card(ui, sim, &text, &fmt),
            guide,
            modal,
            aim: found.map(|(on, _)| on),
            hover: ui.hover,
            held: ui.held,
        };
        if !matches!(sim.world.activity, Activity::Idle) {
            ui.stopped = None;
        }
        stops(&mut view.header, ui, sim, &text, &fmt);
        let aim = guide::target(&ui.guide, sim, ui.page.id(), view);
        if let Some(note) = &mut view.guide {
            note.target = aim.filter(|_| view.modal.is_none());
        }
        view.header.tool = in_use::tool(sim, ui, &view.page, &text, &fmt);
        news::settle(ui, sim, view, &text);
        if let Some(pet) = &mut view.header.pet {
            pet.cheer = ui.toasts.cheer();
        }
        view.hint = hint_of(view, sim, &text);
    }

    /// The view after a frame in which the player did nothing: only what the
    /// pointer is over may be another thing, since what is under it may have
    /// moved.
    fn point(&mut self, ctx: &Ctx<Data>) {
        let Shell {
            session, ui, view, ..
        } = self;
        view.held = ui.held;
        if view.hover != ui.hover {
            view.hover = ui.hover;
            let text = Text::over(ctx, &session.sim.content.text);
            view.hint = hint_of(view, &session.sim, &text);
        }
    }

    /// The intents of this frame's pointer, `other` when a button besides
    /// the first went down (a right-click). A scroll bar takes it first,
    /// then a modal, then what it landed on.
    fn input(&mut self, pointer: &PointerInput, other: bool, layout: &ShellLayout) -> Vec<Intent> {
        let Shell {
            session, ui, view, ..
        } = self;
        let barred = scroll::pointer(view, layout, ui, pointer);
        ui.hover = pointer.over.filter(|_| ui.grab.is_none()).map(HoverRef::of);
        ui.held = HoverRef::held(pointer);
        // Read off the view before the click changes what it is of.
        let dead = pointer.clicked.is_some_and(|on| off::is(view, on));
        let mut intents = Vec::from_iter(amount::pointer(view, ui, pointer));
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
            ui.aim = None;
            let item = usize::try_from(hit.item).unwrap_or(usize::MAX);
            match hit.widget {
                // The save fails: to where it can be exported.
                widget::TOAST => {
                    intents.extend(ui.toasts.goes(item));
                    if ui.toasts.dismiss(item) {
                        intents.push(Intent::Open(intent::PageRef::Settings));
                    }
                }
                widget::FIND if view.find.is_some() && hit.item <= finds::hit::CARD => {
                    intents.extend(finds::click(ui, hit.item));
                }
                widget::GUIDE if hit.item == guide::item::CLOSE => {
                    intents.push(Intent::PutGuideAway);
                }
                widget::GUIDE => intents.push(Intent::Guide),
                widget::PET if hit.item == collection::item::IN_HEAD => {
                    let pets = &session.sim.world.pets;
                    let old = pets.shown_old.map(Intent::OldPet);
                    intents.extend(pets.shown.map(Intent::Pet).or(old));
                }
                // Something needed, wherever it is shown: to where it is had.
                // A menu open over the page takes the click that closes it.
                widget::NEED
                    if ui.bench.menu.is_none()
                        && ui.shop.pick.is_none()
                        && view
                            .modal
                            .as_ref()
                            .is_none_or(|open| modal::takes(open, ui)) =>
                {
                    intents.extend(view.modal.is_some().then_some(Intent::Close));
                    intents.extend(need::go(&session.sim, hit.item));
                }
                // A thing's name that leads to its page of the Almanac.
                widget::ALMANAC if ui.bench.menu.is_none() && ui.shop.pick.is_none() => {
                    intents.extend(Entry::from_hit(hit.item).map(Intent::Almanac));
                }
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
            self.sounds.click(on, &intents, dead);
        }
        intents
    }

    /// The guide goes on by a frame of `ticks` that brought `out`, and what it
    /// keeps is written when it changed.
    fn guide_on(&mut self, ctx: &mut Ctx<Data>, out: &FrameOut, ticks: u32) {
        let guide = &mut self.ui.guide;
        let kept = guide.kept;
        guide.count(&self.session.sim, out);
        guide.look(&self.ui.page);
        guide.tick(&self.session.sim, ticks);
        if guide.kept != kept {
            guide.kept.write(ctx);
        }
    }

    /// Closes the guide: its note says once where it is had again, then it goes.
    fn put_guide_away(&mut self, ctx: &mut Ctx<Data>) {
        self.ui.guide.close();
        self.ui.guide.kept.write(ctx);
    }

    /// Does `command` and says what came of it.
    fn order(&mut self, ctx: &mut Ctx<Data>, command: &Command) {
        let packs = matches!(command, Command::Bank(BankCmd::BundleMany(_)));
        let had = packs.then(|| bank_select::bundles_of(&self.session.sim));
        match self.session.apply(command) {
            Ok(events) => {
                if let (Some(had), Some(own)) = (had, &mut self.ui.room_mut().choosing) {
                    own.take_new(&self.session.sim, &had);
                }
                self.done(ctx, command, &events);
            }
            Err(refusal) => self.refused(ctx, &refusal),
        }
    }

    /// Does at once all that goes on, one in each frame, and says what came of it.
    fn finish(&mut self, ctx: &mut Ctx<Data>) {
        let (rest, here) = (std::mem::take(&mut self.rest), !self.ui.elsewhere);
        // Another window has the game: this one is never saved again.
        for command in rest.iter().filter(|_| here) {
            self.order(ctx, command);
        }
    }

    /// Does at once all that goes on, where nobody looks any more: the window closes.
    pub fn finish_unseen(&mut self) {
        let (rest, here) = (std::mem::take(&mut self.rest), !self.ui.elsewhere);
        for command in rest.iter().filter(|_| here) {
            // One that is refused changes nothing.
            let _ = self.session.apply(command);
        }
    }

    /// Carries out `intents`: the last of them that pauses saves and
    /// opens the game's menu.
    fn run(&mut self, ctx: &mut Ctx<Data>, intents: Vec<Intent>) -> Transition<Data> {
        let (mut pause, mut credits) = (false, false);
        if intents.iter().any(Intent::leaves) {
            self.finish(ctx);
        }
        let rest = self.rest.pop_front().map(Intent::Run);
        for intent in intents.into_iter().chain(rest) {
            // Nothing is played here while another window has the game.
            if self.ui.elsewhere && !matches!(intent, Intent::PlayHere | Intent::Pause) {
                continue;
            }
            match intent {
                Intent::Run(command) => self.order(ctx, &command),
                Intent::RunAll(all) => self.rest.extend(all),
                Intent::Open(_)
                | Intent::Guide
                | Intent::Go(_)
                | Intent::Upgrade(_)
                | Intent::See(_)
                | Intent::Bundles(_)
                | Intent::Hold
                | Intent::Thing(_)
                | Intent::Kit(_)
                | Intent::Road(_)
                | Intent::Almanac(_)
                | Intent::Pet(_)
                | Intent::OldPet(_)
                | Intent::Coats(_)
                | Intent::UseIn(..) => self.travel(ctx, intent),
                Intent::PutGuideAway => self.put_guide_away(ctx),
                Intent::ShowGuide(on) => {
                    self.ui.guide.show(on);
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
                Intent::AskMany(chosen, sells) => {
                    let sim = &self.session.sim;
                    let text = Text::over(ctx, &sim.content.text);
                    if let Some(ask) = bank_select::ask(sim, chosen, sells, &text) {
                        self.ui.open(ModalOpen::Confirm(Box::new(ask)));
                    }
                }
                Intent::Close => self.ui.modal = None,
                Intent::Pause => pause = true,
                Intent::Fold(group) => self.fold(&group),
                Intent::Export => {
                    self.keep();
                    saves::offer(ctx, &self.session, clock::now_ms());
                    // Until it is there.
                    self.ui.notice = None;
                }
                Intent::Import => {
                    saves::ask(ctx);
                    self.ui.notice = Some(Notice::Asked);
                }
                Intent::SwitchToast(kind) => {
                    let on = self.ui.toasts.off.contains(&kind);
                    self.ui.toasts.set_on(kind, on);
                }
                Intent::OpenFolder => ctx.open_storage_folder(Folder::Exports),
                Intent::Replace(text) => {
                    self.import(ctx, &text);
                    return Transition::None;
                }
                Intent::PlayHere => {
                    self.play_here(ctx);
                    return Transition::None;
                }
                Intent::Leave(PauseChoice::Quit) => return quit(ctx),
                Intent::Leave(choice) => {
                    return Transition::pop_with(Left::by(choice, self.gate));
                }
                Intent::Still(still) => self.ui.still = still,
                Intent::Fullscreen(_) | Intent::Fill(_) => settings::set_picture(ctx, &intent),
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
            return Transition::Push(Box::new(CreditsScreen::default().after(self.gate)));
        }
        Transition::None
    }

    /// Folds the sidebar's `group`, or unfolds it.
    fn fold(&mut self, group: &str) {
        let ui = &mut self.ui;
        let shut = sidebar::shut(&self.session.sim, &ui.folded, &ui.unfolded);
        ui.fold(group, shut.contains(group));
    }

    /// Shows the place `intent` leads to.
    fn travel(&mut self, ctx: &Ctx<Data>, intent: Intent) {
        // Before anything on the page is closed.
        let left = matches!(intent, Intent::Almanac(_)).then(|| LeftPage::of(&self.ui));
        self.ui.farm.choosing = false;
        match intent {
            Intent::Open(page) => {
                self.leave_bank();
                self.ui.almanac.stale();
                self.ui.page = page;
                self.ui.aim = None;
                self.ui.notice = None;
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
            Intent::Road(road) => {
                self.leave_bank();
                roads::go(&mut self.ui, &self.session.sim, road);
                self.ui.shop.pick = None;
            }
            Intent::Almanac(entry) => {
                self.leave_bank();
                book::open(&mut self.ui, entry, left.flatten());
            }
            Intent::Pet(skill) => {
                self.leave_bank();
                self.ui.bench.leave();
                self.ui.shop.pick = None;
                pets::go(&mut self.ui, &self.session.sim, skill);
            }
            Intent::OldPet(id) => {
                self.leave_bank();
                self.ui.bench.leave();
                self.ui.shop.pick = None;
                pets::go_to_old(&mut self.ui, &self.session.sim, id);
            }
            Intent::Coats(species) => {
                self.leave_bank();
                self.ui.bench.leave();
                self.ui.shop.pick = None;
                pets::go_to_coats(&mut self.ui, &self.session.sim, species);
            }
            Intent::Thing(_) | Intent::Kit(_) => {
                let sim = &self.session.sim;
                let (what, found) = match intent {
                    Intent::Thing(what) => (what, in_use::way(sim, what)),
                    Intent::Kit(id) => {
                        let row = kit_list::row_of(sim, id);
                        let row = row.map(|(page, row)| (page, Some(row)));
                        let bank = (intent::PageRef::Bank, None);
                        (rules::Holding::Instance(id), row.unwrap_or(bank))
                    }
                    _ => return,
                };
                let (page, Some(row)) = found else {
                    self.travel(ctx, Intent::See(what));
                    return;
                };
                self.travel(ctx, Intent::Open(page.clone()));
                // What tells of a thing is on the first tab.
                self.ui.tabs.remove(&page);
                self.ui.scrolls.remove(&page);
                self.ui.selection.insert(page, row);
            }
            Intent::Hold => self.show_hold(ctx),
            Intent::See(_) | Intent::Bundles(_) => {
                let slot = match intent {
                    Intent::See(holding) => bank::SlotId::from(holding),
                    Intent::Bundles(key) => bank::SlotId {
                        holding: rules::Holding::Stack(key),
                        packed: true,
                    },
                    _ => return,
                };
                self.leave_bank();
                let page = Self::layout(ctx, Head::Plain).page;
                let cols = bank::BankLayout::of(&page).cols();
                let Shell { session, ui, .. } = self;
                let text = Text::over(ctx, &session.sim.content.text);
                bank::show(ui, &session.sim, slot, cols, &text);
            }
            Intent::UseIn(action, holding) => {
                self.leave_bank();
                let Shell { session, ui, .. } = self;
                if let Some(place) = crate::pages::rares::place_of(&session.sim, action) {
                    guide::go_to(ui, &session.sim, &place);
                    ui.bench.rare = Some((place.action, vec![(holding, 1)]));
                }
            }
            _ => {}
        }
    }

    /// The search box of the page shown.
    fn search(&mut self) -> &mut SearchBox {
        match self.view.page {
            PageView::Bank(_) => &mut self.ui.room_mut().search,
            PageView::Almanac(_) => &mut self.ui.almanac.search,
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
        room.sorting = false;
        room.choosing = None;
        room.hold = HoldUi::default();
        room.laid = bank_sort::Laid::default();
        room.search.typing = None;
    }

    /// Shows the bank's hold; an empty one closes by itself.
    fn show_hold(&mut self, ctx: &Ctx<Data>) {
        self.travel(ctx, Intent::Open(intent::PageRef::Bank));
        self.ui.bank.hold.open = true;
    }

    /// Lets go of what the pointer was over: another screen covers it.
    fn let_go(&mut self) {
        self.ui.hover = None;
        self.ui.held = false;
        self.ui.grab = None;
        self.covered = true;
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
        let menu = PauseMenu::new(self.save_failed.is_none());
        Transition::Push(Box::new(menu.after(self.gate)))
    }

    /// Shows what a frame did: its events as toasts and floaters; an away
    /// run that closed as its report (or a toast, for a short one).
    fn show_frame(&mut self, ctx: &Ctx<Data>, out: FrameOut) {
        let news = self.opened(ctx, &out);
        self.show_events(ctx, &out.events);
        if out.away_over.is_none() {
            self.tell_opened(news, false);
            return;
        }
        if let Some(report) = out.away_over {
            let learned = report.learned;
            self.note_finds(ctx, &report);
            let Shell { session, ui, .. } = self;
            let text = Text::over(ctx, &session.sim.content.text);
            pets::tell(ui, &session.sim, &report.pets, &text);
            if let Some((why, _)) = &report.stopped
                && !(learned.is_some() && *why == StopReason::UntilMet)
            {
                self.ui.stopped = Some(why.clone());
            }
            let card = modal::shows_card(&report, &self.session.sim)
                || matches!(self.ui.modal, Some(ModalOpen::Away(_)));
            if card {
                // Before the card, which has it too.
                self.tell_opened(news, true);
                self.tell_away(ctx, report);
            } else {
                self.tell_away(ctx, report);
                self.tell_opened(news, false);
            }
            // After the card, which clears the toasts.
            if let Some(action) = learned {
                self.show_events(ctx, &[Event::Learned { action }]);
            }
        }
    }

    /// What opened by the end of the frame `out`: looked for at once when a
    /// level was reached or a time away is over, else now and then.
    fn opened(&mut self, ctx: &Ctx<Data>, out: &FrameOut) -> Vec<news::Opening> {
        let Shell { session, ui, .. } = self;
        let level = |e: &Event| matches!(e, Event::Whole { .. });
        let now = out.away_over.is_some() || out.events.iter().any(level);
        if session.sim.world.away.is_some() || !ui.news.due(1, now) {
            return Vec::new();
        }
        let text = Text::over(ctx, &session.sim.content.text);
        ui.news.look(&session.sim, ui.guide.page(), &text)
    }

    /// Tells of `all` that opened: by a toast, or in a card's list when `away`.
    fn tell_opened(&mut self, all: Vec<news::Opening>, away: bool) {
        let joins = matches!(self.ui.modal, Some(ModalOpen::Away(_)));
        if away && !joins {
            self.ui.news.away.clear();
        }
        let Some(first) = all.first() else { return };
        let icon = first.icon.clone();
        let part = toasts::Part::Opened(all.clone());
        if away {
            self.ui.toasts.note(&part, &icon);
            self.ui.news.away.extend(all);
        } else {
            self.sounds.say(phrase::LEVEL);
            self.ui.toasts.add_with(part, icon);
        }
    }

    /// The log's lines of what `report` found: the report itself shows them, or
    /// their cards.
    fn note_finds(&mut self, ctx: &Ctx<Data>, report: &AwayReport) {
        let Shell { session, ui, .. } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        for find in &report.finds {
            let def = sim.content.items.get(find.item);
            let name = crate::pages::item_name(&sim.content, find.item, &text);
            let part = toasts::Part::Rare(toasts::tier_of(find.tier), name);
            ui.toasts.note(&part, &def.icon);
        }
        if !report.finds.is_empty() && toasts::first_find(sim, report.finds.len()) {
            ui.toasts.add(toasts::Part::Lucky);
        }
    }

    /// Tells of a time away: a long one by its report, joined to one still
    /// open that nobody has read; a short one by toasts. The log has both.
    fn tell_away(&mut self, ctx: &Ctx<Data>, mut report: AwayReport) {
        let Shell {
            session,
            ui,
            sounds,
            ..
        } = self;
        let sim = &session.sim;
        for (id, &(_, ql)) in &report.upgraded {
            if let Some(&item) = report.things.get(id) {
                bank::worked(ui, sim, (*id, item), ql);
            }
        }
        let text = Text::over(ctx, &sim.content.text);
        let what = modal::ran(&report).then(|| modal::headline(&report, sim, &text));
        ui.toasts.away(&report, what, sim, &text);
        let unread = match &ui.modal {
            Some(ModalOpen::Away(open)) => Some(open.clone()),
            _ => None,
        };
        if !modal::shows_card(&report, sim) && unread.is_none() {
            let quiet = finds::quiet(ui);
            ui.finds.away(&report, sim, quiet);
            let full = matches!(report.stopped, Some((StopReason::BankFull, _)));
            if full && ui.modal.is_none() {
                ui.open(ModalOpen::StorageFull);
            }
            return;
        }
        if let Some(mut open) = unread {
            open.join(report);
            report = *open;
        }
        let rose = |(from, to): &(Pts, Pts)| to.whole() > from.whole();
        if report.skills.values().any(rose) {
            sounds.say(phrase::LEVEL);
        } else {
            sounds.say(phrase::BACK);
        }
        ui.toasts.clear();
        ui.last_away = Some(Box::new(report.clone()));
        ui.open(ModalOpen::Away(Box::new(report)));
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
        let events = &told_once(&mut ui.thrown, sim, events)[..];
        let once = |e: &Event| matches!(e, Event::Learned { .. } | Event::Restored { .. });
        let learned = events.iter().any(once);
        for event in events {
            if let &Event::Improved {
                instance, item, ql, ..
            } = event
            {
                bank::worked(ui, sim, (instance, item), ql);
            }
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
        let quiet = finds::quiet(ui);
        ui.finds.events(events, sim, quiet);
        pets::tell(ui, sim, &pets::joined(events), &text);
        // A kill's drops are laid out on the page itself.
        let killed = |e: &Event| matches!(e, Event::Combat(CombatEvent::Killed { .. }));
        let spoils = self.view.page.fight().is_some() && events.iter().any(killed);
        ui.toasts.events(events, spoils, sim, &text, &Fmt::of(ctx));
        // One that went back to gathering goes on: the notice says it.
        let on = events.iter().any(|e| matches!(e, Event::WentBack { .. }));
        let full = !on
            && events.iter().any(|e| {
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

    /// Shows what the player's `command` did.
    fn done(&mut self, ctx: &mut Ctx<Data>, command: &Command, events: &[Event]) {
        self.ui.ends.forget();
        self.sounds.ran(command);
        if pages::camps::opens(&self.session.sim, command) {
            self.ui.chests_opened = Some(events.to_vec());
        } else if let Command::Bank(BankCmd::Open(casket)) = command {
            self.ui.opened = Some((*casket, events.to_vec()));
        }
        self.show_events(ctx, events);
        self.stayed(ctx, command);
    }

    /// Says what a sale of all left behind because it sells only in bundles.
    fn stayed(&mut self, ctx: &Ctx<Data>, command: &Command) {
        let sim = &self.session.sim;
        let text = Text::over(ctx, &sim.content.text);
        if let Some(words) = bundles::stayed(sim, command, &text, &Fmt::of(ctx)) {
            self.ui.toasts.add(toasts::Part::Told(words, true));
        }
    }

    /// Shows why a command was refused: a toast, and for a full bank its
    /// notice.
    fn refused(&mut self, ctx: &Ctx<Data>, refusal: &Refusal) {
        self.sounds.deny();
        let Shell { session, ui, .. } = self;
        let sim = &session.sim;
        let text = Text::over(ctx, &sim.content.text);
        let why = toasts::refusal_words(refusal, sim, &text);
        let icon = toasts::refusal_icon(refusal, sim);
        let way = need::Want::of(refusal).and_then(|want| need::way(sim, want.lacking(sim)));
        ui.toasts.add_for(toasts::Part::Refused(why), icon, way);
        if *refusal == Refusal::BankFull && ui.modal.is_none() {
            ui.open(ModalOpen::StorageFull);
        }
    }

    /// Runs the cheat channels turned on, each once.
    #[cfg(feature = "tools")]
    fn cheats(&mut self, ctx: &mut Ctx<Data>) {
        let mut on: Vec<String> = ctx
            .debug_view
            .on()
            .filter(|id| cheats::ALL.contains(id))
            .map(str::to_owned)
            .collect();
        let clicking =
            !self.script.is_empty() || ctx.debug_view.on().any(|id| id.starts_with(cheats::CLICK));
        // A great beast comes once the fighter is ready, luck to the work before
        // time passes, a fire where there is fuel and the level for it. The best stations
        // raise the skills that build them, so they come after the level of all.
        let level = on.iter().any(|id| id == cheats::SKILL_50);
        on.sort_by_key(|id| {
            let lit = id == cheats::HOMESTEAD_LIT;
            let top = level && id == cheats::HOMESTEAD_TOP;
            let late = id.starts_with(cheats::BEAST) || lit;
            (id == cheats::AWAY_1H, late, top)
        });
        for id in on {
            // Time passes once the clicks asked for with it are played.
            if cheats::waits(&id) && clicking {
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
            if amount::script(&self.view, &mut self.ui, words) {
                return Vec::new();
            }
            words.clone_into(&mut self.search().query);
            book::searched(&mut self.ui);
            return Vec::new();
        }
        let Some((pointer, other)) = click.pointer(&self.view) else {
            return Vec::new();
        };
        self.input(&pointer, other, layout)
    }
}

/// Tells the pointer's `gate` if another screen shows than the one `before`, a
/// `window` over it or not, a time `away` worked through or not: what came up
/// under it is not what it was over.
fn came_up(
    ui: &mut UiState,
    before: &mut Option<Shown>,
    gate: &mut Gate,
    (window, away): (bool, bool),
) {
    let now = ui.shown(window, away);
    if let Some(before) = before.replace(now.clone())
        && before != now
    {
        ui.hover = ui.hover.filter(|on| before.kept(&now, *on));
        ui.held &= ui.hover.is_some();
        gate.change(ui.hover);
    }
}

/// Brings the page of a new goal of the guide in sight among the sidebar's
/// `rows`, once, if the guide shows and `shown` rows do.
fn lead(
    ui: &mut UiState,
    sim: &rules::Sim,
    rows: &[sidebar::RowRef],
    (guided, shown): (bool, usize),
) {
    if ui.led == ui.guide.at {
        return;
    }
    ui.led = ui.guide.at;
    let page = ui.guide.page().map(intent::PageRef::from_id);
    let page = page.filter(|page| guided && *page != ui.page);
    if let Some(row) = page.and_then(|page| sidebar::place(sim, rows, &page)) {
        let side = ScrollView::new(ui.sidebar_scroll, shown, rows.len());
        ui.sidebar_scroll = side.to_show(row);
    }
}

/// The hint of what the pointer is over in `view`: of something needed, where
/// it is had.
fn hint_of(view: &ShellView, sim: &rules::Sim, text: &Text<'_>) -> String {
    let need = view.hover.filter(|on| on.widget == widget::NEED.0);
    let need = need.and_then(|on| need::hint(sim, on.item, text));
    need.unwrap_or_else(|| hint::of(view, text))
}

/// Whether the player does something this frame besides resting the pointer:
/// moves, presses, holds, lets go or scrolls it, or presses any key.
fn acts(input: &FrameInput<Action>) -> bool {
    let pointer = input.pointer().is_some_and(|p| {
        let button = p.pressed || p.released || p.clicked.is_some() || p.down_at.is_some();
        button || p.moved || p.wheel != 0
    });
    pointer || !input.pressed_chords().is_empty()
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
            // A world that doesn't move stays on its old content.
            let _ = self.session.reload(self.own.clone());
        }
        #[cfg(feature = "tools")]
        self.cheats(ctx);
        self.read_mail(ctx);
        let now = clock::now_ms();
        if let Some(line) = ended::stalled(self.gap(now)) {
            ended::log(ctx, line);
        }
        self.covered = false;
        // Back after a while: another window may have gone on with the game.
        if self.session.back_from_away(now) {
            self.ui.elsewhere |= saves::taken(&ctx.storage, self.session.owner());
        }
        let out = if self.ui.elsewhere {
            FrameOut::default()
        } else {
            self.session.frame(input.ticks(), now)
        };
        if out.save_now {
            self.save(ctx);
        }
        self.ui.toasts.pinned = (self.save_failed.as_ref())
            .map(|_| toasts::Part::Told(ctx.text("save.failing").to_owned(), false));
        if self.ui.modal.is_none()
            && self.session.sim.world.away.is_none()
            && let Some(words) = self.ui.later.take()
        {
            let part = toasts::Part::Told(words.clone(), false);
            let icon = part.icon();
            self.ui.toasts.note(&part, icon);
            self.ui.open(ModalOpen::Notice(words));
        }
        self.ui.toasts.hold = self.ui.modal.is_some() || self.session.sim.world.away.is_some();
        let over = self.ui.hover.filter(|on| on.widget == widget::TOAST.0);
        let over = over.and_then(|on| usize::try_from(on.item).ok());
        let pinned = usize::from(self.ui.toasts.pinned.is_some());
        self.ui.toasts.over = over.and_then(|n| n.checked_sub(pinned));
        self.ui.toasts.tick(input.ticks());
        self.ui.modal_age = self.ui.modal_age.saturating_add(input.ticks());
        if self.view.find.is_some() {
            let moved = input.pointer().is_some_and(|p| p.moved);
            self.ui.finds.tick(input.ticks(), moved);
        }
        self.guide_on(ctx, &out, input.ticks());
        self.show_frame(ctx, out);
        finds::settle(&mut self.ui, &self.session.sim);
        if pets::next_card(&mut self.ui, &self.session.sim) {
            self.sounds.say(phrase::PET);
        }
        self.rebuild(ctx);
        // What the player does can change anything the view tells of: only
        // then is it built again below.
        let types = self.ui.amount.is_some();
        let mut acted = types || self.search().typing.is_some() || acts(input);
        let set = amount::type_into(&self.view, &mut self.ui, input, ctx);
        if !types && self.search().type_into(input, ctx) {
            book::searched(&mut self.ui);
        }
        let layout = Self::layout(ctx, Head::of(&self.view.page));
        // The mouse's other buttons come as presses of their own.
        let other = input.pressed_chords().iter().any(|c| c.key.is_mouse());
        if other {
            self.gate.other();
        }
        let pointer = self.gate.pass(input.pointer(), input.ticks());
        let over = pointer.and_then(|p| p.over);
        pointing::cursor(ctx, over, |on| off::does(&self.view, on));
        let mut intents = if let Some(pointer) = &pointer {
            self.input(pointer, other, &layout)
        } else {
            self.ui.hover = None;
            self.ui.held = false;
            Vec::new()
        };
        #[cfg(feature = "tools")]
        {
            acted |= !self.script.is_empty();
            intents.extend(self.scripted(&layout));
        }
        intents.extend(set);
        acted |= !(intents.is_empty() && self.rest.is_empty());
        let transition = self.run(ctx, intents);
        let prefs = Prefs::of(&self.ui);
        if prefs != self.prefs {
            prefs.write(ctx);
            self.prefs = prefs;
        }
        if acted {
            self.rebuild(ctx);
        } else {
            self.point(ctx);
        }
        self.sounds
            .frame(ctx, input.ticks(), Mood::of(&self.view.page));
        transition
    }

    /// Back on top from the game's menu: does what was chosen there, and
    /// goes on (the wall clock credits the time it was covered).
    fn uncovered(&mut self, ctx: &mut Ctx<Data>, result: Option<ScreenResult>) -> Transition<Data> {
        let left = result.and_then(ScreenResult::take::<Left>);
        self.follow(left.map_or(self.gate, |left| left.gate));
        match left.map(|left| left.choice) {
            Some(PauseChoice::Save) => return self.menu(ctx),
            Some(choice @ (PauseChoice::Title | PauseChoice::Quit)) => {
                let quits = choice == PauseChoice::Quit;
                self.save_as(ctx, if quits { Run::Quit } else { Run::Title });
                if self.save_failed.is_none() {
                    return match choice {
                        PauseChoice::Quit => quit(ctx),
                        _ => Transition::pop_with(Left::by(choice, self.gate)),
                    };
                }
                let ask = ConfirmOpen {
                    title: ctx.text("leave.title").to_owned(),
                    question: ctx.text("leave.ask").to_owned(),
                    facts: Vec::new(),
                    copper: None,
                    yes: ctx.text("leave.yes").to_owned(),
                    no: ctx.text("leave.no").to_owned(),
                    then: Intent::Leave(choice),
                };
                self.ui.open(ModalOpen::Confirm(Box::new(ask)));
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
        crate::skin::laid::begin();
        let now = self.session.sim.world.now.0;
        let (over, held) = (self.view.hover, self.view.held);
        #[cfg(feature = "tools")]
        let (over, held) = match ctx.debug_view.on().find_map(cheats::pretended) {
            Some((over, held)) => (Some(over), held),
            None => (over, held),
        };
        // What is pretended to be pointed at has its hint too.
        #[cfg(feature = "tools")]
        let pretended = (over != self.view.hover).then(|| {
            let text = Text::over(ctx, &self.session.sim.content.text);
            let mut view = self.view.clone();
            view.hover = over;
            view.hint = hint_of(&view, &self.session.sim, &text);
            view
        });
        #[cfg(feature = "tools")]
        let shown = pretended.as_ref().unwrap_or(&self.view);
        #[cfg(not(feature = "tools"))]
        let shown = &self.view;
        let look = Look::of(ctx).pointed(over, held).at(now);
        let look = look.still(self.ui.still);
        let layout = ShellLayout::of(buf, Head::of(&self.view.page));
        let skin = crate::skin::of(&ctx.game);
        crate::skin::glyph::shell::paint(skin.as_ref(), shown, &layout, &look, buf);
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
        crate::skin::ground::lay(ctx, buf);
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
/// So many units of a kind thrown away at once are a pile, told of as it goes.
const PILE: u64 = 20;
/// What goes a few at a time is told of this many steps after the last time: five
/// minutes.
const TELL_AGAIN: u64 = 5 * 60 * 60;

/// `events`, telling of each kind in the hold not each time: of what went there only while
/// it is new there; of what was thrown away a pile at once, and else now and then, with all
/// that went since (`told` has it). Once the hold has room, all is told.
fn told_once(told: &mut BTreeMap<ItemId, Lost>, sim: &Sim, events: &[Event]) -> Vec<Event> {
    let (hold, now) = (&sim.world.bank.hold, sim.world.now.0);
    let mut came: BTreeMap<ItemId, u64> = BTreeMap::new();
    for event in events {
        match event {
            Event::Held { item, count } => *came.entry(*item).or_default() += count,
            Event::ThrownAway { item, count } => {
                let lost = told.entry(*item).or_default();
                lost.untold = lost.untold.saturating_add(*count);
                if *count >= PILE {
                    lost.next = now;
                }
            }
            _ => {}
        }
    }
    let there = |item: ItemId| {
        let kinds = hold.iter().filter(|(key, _)| key.item == item);
        kinds.map(|(_, units)| units.count).sum::<u64>()
    };
    let news = events.iter().filter(|event| match event {
        Event::Held { item, .. } => came
            .remove(item)
            .is_some_and(|came| (1..=came).contains(&there(*item))),
        Event::ThrownAway { .. } => false,
        _ => true,
    });
    let mut news: Vec<Event> = news.cloned().collect();
    let room = hold.len() < usize::from(sim.content.tuning.start.hold_kinds);
    for (&item, lost) in told.iter_mut() {
        if lost.untold > 0 && (room || now >= lost.next) {
            let count = std::mem::take(&mut lost.untold);
            lost.next = now.saturating_add(TELL_AGAIN);
            news.push(Event::ThrownAway { item, count });
        }
    }
    if room {
        told.clear();
    }
    news
}

/// Quits the game, which the log says.
fn quit(ctx: &mut Ctx<Data>) -> Transition<Data> {
    ended::log(ctx, ended::over(Run::Quit, None));
    Transition::Quit
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;
    use rules::state::{Lot, Stack, StackKey};

    /// `count` units of a kind.
    fn units(count: u64) -> Stack {
        let lot = Lot::of(count, rules::Ql(200_000));
        Stack::of_lots(lot, &[lot], rules::Ql(200_000))
    }

    /// A new game with `kinds` in the hold, each of the first item, and two items.
    fn holding(kinds: u16) -> (Sim, [ItemId; 2]) {
        let mut sim = Sim::new(fixtures::tiny(), 1);
        let items: Vec<ItemId> = sim.content.items.iter().map(|(id, _)| id).collect();
        sim.world.bank.hold = vec![(StackKey::common(items[0]), units(5)); kinds.into()];
        (sim, [items[0], items[1]])
    }

    /// A kind in the hold is told of as it comes, and not again until it is gone.
    #[test]
    fn a_kind_in_the_hold_is_told_of_once() {
        let (mut sim, [one, _]) = holding(1);
        let mut told = BTreeMap::new();
        let held = |count| Event::Held { item: one, count };
        let mut says = |sim: &Sim, events: &[Event]| told_once(&mut told, sim, events).len();
        assert_eq!(says(&sim, &[held(2), held(3)]), 1, "it is new");
        sim.world.bank.hold[0].1 = units(9);
        assert_eq!(says(&sim, &[held(4)]), 0);
        // Thrown away by the player, and it comes again.
        sim.world.bank.hold[0].1 = units(4);
        assert_eq!(says(&sim, &[held(4)]), 1);
    }

    /// A pile thrown away is told of at once, with what was lost untold before it. What
    /// goes a few at a time is told of now and then, and in the end all of it.
    #[test]
    fn all_that_is_thrown_away_is_told_of_and_not_each_by_itself() {
        const NONE: [u64; 0] = [];
        let kinds = fixtures::tiny().tuning.start.hold_kinds;
        let (mut sim, [_, two]) = holding(kinds);
        let mut told = BTreeMap::new();
        let gone = |count| Event::ThrownAway { item: two, count };
        let mut says = |sim: &Sim, events: &[Event]| -> Vec<u64> {
            let news = told_once(&mut told, sim, events);
            let count = |event: &Event| match event {
                Event::ThrownAway { item, count } if *item == two => *count,
                other => panic!("{other:?}"),
            };
            news.iter().map(count).collect()
        };
        assert_eq!(says(&sim, &[gone(1), gone(1)]), [2]);
        assert_eq!(says(&sim, &[gone(1)]), NONE, "a moment later");
        assert_eq!(says(&sim, &[gone(500)]), [501]);
        assert_eq!(says(&sim, &[gone(400)]), [400], "a smaller pile too");
        // About an hour of one each six seconds.
        let mut all = Vec::new();
        for _ in 0..610 {
            sim.world.now.0 += 360;
            all.extend(says(&sim, &[gone(1)]));
        }
        assert!((6..=12).contains(&all.len()), "{all:?}");
        // The rest is told with nothing more lost.
        sim.world.now.0 += 60 * 60 * 60;
        all.extend(says(&sim, &[]));
        assert_eq!(all.iter().sum::<u64>(), 610);
        assert_eq!(says(&sim, &[]), NONE);
        // And at once when the hold has room again.
        assert_eq!(says(&sim, &[gone(1)]), NONE);
        sim.world.bank.hold.pop();
        assert_eq!(says(&sim, &[]), [1]);
    }
}
