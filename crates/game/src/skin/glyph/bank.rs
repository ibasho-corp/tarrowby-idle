//! The bank's painter (ticket 0508): the tabs (`TAB`) and the search box (a
//! `BUTTON` hit, item 0) on the bench; under them a copper drawer with the
//! grid's slots in the window shown (`SLOT`, whose item is the slot's place
//! among the view's slots), the free slots, those still boarded over, and
//! the slots used and the value along its foot; beside it a sheet of vellum
//! that tells of the picked item with its buttons (`BUTTON`, items 1 on),
//! or of the whole bank; and an open item menu beside its slot (`MODAL`,
//! one per row).
//!
//! A slot is a tray: its rim is the item's rarity, and the pick a line of
//! light round it, so one never hides the other; in it the icon, the count
//! at its top right, and at its foot the name, or the quality; its top left corner turned down for what is new, a padlock for a
//! lock. While the player selects, a box to tick there, and the sheet is that of what
//! is chosen ([`super::bank_select`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::{PxRect, WidgetKey};

use super::modal::close_mark;
use super::workbench::{paint_menu, strap};
use crate::pages::bank::{
    BAND, BankLayout, BankMenuView, BankView, Fact, ItemDetailView, LedgerView, OTHER, SEARCH_BOX,
    SHOW, Says, SlotMark, SlotView,
};
use crate::pages::bank_hold::HOLD;
use crate::pages::bank_select::SELECT;
use crate::pages::bank_sort::{SORT, WAY};
use crate::pages::in_use::UseView;
use crate::pages::search::CLEAR_SEARCH;
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::space::{BUTTON, LINE, METER, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, motion, widget};
use crate::view::header::price_item;
use crate::view::{ButtonView, NumberView, ScrollView};

/// A tray's width and height: a slot's 80 pixels without the gaps to the next ones.
const TRAY: i32 = 76;
const TALL: i32 = 74;
/// How wide a tray's rim is: no picture lies on it.
const RIM: i32 = 4;
/// How far it begins before its slot, whose cells are where a board shuts it.
const OUT: i32 = 2;
/// The item menu's width.
const MENU_W: i32 = 272;
/// The item menu's name and close mark.
const MENU_HEAD: i32 = 48;
/// The tray on the sheet of the whole bank, its icon at six times its size in it.
const LARGE: i32 = 112;
/// The picked item's: at four times its size.
const SMALL: i32 = 72;
/// One's with too much to say of it for that: at three.
const TINY: i32 = 56;
/// The closest its facts' lines come.
const CLOSE: i32 = 19;
/// The search box's mark while it takes typing.
const CARET: &str = "_";

/// Where the menu `menu` goes, slot `first` the first shown: beside its
/// slot, on the side with room, inside the drawer's height.
fn menu_rect(menu: &BankMenuView, first: usize, layout: &BankLayout) -> Option<PxRect> {
    let n = usize::from(menu.slot).checked_sub(first)?;
    let slot = layout.slot(i32::try_from(n).ok()?).px();
    let rows = i32::try_from(menu.rows.len()).unwrap_or(0);
    let h = MENU_HEAD + rows * (BUTTON + S1) + S3;
    let right = slot.x + TRAY - OUT + S2;
    let x = if right + MENU_W <= layout.sheet.x + layout.sheet.w {
        right
    } else {
        slot.x - MENU_W - S2
    };
    let foot = layout.drawer.y + layout.drawer.h - h - S2;
    Some(Rect::new(x, slot.y.min(foot), MENU_W, h))
}

