//! The glyph skin's look: a sample panel painted with every primitive,
//! kept as a text snapshot of its cells, colours and rectangles
//! (`tests/looks/sample_panel.txt`). The only test that reads cells (the
//! architecture's test plan): a changed glyph, colour or bar fails it,
//! and `UPDATE_LOOKS=1 cargo test -p tarrowby-idle --test it look` writes
//! it again, to be read before it is kept. It paints from the public
//! files alone, so the private files never change it.

use std::path::Path;

use game::fmt::Fmt;
use game::shell::Shell;
use game::shell::layout::{Region, Size};
use game::skin::glyph::{GLYPHS_FILE, GlyphSkin};
use game::skin::{FrameKind, Ink, Look, Skin, ql_band, widget};
use game::view::PageView;
use shuyi::assets::palette::PaletteDef;
use shuyi::prelude::{Cell, EngineColor, GlyphBuffer, Rect};
use shuyi::ui::frame::{Palette, PxRect, TextRun};

/// The public palette.
fn palette() -> Palette {
    let source = include_str!("../../files/palette.ron");
    let def = PaletteDef::from_source("palette.ron", source, &[])
        .unwrap_or_else(|e| panic!("the palette reads: {e:?}"));
    Palette::new::<EngineColor>(&def)
        .unwrap_or_else(|e| panic!("the palette has the engine's colours: {e:?}"))
}

/// English numbers, from the public `en.ron`'s `fmt.*` keys.
fn english() -> Fmt {
    let source = include_str!("../../files/en.ron");
    Fmt::from_text(|key| {
        let line = source
            .lines()
            .find(|line| line.trim_start().starts_with(&format!("\"{key}\"")))
            .unwrap_or_else(|| panic!("en.ron has no {key}"));
        let value = line
            .split(": ")
            .nth(1)
            .unwrap_or_else(|| panic!("{key} has no value"));
        value
            .trim()
            .trim_end_matches(',')
            .trim_matches('"')
            .to_owned()
    })
}

/// The sample panel: a frame with a title, icons, a progress bar with its
/// time over it, a quality in its band's ink, pips, and a card, a focused
/// card and a modal's frame beside each other.
fn sample_panel() -> GlyphBuffer {
    let palette = palette();
    let look = Look::from_palette(&palette).unwrap_or_else(|e| panic!("every role: {e:?}"));
    let skin = GlyphSkin::parse(GLYPHS_FILE, include_str!("../../files/skin/glyphs.ron"))
        .unwrap_or_else(|e| panic!("the icons read: {e:?}"));
    let f = english();
    let ground = look.ink(Ink::Ground);
    let mut buf =
        GlyphBuffer::with_spec(game::CONSOLE.sized(48, 14), Cell::new(' ', ground, ground));
    let whole = Region::whole(&buf).inset(1);
    skin.frame(FrameKind::Panel, &whole, &look, &mut buf);
    let inside = whole.inset(1);
    let rows = inside.split_rows(&[
        Size::Cells(1),
        Size::Cells(1),
        Size::Cells(1),
        Size::Cells(1),
        Size::Fill,
    ]);
    let (cw, ch) = buf.spec().cell_px();

    // A title, and the icons after it.
    let title = rows[0].cells;
    buf.print_fg(title.x, title.y, "Felling", look.ink(Ink::Parchment));
    for (i, id) in ["coins", "spark", "page.bank", "no such icon"]
        .iter()
        .enumerate()
    {
        let x = title.x + 10 + 2 * i32::try_from(i).unwrap_or_else(|e| panic!("{e}"));
        skin.icon(id, None, x, title.y, &look, &mut buf);
    }

    // A progress bar with the time left printed over it.
    let bar = rows[1].cells;
    let at = Rect::new(bar.x * cw, bar.y * ch + 4, 20 * cw, ch - 8);
    skin.bar(at, 252, 360, Ink::Ochre, &look, &mut buf);
    let left = f.duration_steps(108);
    buf.print_fg(bar.x + 21, bar.y, &left, look.ink(Ink::Dim));

    // A quality in its band's ink, its chance, and pips.
    let line = rows[2].cells;
    let ql = 713_800;
    let band = Ink::QL_BANDS[usize::from(ql_band(ql))];
    buf.print_fg(line.x, line.y, &f.ql(ql), look.ink(band));
    buf.print_fg(
        line.x + 7,
        line.y,
        &f.chance(620_000_000),
        look.ink(Ink::Text),
    );
    let pips = Rect::new((line.x + 12) * cw, line.y * ch + 4, 44, 8);
    skin.pips(pips, 3, 5, Ink::QlGold, &look, &mut buf);
    buf.print_fg(line.x + 20, line.y, &f.coins(12_005), look.ink(Ink::Ochre));

    // A card, a focused card and a modal's frame.
    let cards = rows[4].split_cols(&[Size::Fill, Size::Fill, Size::Fill]);
    for (card, kind) in cards
        .iter()
        .zip([FrameKind::Card, FrameKind::Active, FrameKind::Modal])
    {
        skin.frame(kind, card, &look, &mut buf);
    }
    buf.seal();
    buf
}

