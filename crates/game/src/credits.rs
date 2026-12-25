//! The credits: every third-party work in this build, with its author, its
//! licence and where it came from. The licences of the music (CC BY) and of
//! the bought art ask for it; the rest is thanks.
//!
//! Nothing is typed twice: the list is `files/audio.ron`'s credits and
//! `files/credits.ron`, merged by the engine
//! ([`shuyi::assets::credits::merge`]), a bought work only in a build that
//! holds its files. The settings page opens it over the world, which holds
//! still under it. The mouse does everything (ADR-0011): its close mark or
//! a click outside closes it, its buttons or the wheel turn its sheets.

use shuyi::assets::credits::{CreditEntry, CreditGroup, Places, from_source, merge};
use shuyi::prelude::*;
use shuyi::ui::audio::MenuSound;

use crate::Data;
use crate::pointing::{self, Gate};
use crate::shell::modal::hit;
use crate::shell::pause::{Left, PauseChoice};
use crate::skin::glyph::credits as glyph;
use crate::skin::{Look, widget};
use crate::stages::Action;
use crate::text::Text;
use crate::view::HoverRef;

/// The credits' files.
// check-text: not player text, files' paths
const FILE: &str = "credits.ron";
/// The licences with words of their own (`credits.license.<id>`): their
/// name and where to read them. Another is shown by its id.
// check-text: not player text, licences' ids
const LICENSES: [&str; 4] = ["CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "OFL-1.1"];

/// The `MODAL` item of the button to the sheet before.
pub const EARLIER: u32 = 0;
/// The `MODAL` item of the button to the next sheet.
pub const LATER: u32 = 1;

/// How tall a heading is, in lines of the sheet.
pub const HEADING_LINES: usize = 1;
/// How tall a work is.
pub const WORK_LINES: usize = 2;
/// How many lines a column holds.
pub const COLUMN_LINES: usize = 15;
/// The columns of a sheet.
pub const COLUMNS: usize = 2;

/// A line of the credits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreditLine {
    /// A kind of work, in words.
    Heading(String),
    /// A work.
    Work(WorkView),
}

impl CreditLine {
    /// How tall it is, in lines.
    const fn tall(&self) -> usize {
        match self {
            CreditLine::Heading(_) => HEADING_LINES,
            CreditLine::Work(_) => WORK_LINES,
        }
    }
}

/// A work in the credits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkView {
    /// Its title.
    pub title: String,
    /// Its author, as they ask to be credited, in words.
    pub author: String,
    /// Its licence, in words.
    pub license: String,
    /// The page it came from.
    pub source: String,
}

/// What the credits show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditsView {
    /// Their title.
    pub title: String,
    /// The line under it.
    pub thanks: String,
    /// Their close mark.
    pub close: String,
    /// The sheet's columns.
    pub columns: Vec<Vec<CreditLine>>,
    /// What was done to the works, which their licences ask to be told.
    pub changes: String,
    /// The words of the buttons to the sheet before and the next, and
    /// whether there is one; none when there is one sheet.
    pub turn: Option<[(String, bool); 2]>,
    /// What the pointer is over.
    pub hover: Option<HoverRef>,
    /// Whether the pointer holds it down.
    pub held: bool,
}

/// The credits' screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct CreditsScreen {
    /// The sheet shown.
    sheet: usize,
    hover: Option<HoverRef>,
    held: bool,
    gate: Gate,
}

/// Every work this build credits, in the order shown.
pub fn entries(data: &Data) -> Vec<CreditEntry> {
    let bundle = &data.bundle;
    let Some(source) = bundle.file(FILE) else {
        return Vec::new();
    };
    // The game's tests read the file, so a build that ships has no problem
    // in it.
    let places = Places::new("audio.ron", "private");
    let file = from_source(FILE, &source, &places).unwrap_or_default();
    let bought: Vec<&str> = bundle
        .files_under("")
        .into_iter()
        .filter(|path| bundle.is_private(&bundle.display_path(path)))
        .collect();
    merge(&file, data.audio_manifest(), &bought).entries
}

/// The text key of `group`'s heading.
// check-text: not player text, text keys
const fn group_key(group: CreditGroup) -> &'static str {
    match group {
        CreditGroup::Music => "credits.group.music",
        CreditGroup::SoundEffects => "credits.group.sounds",
        CreditGroup::Art => "credits.group.art",
        CreditGroup::Fonts => "credits.group.fonts",
        _ => "credits.group.software",
    }
}