/// Paints `view` in the page's parts `layout`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &BankView,
    scroll: ScrollView,
    layout: &BankLayout,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    // The drawer and the sheet lie on the bench, not on the page's leather.
    kit.bench(layout.page);
    let named = (0..).zip(&view.tabs);
    let named = named.map(|(i, tab)| (tab.label.as_str(), view.tab == i));
    let tabs = layout.tabs;
    let mut end = tabs.x + tabs.w;
    if let Some(hold) = &view.hold_button {
        let hit = (widget::BUTTON, HOLD);
        kit.button(&hold.label, layout.hold, press(hold), hit);
        end = layout.hold.x - S2;
    }
    if view.hold.is_none() {
        kit.tabs(named, (tabs.x, tabs.y), end);
        search(
            &mut kit,
            (&view.search, view.searching, view.search_clear.as_deref()),
            layout.search,
            SEARCH_BOX,
        );
        let select = &view.select_button;
        kit.button(
            &select.label,
            layout.select,
            press(select),
            (widget::BUTTON, SELECT),
        );
    }
    kit.drawer(layout.drawer);
    foot(&mut kit, view, layout);
    strap(&mut kit, (&view.show, &[]), layout.show, SHOW, false);
    let first = usize::from(scroll.first) * usize::from(view.cols);
    let shown = usize::from(view.rows) * usize::from(view.cols);
    let mut slots = Vec::with_capacity(shown);
    for n in first..first + shown {
        let at = layout.slot(i32::try_from(n - first).unwrap_or(0)).px();
        let at = Rect::new(at.x - OUT, at.y - OUT, TRAY, TALL);
        match u16::try_from(n).ok().and_then(|n| view.slot(n)) {
            Some(slot) => {
                back(&mut kit, slot, at);
                slots.push((slot, at));
                let item = u32::try_from(n).unwrap_or(u32::MAX);
                kit.buf.hit(at, widget::SLOT, item);
            }
            // The hold is a few places and no more.
            None if view.hold.is_some() && n >= view.shut.into() => {}
            None if view.used.is_some() && n >= view.shut.into() => {
                kit.shutter(at.x + OUT, at.y + OUT);
            }
            None => kit.tray(at, Rim::Empty),
        }
    }
    fill_slots(&mut kit, &slots, view.says == Says::Quality);
    if let Some(empty) = &view.empty {
        let g = layout.grid.px();
        let w = kit.width(Face::Name, empty) + 2 * PAD;
        let trays = i32::from(view.cols) * (TRAY + S1) - S2;
        let x = g.x + (trays - w) / 4 * 2;
        let label = Rect::new(x, g.y + 2 * TALL - S2, w, BUTTON + S2);
        kit.tag(label, false);
        let y = kit.middle(Face::Name, label) - 1;
        kit.text_center(Face::Name, empty, label, y, Ink::Tan);
    }
    super::scroll::paint(skin, Bar::Page, scroll, &layout.grid, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    match (&view.select, &view.detail) {
        _ if let Some(hold) = &view.hold => {
            super::bank_hold::paint(&mut kit, hold, view.picked.as_ref(), layout.sheet);
        }
        (Some(select), _) => super::bank_select::paint(&mut kit, select, layout.sheet),
        (None, Some(item)) => detail(&mut kit, item, layout.sheet),
        (None, None) => ledger(&mut kit, &view.ledger, layout.sheet),
    }
    if let Some(menu) = &view.menu
        && let Some(r) = menu_rect(menu, first, layout)
    {
        item_menu(&mut kit, menu, r);
    }
    if let Some(menu) = &view.sort.menu {
        paint_menu(&mut kit, menu, layout.drawer);
    }
    if let Some(menu) = view.select.as_ref().and_then(|select| select.menu.as_ref()) {
        paint_menu(&mut kit, menu, layout.sheet);
    }
}

/// The number `view` in the box `r`, the `hit` that lets the player type it: its digits, all
/// marked at first and with a caret behind them while it takes typing. `band` is the
/// quality's that it stands for at rest.
pub fn number(
    kit: &mut Kit<'_>,
    (view, band): (&NumberView, Option<u8>),
    (face, ink): (Face, Ink),
    r: PxRect,
    hit: (WidgetKey, u32),
) {
    kit.tray(r, if view.typing { Rim::Picked } else { Rim::Empty });
    let wide = kit.width(face, &view.words);
    let (x, y) = (r.x + (r.w - wide) / 2, kit.middle(face, r));
    let marked = view.typing && view.all;
    if marked {
        let under = Rect::new(x - 2, r.y + S1, wide + 4, r.h - 2 * S1);
        kit.fill(under, Ink::Copper);
    }
    if let Some(band) = band.filter(|_| !view.typing) {
        kit.quality(face, band, &view.words, r.x + S2, y);
    } else {
        let own = if marked { Ink::Well } else { ink };
        let end = kit.text(face, &view.words, x, y, own);
        if view.typing {
            kit.text(face, CARET, end, y, ink);
        }
    }
    kit.buf.hit(r, hit.0, hit.1);
}

/// How wide the box of [`number`] is for any up to `most`.
pub fn number_width(kit: &Kit<'_>, face: Face, most: u32) -> i32 {
    // The widest digit in each place, and the caret on both sides: the number is centered.
    let digits = "0".repeat(most.to_string().len());
    kit.width(face, &digits) + 2 * kit.width(face, CARET) + 2 * S2
}