#[test]
fn the_sample_panel_looks_as_kept() {
    let snapshot = sample_panel().to_snapshot(&palette());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/looks/sample_panel.txt");
    if std::env::var_os("UPDATE_LOOKS").is_some() {
        std::fs::create_dir_all(
            path.parent()
                .unwrap_or_else(|| panic!("{} has no folder", path.display())),
        )
        .unwrap_or_else(|e| panic!("the folder: {e:?}"));
        std::fs::write(&path, &snapshot)
            .unwrap_or_else(|e| panic!("the snapshot is written: {e:?}"));
    }
    let kept = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; write it with UPDATE_LOOKS=1", path.display()));
    assert!(
        kept.replace("\r\n", "\n") == snapshot,
        "the sample panel changed; if that was meant, write it again with UPDATE_LOOKS=1 \
         and read it:\n{snapshot}"
    );
}

/// The tray whose name `run` is a line of, if that is wider than the tray and so slides:
/// where the tray is, and the whole name.
fn tray_of(h: &crate::H, run: &TextRun) -> Option<(PxRect, String)> {
    let PageView::Bank(bank) = &h.screen::<Shell>()?.view().page else {
        return None;
    };
    let mut hits = h.game().buffer().hits().iter();
    hits.find_map(|hit| {
        let slot = bank.slot(u16::try_from(hit.item).ok()?);
        let slot = slot.filter(|_| hit.widget == widget::SLOT)?;
        let (r, tray) = (run.rect, hit.rect);
        // What slides fills its line from side to side at any moment.
        let fills = r.x <= tray.x + 3 && r.x + r.w >= tray.x + tray.w - 3;
        let inside = tray.y <= r.y && r.y + r.h <= tray.y + tray.h;
        (fills && inside && slot.name.ends_with(&run.text)).then(|| (tray, slot.name.clone()))
    })
}

/// Fails unless each of the `cut` runs is the name on a tray that slides to its end and
/// back (ticket 0738), so that all of it is seen in time, and the hint of that tray says
/// the whole name.
fn assert_all_slide(h: &mut crate::H, cut: &[TextRun], place: &str) {
    let trays: Vec<_> = cut
        .iter()
        .map(|run| tray_of(h, run).unwrap_or_else(|| panic!("{place}: {:?} is cut", run.text)))
        .collect();
    let mut seen = vec![[false; 2]; cut.len()];
    // Its rest at either end is longer than one of these steps, and a turn of the longest
    // name shorter than all.
    for _ in 0..150 {
        let texts = h.game().buffer().texts();
        for ((run, (tray, _)), [start, end]) in cut.iter().zip(&trays).zip(&mut seen) {
            let own = |now: &&TextRun| {
                let r = now.rect;
                now.text == run.text && r.y == run.rect.y && r.intersect(tray).is_some()
            };
            for now in texts.iter().filter(own) {
                *start |= now.rect.x >= tray.x;
                *end |= now.rect.x + now.rect.w <= tray.x + tray.w;
            }
        }
        h.steps(10);
    }
    for ((run, (tray, name)), seen) in cut.iter().zip(&trays).zip(seen) {
        assert_eq!(seen, [true; 2], "{place}: {:?} doesn't slide", run.text);
        h.point(tray.x + tray.w / 2, tray.y + tray.h / 2);
        let hint = h.screen::<Shell>().map(|s| s.view().hint.clone());
        let hint = hint.unwrap_or_default();
        assert!(hint.starts_with(name.as_str()), "{place}: {name}: {hint}");
    }
    h.leave_pointer();
}

/// Every page and its words fit: no run of letters in the shell is cut or
/// past the frame, on every page of the sidebar. Only a long name on a tray may be cut, and
/// only as [`assert_all_slide`] says.
#[test]
fn no_word_of_the_shell_is_cut_on_any_page() {
    let mut h = crate::in_the_world();
    let rows = |h: &crate::H| {
        let shell = h.screen::<Shell>();
        shell.map_or(0, |s| s.view().sidebar.rows.len())
    };
    for row in 0..rows(&h) {
        let item = u32::try_from(row).unwrap_or_else(|e| panic!("{e}"));
        // A group's row folds: only the pages are opened.
        let shell = h.screen::<Shell>();
        let kind = shell.map(|s| s.view().sidebar.rows[row].kind);
        if kind == Some(game::view::sidebar::RowKind::Group) {
            continue;
        }
        crate::click_hit(&mut h, widget::SIDEBAR, item);
        h.leave_pointer();
        let buf = h.game().buffer();
        let frame = buf.pixel_bounds();
        assert!(!buf.texts().is_empty(), "row {row}");
        for run in buf.texts() {
            let right = run.rect.x + run.rect.w;
            assert!(right <= frame.w, "row {row}: {:?}", run.text);
        }
        let cut = buf.texts().iter().filter(|run| run.cut);
        let cut: Vec<TextRun> = cut.cloned().collect();
        if !cut.is_empty() {
            assert_all_slide(&mut h, &cut, &format!("row {row}"));
        }
    }
}