/// The credits' lines.
fn lines(ctx: &Ctx<Data>) -> Vec<CreditLine> {
    let text = Text::of(ctx);
    let mut out = Vec::new();
    let mut last = None;
    for entry in entries(&ctx.game) {
        if last != Some(entry.group) {
            last = Some(entry.group);
            out.push(CreditLine::Heading(text.get(group_key(entry.group))));
        }
        let license = if LICENSES.contains(&entry.license.as_str()) {
            text.get(&format!("credits.license.{}", entry.license))
        } else {
            entry.license
        };
        out.push(CreditLine::Work(WorkView {
            title: entry.title,
            author: ctx.text_with("credits.by", &[("author", &entry.author)]),
            license,
            source: entry.source,
        }));
    }
    out
}

/// `lines` in columns of [`COLUMN_LINES`], no heading left alone at a
/// column's foot.
fn columns(lines: Vec<CreditLine>) -> Vec<Vec<CreditLine>> {
    let mut out: Vec<Vec<CreditLine>> = vec![Vec::new()];
    let mut used = 0;
    for line in lines {
        let with_next = match line {
            CreditLine::Heading(_) => HEADING_LINES + WORK_LINES,
            CreditLine::Work(_) => WORK_LINES,
        };
        if used + with_next > COLUMN_LINES {
            out.push(Vec::new());
            used = 0;
        }
        used += line.tall();
        if let Some(column) = out.last_mut() {
            column.push(line);
        }
    }
    out
}

impl CreditsScreen {
    /// Its [`Screen::name`].
    // check-text: not player text, the screen's id
    pub const NAME: &str = "credits";

    /// The same, opened over the screen of `gate`.
    #[must_use]
    pub fn after(mut self, gate: Gate) -> Self {
        self.gate = gate.next();
        self
    }

    /// What it shows.
    pub fn view(&self, ctx: &Ctx<Data>) -> CreditsView {
        let all = columns(lines(ctx));
        let sheets = all.len().div_ceil(COLUMNS).max(1);
        let sheet = self.sheet.min(sheets - 1);
        let words = |key: &'static str| ctx.text(key).to_owned();
        CreditsView {
            title: words("credits.title"),
            thanks: words("credits.thanks"),
            close: words("modal.close"),
            columns: all
                .into_iter()
                .skip(sheet * COLUMNS)
                .take(COLUMNS)
                .collect(),
            changes: words("credits.changes"),
            turn: (sheets > 1).then(|| {
                [
                    (words("credits.earlier"), sheet > 0),
                    (words("credits.later"), sheet + 1 < sheets),
                ]
            }),
            hover: self.hover,
            held: self.held,
        }
    }

    /// Turns to the next sheet, or the one before, if there is one.
    fn turn(&mut self, ctx: &mut Ctx<Data>, later: bool) {
        let sheets = columns(lines(ctx)).len().div_ceil(COLUMNS).max(1);
        let to = if later {
            (self.sheet + 1).min(sheets - 1)
        } else {
            self.sheet.saturating_sub(1)
        };
        if to != self.sheet {
            self.sheet = to;
            ctx.audio.menu(MenuSound::Select);
        }
    }
}

impl Screen<Data> for CreditsScreen {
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
        let Some(pointer) = &pointer else {
            self.hover = None;
            self.held = false;
            return Transition::None;
        };
        pointing::cursor(ctx, pointer.over, |on| on.item != hit::OUTSIDE);
        self.hover = pointer.over.map(HoverRef::of);
        self.held = HoverRef::held(pointer);
        if pointer.wheel != 0 {
            self.turn(ctx, pointer.wheel < 0);
        }
        let clicked = pointer.clicked.filter(|h| h.widget == widget::MODAL);
        match clicked.map(|h| h.item) {
            Some(hit::OUTSIDE | hit::CLOSE) => {
                ctx.audio.menu(MenuSound::Cancel);
                return Transition::pop_with(Left::by(PauseChoice::Resume, self.gate));
            }
            Some(EARLIER) => self.turn(ctx, false),
            Some(LATER) => self.turn(ctx, true),
            _ => {}
        }
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        crate::skin::laid::begin();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> CreditLine {
        CreditLine::Work(WorkView {
            title: String::new(),
            author: String::new(),
            license: String::new(),
            source: String::new(),
        })
    }

    #[test]
    fn a_column_holds_no_more_than_its_lines_and_ends_with_no_heading() {
        let mut lines = vec![CreditLine::Heading("a".to_owned())];
        lines.extend(std::iter::repeat_with(work).take(6));
        lines.push(CreditLine::Heading("b".to_owned()));
        lines.extend(std::iter::repeat_with(work).take(9));
        let all = lines.len();
        let columns = columns(lines);
        assert!(columns.len() > 1);
        assert_eq!(columns.iter().map(Vec::len).sum::<usize>(), all);
        for column in &columns {
            assert!(column.iter().map(CreditLine::tall).sum::<usize>() <= COLUMN_LINES);
            assert!(matches!(column.last(), Some(CreditLine::Work(_))));
        }
    }
}