/// The search box over `at`, the `BUTTON` hit `item`: its words, a caret
/// while it takes typing, and at its end the mark that clears it.
pub fn search(
    kit: &mut Kit<'_>,
    (words, typing, clear): (&str, bool, Option<&str>),
    at: PxRect,
    item: u32,
) {
    let (rim, ink) = if typing {
        (Rim::Picked, Ink::Parchment)
    } else {
        (Rim::Empty, Ink::Dim)
    };
    kit.tray(at, rim);
    let caret = if typing { CARET } else { "" };
    let words = format!("{words}{caret}");
    // The mark has room about it of its own.
    let end = if clear.is_some() { at.h } else { S3 };
    let words = kit.fitted(Face::Note, &words, at.w - S3 - end);
    let y = kit.middle(Face::Note, at);
    kit.text(Face::Note, &words, at.x + S3, y, ink);
    kit.buf.hit(at, widget::BUTTON, item);
    if let Some(clear) = clear {
        let side = at.h - S2;
        let end = Rect::new(at.x + at.w - side - S1, at.y + S1, side, side);
        kit.button(clear, end, Press::Quiet, (widget::BUTTON, CLEAR_SEARCH));
    }
}

/// The drawer's foot: the slots used and their meter (the pantry has none),
/// what the slots are ordered by, and the value.
fn foot(kit: &mut Kit<'_>, view: &BankView, layout: &BankLayout) {
    let (r, [by, way]) = (layout.foot, layout.sort);
    let y = kit.middle(Face::Note, r);
    let end = kit.text(Face::Note, &view.used_text, r.x, y, Ink::Tan);
    if let Some((used, of)) = view.used {
        let x = end + GAP_BAR;
        let bar = Rect::new(x, r.y + (r.h - METER) / 2, by.x - GAP_BAR - x, METER);
        let tone = if used >= of { Tone::Wound } else { Tone::Kept };
        kit.bar(bar, used.into(), of.into(), tone);
    }
    if view.hold.is_none() {
        strap(kit, (&view.sort.by, &[]), by, SORT, true);
    }
    if let Some(button) = &view.sort.way {
        strap(kit, (button, &[]), way, WAY, false);
    }
    let name = view.ledger.facts.last().map_or("", |worth| &worth.label);
    // A long price is written smaller, so that its name is always there.
    let room = r.x + r.w - (way.x + way.w + S2) - kit.width(Face::Note, name) - S2;
    let faces = [Face::Body, Face::Note];
    let fits = |face: &&Face| kit.coins_width(**face, view.worth) <= room;
    let face = faces.iter().find(fits).copied().unwrap_or(Face::Note);
    let x = r.x + r.w - kit.coins_width(face, view.worth);
    let at = kit.middle(face, r);
    let end = kit.coins(face, view.worth, (x, at), Ink::Ochre);
    told(kit, view.worth, Rect::new(x, r.y, end - x, r.h));
    let name = kit.fitted(Face::Note, name, x - S2 - (way.x + way.w + S2));
    kit.text_right(Face::Note, &name, x - S2, y, Ink::Dim);
}

/// The sign of what is in use.
const USED: i32 = 16;
/// Between the slots used and their meter.
const GAP_BAR: i32 = 12;

/// Between a tray's side and its name.
const SIDE: i32 = 3;
/// From a tray's top to the first line of its name, and from that to the second.
const NAME: i32 = 42;
const NAME_LINE: i32 = 13;

/// A line of a tray's name, and where it goes.
type NameLine = (String, PxRect);

/// The lines of `name` along the foot of the tray `at`, one or two: what fits in the first,
/// and all the rest in the second, which slides if that is more. The first of two lies on a
/// plate, over the picture's foot.
fn name_lines(kit: &mut Kit<'_>, name: &str, at: PxRect) -> [Option<NameLine>; 2] {
    let line = |n: i32| {
        let (y, h) = (at.y + NAME + n * NAME_LINE, kit.line_height(Face::Small));
        Rect::new(at.x + SIDE, y, at.w - 2 * SIDE, h)
    };
    let (over, foot) = (line(0), line(1));
    let mut lines = kit.lines(Face::Small, name, over.w).into_iter();
    let first = lines.next().unwrap_or_default();
    let rest = lines.collect::<Vec<_>>().join(" ");
    if rest.is_empty() {
        return [Some((first, foot)), None];
    }
    let w = kit.width(Face::Small, &first);
    let w = if motion::stands(w - over.w) {
        w
    } else {
        over.w
    };
    let plate = Rect::new(over.x + (over.w - w) / 2, over.y + 3, w, NAME_LINE);
    kit.dark(plate);
    [Some((first, over)), Some((rest, foot))]
}

/// The back of `slot` over `at`: its tray, its rim the item's rarity, and a line of light
/// round it when it is the pick.
fn back(kit: &mut Kit<'_>, slot: &SlotView, at: PxRect) {
    kit.tray(at, Rim::of_rarity(slot.rarity));
    if slot.has(SlotMark::Selected) {
        kit.glow(at.x + TRAY / 2, at.y + TALL / 2, TRAY * 3 / 2, 150);
        for (x, y, w, h) in [
            (-4, -4, TRAY + 8, 2),
            (-4, TALL + 2, TRAY + 8, 2),
            (-4, -2, 2, TALL + 4),
            (TRAY + 2, -2, 2, TALL + 4),
        ] {
            kit.fill(Rect::new(at.x + x, at.y + y, w, h), Ink::Lit);
        }
    }
}

/// What lies on the backs of `slots`, each over its place: the icon, the count over its top
/// and its name or, for `quality`, that along its foot; its marks. All icons come first, then
/// all plates, and so on: each change of picture is a draw call of the graphics chip, five
/// for each tray if they were filled one by one.
// check-text: not a data name, the view's words in the player's language
fn fill_slots(kit: &mut Kit<'_>, slots: &[(&SlotView, PxRect)], quality: bool) {
    // To the left, clear of the count, and inside the rim; at one place whatever is
    // written under it.
    let icon = |at: PxRect| Rect::new(at.x + 8, at.y + RIM, 48, 48);
    for (slot, at) in slots {
        kit.icon(&slot.icon.id, false, icon(*at));
    }
    for (slot, at) in slots {
        if slot.bundles.is_some() {
            crate_front(kit, icon(*at));
        }
    }
    if quality {
        for (slot, at) in slots {
            let low = (at.x + 6, at.y + 52);
            kit.quality_in(Face::Note, slot.ql_band, &slot.ql, low, Ink::Tan);
        }
    } else {
        let names = slots.iter();
        let names: Vec<_> = names.map(|(s, at)| name_lines(kit, &s.name, *at)).collect();
        for (line, r) in names.iter().flatten().flatten() {
            kit.text_sliding(Face::Small, line, *r, Ink::Parchment);
        }
    }
    let counted = slots.iter().filter(|(slot, _)| !slot.count.is_empty());
    let counts = counted.map(|(slot, at)| {
        let plate = kit.count_plate(&slot.count, at.x + TRAY - 4, at.y + 4);
        (&slot.count, plate)
    });
    for (count, plate) in counts.collect::<Vec<_>>() {
        kit.count_on(count, plate);
    }
    for (slot, at) in slots {
        marks(kit, slot, *at);
    }
}

/// The marks of `slot` on its tray `at`.
fn marks(kit: &mut Kit<'_>, slot: &SlotView, at: PxRect) {
    if slot.has(SlotMark::InUse) {
        // Beside the picture, not over its edge.
        kit.in_use(Rect::new(at.x + TRAY - 20, at.y + 28, 14, USED));
    }
    if slot.has(SlotMark::Locked) {
        kit.padlock(at.x + 6, at.y + 28, 1);
    }
    for (mark, tick) in [
        (SlotMark::Open, None),
        (SlotMark::Ticked, Some(true)),
        (SlotMark::Partly, Some(false)),
    ] {
        if slot.has(mark) {
            super::bank_select::tick(kit, tick, (at.x + 4, at.y + 4), super::bank_select::BOX);
        }
    }
    if slot.has(SlotMark::New) {
        kit.fold(at.x + 4, at.y + 4);
    }
}

/// How the tray at the head of a sheet lies.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Head {
    /// How wide the tray is.
    side: i32,
    /// How far it is from the sheet's top.
    top: i32,
    /// The name and the line under it are beside it, not under it.
    beside: bool,
    /// The words about the thing are left out: all its facts are there.
    brief: bool,
}

impl Head {
    /// A tray `side` wide in the middle of the sheet, `top` from its top.
    const fn over(side: i32, top: i32) -> Head {
        Head {
            side,
            top,
            beside: false,
            brief: false,
        }
    }

    /// A tray `side` wide at the left, the name beside it, without the words if `brief`.
    const fn beside(side: i32, brief: bool) -> Head {
        Head {
            side,
            top: S3,
            beside: true,
            brief,
        }
    }

    /// The tray on the sheet `r`.
    fn tray(self, r: PxRect) -> PxRect {
        let x = if self.beside {
            r.x + PAD
        } else {
            r.x + (r.w - self.side) / 2
        };
        Rect::new(x, r.y + self.top, self.side, self.side)
    }
}

/// The head of the whole bank's sheet, its tray under its ring.
const LEDGER: Head = Head::over(LARGE, HUNG);

/// The heads of an item's sheet, the first that leaves its facts room is taken. The
/// picture is one size for all as far as there is room: the tray goes without its ring
/// first, then beside the name; it is smaller before the words about the thing are left
/// out, which say nothing to go by.
const HEADS: [Head; 6] = [
    Head::over(SMALL, HUNG),
    Head::over(SMALL, S3),
    Head::beside(SMALL, false),
    Head::beside(TINY, false),
    Head::beside(SMALL, true),
    Head::beside(TINY, true),
];

/// The open crate a bundle stands in, over the foot of its picture, which is in `r`: two
/// planks between posts. What is in it still shows. Nothing loose has one.
fn crate_front(kit: &mut Kit<'_>, r: PxRect) {
    // In the dots of the picture, which is 16 of them wide.
    let dot = (r.w / 16).max(1);
    let (left, top) = (
        r.x + (r.w - 16 * dot) / 2,
        r.y + i32::midpoint(r.h, 16 * dot) - 7 * dot,
    );
    let mut fill = |(x, y): (i32, i32), (w, h): (i32, i32), ink| {
        kit.fill(
            Rect::new(left + x * dot, top + y * dot, w * dot, h * dot),
            ink,
        );
    };
    fill((0, 0), (16, 7), Ink::Well);
    // Each plank is lit from above.
    for y in [1, 4] {
        fill((1, y), (14, 1), Ink::Bark);
        fill((1, y + 1), (14, 1), Ink::Button);
    }
    fill((1, 3), (14, 1), Ink::Tag);
    for x in [1, 13] {
        fill((x, 1), (2, 5), Ink::Bark);
        fill((x + 1, 1), (1, 5), Ink::Button);
        // Its nails.
        fill((x, 2), (1, 1), Ink::Tag);
        fill((x, 5), (1, 1), Ink::Tag);
    }
}

/// How far from a sheet's top its tray is, under the ring it hangs by.
const HUNG: i32 = 38;

/// The name `name` of a sheet's thing beside its tray, `w` wide: in the face that has
/// room for it, or in two lines.
pub fn name_beside(kit: &Kit<'_>, name: &str, w: i32) -> (Face, Vec<String>) {
    let faces = [Face::Head, Face::Name, Face::Body];
    let fits = faces.into_iter().find(|&face| kit.width(face, name) <= w);
    let face = fits.unwrap_or(Face::Body);
    (face, kit.some_lines(face, name, w, 2))
}

/// How tall [`sheet_head`] is for these words on a sheet `r`.
fn head_height(
    kit: &Kit<'_>,
    (name, line, about): (&str, &str, &str),
    r: PxRect,
    head: Head,
) -> i32 {
    let about = if head.brief { "" } else { about };
    let said = kit.lines(Face::Note, about, r.w - 2 * PAD).len().min(3);
    let said = i32::try_from(said).unwrap_or(0) * kit.line_height(Face::Note);
    let line = if line.is_empty() {
        0
    } else {
        kit.line_height(Face::Action) + S1
    };
    let named = if head.beside {
        let (face, names) = name_beside(kit, name, r.w - 2 * PAD - head.side - S2);
        let names = i32::try_from(names.len()).unwrap_or(1);
        (names * kit.line_height(face) + line).max(head.side + S1)
    } else {
        head.side + S1 + kit.line_height(Face::Head) + line
    };
    head.top + named + said + 2 * S2
}

/// The top of a sheet over `r`: a tray with `icon` in it, a name and a line under it or
/// beside it, and a paragraph; says where the next goes.
fn sheet_head(
    kit: &mut Kit<'_>,
    icon: (&str, Rim),
    (name, line, about): (&str, &str, &str),
    r: PxRect,
    head: Head,
) -> i32 {
    // Hung by its ring, but where the words need the room of it.
    kit.vellum(r, head.top == HUNG);
    let tray = head.tray(r);
    kit.item(icon.0, false, tray, icon.1);
    let w = r.w - 2 * PAD;
    let mut y;
    if head.beside {
        y = tray.y;
        let x = tray.x + tray.w + S2;
        let (face, names) = name_beside(kit, name, r.x + r.w - PAD - x);
        for name in &names {
            kit.text(face, name, x, y, Ink::Script);
            y += kit.line_height(face);
        }
        if !line.is_empty() {
            kit.text(Face::Action, line, x, y, Ink::ScriptCoin);
            y += kit.line_height(Face::Action) + S1;
        }
        y = y.max(tray.y + tray.h + S1);
    } else {
        y = tray.y + tray.h + S1;
        // A long name takes the smaller face before it is cut.
        let (face, name) = kit.fitted_in(&[Face::Head, Face::Name, Face::Body], name, w);
        kit.text_center(face, &name, r, y, Ink::Script);
        y += kit.line_height(face);
        if !line.is_empty() {
            kit.text_center(Face::Action, line, r, y, Ink::ScriptCoin);
            y += kit.line_height(Face::Action) + S1;
        }
    }
    let about = if head.brief { "" } else { about };
    for line in kit.some_lines(Face::Note, about, w, 3) {
        kit.text_center(Face::Note, &line, r, y, Ink::ScriptDim);
        y += kit.line_height(Face::Note);
    }
    y += S2;
    kit.fill(Rect::new(r.x + PAD, y, w, 2), Ink::ScriptRule);
    y + S2
}

/// A price: `label` quiet at `r`'s left, `copper` coins at its right.
pub fn price(kit: &mut Kit<'_>, label: &str, copper: u64, r: PxRect, ink: Ink) {
    let x = kit.price(label, copper, r, ink);
    told(kit, copper, Rect::new(x, r.y, r.x + r.w - x, r.h));
}

/// The price of `copper` painted over `r` names its coins under the pointer.
fn told(kit: &mut Kit<'_>, copper: u64, r: PxRect) {
    if let Some(item) = price_item(copper) {
        kit.buf.hit(r, widget::HEADER, item);
    }
}

/// `facts` by the lines they take `w` wide: a value longer than its row goes on under it.
fn fact_lines<'a>(kit: &Kit<'_>, facts: &'a [Fact], w: i32) -> Vec<(&'a Fact, Vec<String>)> {
    let said = facts.iter().map(|fact| {
        let room = w - kit.width(Face::Note, &fact.label) - S1;
        let room = room.max(w * 3 / 5);
        let long = fact.coins.is_none() && kit.width(Face::Note, &fact.value) > room;
        let lines = if long {
            kit.lines(Face::Note, &fact.value, room)
        } else {
            vec![fact.value.clone()]
        };
        (fact, lines)
    });
    said.collect()
}

/// `facts` a line each from `y`, no further than `foot`.
pub fn facts(kit: &mut Kit<'_>, facts: &[Fact], r: PxRect, y: i32, foot: i32) -> i32 {
    let facts = fact_lines(kit, facts, r.w - 2 * PAD);
    let count: usize = facts.iter().map(|(_, lines)| lines.len()).sum();
    let count = i32::try_from(count).unwrap_or(1).max(1);
    let step = ((foot - y) / count).min(LINE);
    let mut y = y;
    for (fact, lines) in facts {
        for (n, line) in lines.iter().enumerate() {
            let at = Rect::new(r.x + PAD, y, r.w - 2 * PAD, step);
            let label = if n == 0 { fact.label.as_str() } else { "" };
            match fact.coins {
                Some(copper) => price(kit, label, copper, at, Ink::ScriptCoin),
                None => kit.fact(label, line, at, Ink::Script),
            }
            y += step;
        }
    }
    y
}

/// The sheet of the picked item `picked`, its buttons along its foot.
// check-text: not a data name, the view's words in the player's language
fn detail(kit: &mut Kit<'_>, picked: &ItemDetailView, r: PxRect) {
    let icon = (picked.icon.id.as_str(), Rim::of_rarity(picked.rarity));
    let cells = picked.buttons.len() + usize::from(picked.wide.is_some());
    let rows = i32::try_from(cells.div_ceil(2)).unwrap_or(2);
    let buttons = r.y + r.h - rows * BUTTON - (rows - 1) * S2 - S3;
    let wide = r.w - 2 * PAD - USED - S2;
    let used = picked.used.as_ref();
    let lines = used.map_or_default(|u| kit.some_lines(Face::Note, &u.words, wide, 3));
    let line = kit.line_height(Face::Note);
    let said_tall = match i32::try_from(lines.len()).unwrap_or(0) {
        0 => 0,
        lines => lines * line + S2,
    };
    let foot = buttons - S2 - if picked.kept.is_some() { LINE } else { 0 } - said_tall;
    // Food says more, and has more buttons: its head gives way as far as its facts
    // need the room.
    let said = fact_lines(kit, &picked.facts, r.w - 2 * PAD);
    let said: usize = said.iter().map(|(_, lines)| lines.len()).sum();
    let facts_tall = i32::try_from(said).unwrap_or(0) * CLOSE;
    let bands_tall = if picked.bands.is_empty() {
        0
    } else {
        2 * kit.line_height(Face::Note) + S2
    };
    let room = foot - r.y - LINE - bands_tall - facts_tall;
    let words = (
        picked.name.as_str(),
        picked.kind.as_str(),
        picked.about.as_str(),
    );
    let fits = |head: &&Head| head_height(kit, words, r, **head) <= room;
    // What a rare one's words say is found nowhere else.
    let last = HEADS.len() - 2 * usize::from(picked.rarity > 0);
    let heads = &HEADS[..last];
    let head = heads.iter().find(fits).or(heads.last());
    let head = head.copied().unwrap_or(HEADS[0]);
    let y = sheet_head(kit, icon, words, r, head);
    if picked.packed {
        let tray = head.tray(r);
        crate_front(
            kit,
            Rect::new(tray.x + 4, tray.y + 4, tray.w - 8, tray.h - 8),
        );
    }
    kit.book(picked.icon.book, head.tray(r));
    // The quality first, struck beside its number.
    let line = Rect::new(r.x + PAD, y, r.w - 2 * PAD, LINE);
    let at = kit.middle(Face::Note, line);
    kit.text(Face::Note, &picked.ql_label, line.x, at, Ink::ScriptDim);
    let x = line.x + line.w - kit.width(Face::Body, &picked.ql) - 22;
    let at = kit.middle(Face::Body, line);
    kit.quality_in(Face::Body, picked.ql_band, &picked.ql, (x, at), Ink::Script);
    let y = bands(kit, picked, r, y + LINE);
    facts(kit, &picked.facts, r, y, foot);
    if let Some(used) = used {
        let at = Rect::new(r.x + PAD, foot, r.w - 2 * PAD, said_tall);
        use_lines(kit, used, &lines, at);
    }
    if let Some(kept) = &picked.kept {
        kit.text_center(
            Face::Note,
            kept,
            r,
            foot + said_tall + S1,
            Ink::ScriptDanger,
        );
    }
    // Two by two, the third pair first: eating is what food is for.
    let half = (r.w - 2 * PAD - S2) / 4 * 2;
    let wide = picked.wide.map(i32::from);
    for (n, button) in (0..).zip(&picked.buttons) {
        // The wide one has its row for itself.
        let i = n + i32::from(wide.is_some_and(|wide| n > wide));
        let at = Rect::new(
            r.x + PAD + (i % 2) * (half + S2),
            buttons + (i / 2 + rows - 2) % rows * (BUTTON + S2),
            if wide == Some(n) { 2 * half + S2 } else { half },
            BUTTON,
        );
        let item = 1 + u32::try_from(n).unwrap_or(0);
        kit.button(&button.label, at, press(button), (widget::BUTTON, item));
    }
}

/// What `used` says, `lines`, over `r`: the sign before it for what is in use; for
/// a spare the way to what is used in its place.
fn use_lines(kit: &mut Kit<'_>, used: &UseView, lines: &[String], r: PxRect) {
    let line = kit.line_height(Face::Note);
    let mut x = r.x;
    if used.used {
        kit.in_use(Rect::new(x, r.y + (line - USED) / 2, USED, USED));
        x += USED + S2;
    }
    for (n, words) in (0..).zip(lines) {
        let at = (x, r.y + n * line);
        let last = usize::try_from(n + 1).is_ok_and(|n| n == lines.len());
        if used.other.is_some() && last {
            kit.link(Face::Note, words, at, Ink::Script);
        } else {
            kit.text(Face::Note, words, at.0, at.1, Ink::Script);
        }
    }
    if used.other.is_some() {
        kit.link_hit(Rect::new(r.x - S1, r.y, r.w + S2, r.h - S1), OTHER);
    }
}

/// The units of `picked` by quality band across `r` from `y`, each a
/// `BUTTON` hit from [`BAND`] on: its mark and points, its count under them.
/// Says where the next goes.
// check-text: not a data name, the view's words in the player's language
fn bands(kit: &mut Kit<'_>, picked: &ItemDetailView, r: PxRect, y: i32) -> i32 {
    let count = i32::try_from(picked.bands.len()).unwrap_or(0);
    if count == 0 {
        return y;
    }
    let (across, line) = (r.w - 2 * PAD, kit.line_height(Face::Note));
    let each = (across / count).min(96) / 2 * 2;
    // Six of them have no room for their mark, and share what is left between their names.
    let marked = each >= 74;
    let named = picked.bands.iter();
    let named = named.map(|band| kit.width(Face::Note, &band.points));
    let spare = (across - named.sum::<i32>()) / count;
    let mut x = r.x + PAD;
    for band in &picked.bands {
        let wide = if marked {
            each
        } else {
            kit.width(Face::Note, &band.points) + spare
        };
        let at = Rect::new(x, y, wide - S1, 2 * line + S1);
        x += wide;
        let ink = if band.lit {
            kit.tag(at, true);
            Ink::Parchment
        } else {
            Ink::Script
        };
        if marked {
            kit.quality_in(Face::Note, band.band, &band.points, (at.x + 2, at.y), ink);
        } else {
            kit.text_center(Face::Note, &band.points, at, at.y, ink);
            let under = Rect::new(at.x + S1, at.y + line - 2, at.w - 2 * S1, 2);
            kit.fill(under, Ink::QL_BANDS[usize::from(band.band).min(5)]);
        }
        kit.text_center(Face::Note, &band.count, at, at.y + line, ink);
        kit.buf.hit(at, widget::BUTTON, BAND + u32::from(band.band));
    }
    y + 2 * line + S2
}

/// The sheet of the whole bank.
// check-text: not a data name, the view's words in the player's language
fn ledger(kit: &mut Kit<'_>, view: &LedgerView, r: PxRect) {
    let words = (view.name.as_str(), "", view.about.as_str());
    let icon = (view.icon.id.as_str(), Rim::Common);
    let y = sheet_head(kit, icon, words, r, LEDGER);
    let y = facts(kit, &view.facts, r, y, r.y + r.h - KEY_H) + S2;
    key(kit, view, r, y);
}

/// What the key to the slots takes at the sheet's foot.
const KEY_H: i32 = 206;
/// A tray of the key.
const KEY_TRAY: i32 = 40;

/// How to read a slot, from `y`: a mark for each quality band with where
/// it starts, and a tray for each rarity with its name.
fn key(kit: &mut Kit<'_>, view: &LedgerView, r: PxRect, y: i32) {
    let (x, w) = (r.x + PAD, r.w - 2 * PAD);
    let mut y = y;
    let heading = |kit: &mut Kit<'_>, name: &str, y: i32| {
        kit.fill(Rect::new(x, y, w, 2), Ink::ScriptRule);
        kit.text(Face::Note, name, x, y + S1, Ink::ScriptCoin);
        y + S1 + kit.line_height(Face::Note) + S1
    };
    let share = |of: usize| w / i32::try_from(of.max(1)).unwrap_or(1);
    y = heading(kit, &view.marks_name, y);
    for (at, (band, from)) in (0..).zip((0u8..).zip(&view.marks)) {
        let x = x + at * share(view.marks.len());
        kit.quality_in(Face::Note, band, from, (x, y), Ink::Script);
    }
    y += kit.line_height(Face::Note) + S2;
    kit.in_use(Rect::new(x, y, USED, USED));
    kit.text(
        Face::Note,
        &view.used_name,
        x + USED + S2,
        y - 1,
        Ink::Script,
    );
    y += kit.line_height(Face::Note) + S2;
    y = heading(kit, &view.rims_name, y);
    for (at, (rarity, name)) in (0..).zip((0u8..).zip(&view.rims)) {
        let w = share(view.rims.len());
        let cell = Rect::new(x + at * w, y, w, KEY_TRAY);
        let tray = Rect::new(cell.x + (w - KEY_TRAY) / 4 * 2, y, KEY_TRAY, KEY_TRAY);
        kit.tray(tray, Rim::of_rarity(rarity));
        kit.text_center(Face::Note, name, cell, y + KEY_TRAY + 2, Ink::ScriptDim);
    }
}

/// The item menu `menu` over `r`: its item's name, its close mark and a
/// button a row.
// check-text: not a data name, the view's words in the player's language
fn item_menu(kit: &mut Kit<'_>, menu: &BankMenuView, r: PxRect) {
    kit.clear(r);
    kit.patch(r, Patch::Rest);
    kit.buf.hit(r, widget::MODAL, hit::BOX);
    let name = kit.fitted(Face::Name, &menu.name, r.w - PAD - MENU_HEAD);
    kit.text(Face::Name, &name, r.x + S3, r.y + S3 - 2, Ink::Copper);
    close_mark(kit, &menu.close, r);
    let mut y = r.y + MENU_HEAD;
    for (item, b) in (0..).zip(&menu.rows) {
        let at = Rect::new(r.x + S3, y, r.w - 2 * S3, BUTTON);
        kit.button(&b.label, at, press(b), (widget::MODAL, item));
        y += BUTTON + S1;
    }
}

/// How `b` is pressed.
pub fn press(b: &ButtonView) -> Press {
    match (b.enabled, b.lit) {
        (false, _) => Press::Off,
        (true, true) => Press::Main,
        (true, false) => Press::Quiet,
    }
}
