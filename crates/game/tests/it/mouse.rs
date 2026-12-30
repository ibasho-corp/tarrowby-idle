//! Scrolling by the mouse (ticket 0408): the wheel and the scroll bar of
//! the sidebar and of the bank's grid, on worlds with more rows than fit.
//! Every check reads the shell's view or its hits, never its cells.

use std::sync::Arc;

use game::session::Session;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::scroll::{Bar, Part, item, window};
use game::skin::widget;
use game::view::ScrollView;
use rules::content::ContentFile;
use rules::content::fixtures::TINY;
use rules::units::Ql;
use shuyi::ui::RawInputEvent;
use shuyi::ui::frame::PxRect;

use crate::{H, click_hit, hit_px, in_the_world};

/// A frame, in seconds.
const FRAME: f32 = 1.0 / 60.0;

/// The window of `bar` in the frame shown.
fn shown(h: &H, bar: Bar) -> ScrollView {
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    window(shell.view(), bar)
}

/// The track of `bar` in the frame shown.
fn track(h: &H, bar: Bar) -> PxRect {
    let hits = h.game().buffer().hits();
    let on =
        |h: &&shuyi::ui::frame::Hit| h.widget == widget::SCROLL && h.item == item(bar, Part::Track);
    hits.iter()
        .find(on)
        .map_or_else(|| panic!("no {bar:?} track"), |hit| hit.rect)
}

/// Drives `bar`, whose list the pixel `over` is on, with the wheel, its
/// arrows and its thumb.
fn scrolls_every_way(h: &mut H, bar: Bar, over: (i32, i32)) {
    let start = shown(h, bar);
    assert_eq!(start.first, 0);
    assert!(start.overflows(), "{start:?}");
    h.point(over.0, over.1);
    h.wheel(-1);
    let wheeled = shown(h, bar).first;
    assert!(wheeled > 0, "the wheel towards the player shows later rows");
    h.wheel(1);
    assert_eq!(shown(h, bar).first, 0);
    h.wheel(1);
    assert_eq!(shown(h, bar).first, 0, "never above the top");

    click_hit(h, widget::SCROLL, item(bar, Part::Down));
    assert_eq!(shown(h, bar).first, 1);
    click_hit(h, widget::SCROLL, item(bar, Part::Up));
    assert_eq!(shown(h, bar).first, 0);

    // The thumb, taken near its top and dragged past the track's foot,
    // then back up beside the bar: the drag goes on off the bar.
    let px = track(h, bar);
    let x = px.x + px.w / 2;
    h.point(x, px.y + 2);
    h.frame(&[RawInputEvent::PointerDown], FRAME);
    assert_eq!(shown(h, bar).first, 0, "taking the thumb moves nothing");
    let room = px.h - start.thumb(px.h).1;
    h.point(x, px.y + 2 + room / 2);
    let middle = shown(h, bar).first;
    assert!(middle > 0 && middle < start.last_first(), "{middle}");
    h.point(x - 90, px.y + px.h + 200);
    assert_eq!(shown(h, bar).first, start.last_first());
    h.point(x - 90, px.y + 2);
    assert_eq!(shown(h, bar).first, 0);
    h.frame(&[RawInputEvent::PointerUp], FRAME);
    h.point(x, px.y + px.h / 2);
    assert_eq!(shown(h, bar).first, 0, "let go, it stays");

    // A click low on the track takes the thumb there.
    h.click(x, px.y + px.h - 2);
    assert_eq!(shown(h, bar).first, start.last_first());
}

#[test]
fn the_wheel_and_the_bar_scroll_the_banks_grid() {
    let mut h = in_the_world();
    let shell = h.screen_mut::<Shell>().unwrap();
    let sim = &mut shell.session_mut().sim;
    let content = sim.content.clone();
    sim.world.bank.slots = u16::MAX;
    // Locked, each has a tray of its own: more than the grid shows.
    let mut tools = content.items.iter().filter(|(_, d)| d.tool.is_some());
    let (tool, _) = tools.next().unwrap_or_else(|| panic!("no tool"));
    for _ in 0..240 {
        let id = rules::InstanceId(sim.world.next_instance);
        sim.world.grant(&content, tool, 1, Ql(10 * Ql::SCALE));
        sim.world.bank.instances.get_mut(&id).unwrap().locked = true;
    }
    shell.ui_mut().page = PageRef::Bank;
    h.steps(1);
    let over = hit_px(&h, widget::SLOT, 0).unwrap();
    scrolls_every_way(&mut h, Bar::Page, over);
}

/// The rules' tiny content with forty more pages, each the woodland's
/// twin: more sidebar rows than fit.
fn many_pages() -> Arc<rules::Content> {
    let pages: Vec<String> = (0..40)
        .map(|n| {
            format!(
                r#"(id: "p{n}", group: "gathering", layout: Sheet, hosts: ["woodcutting"],
                 icon: "page_woodland", sort: {}, tabs: []),"#,
                100 + n
            )
        })
        .collect();
    let words: Vec<String> = (0..40)
        .map(|n| format!(r#""page.p{n}": "Page {n}","#))
        .collect();
    let (pages, words) = (pages.concat(), words.concat());
    let more = format!("(pages: [{pages}], text: {{ {words} }})");
    let files = [
        ContentFile {
            path: "tiny.ron",
            text: TINY,
        },
        ContentFile {
            path: "many.ron",
            text: &more,
        },
    ];
    Arc::new(rules::Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

#[test]
fn the_wheel_and_the_bar_scroll_the_sidebar() {
    let mut h = in_the_world();
    let content = many_pages();
    h.ctx_mut().game.own = content.clone();
    let shell = h.screen_mut::<Shell>().unwrap();
    let guide = game::shell::guide::Kept::default();
    shell.replace(Session::new_game(content, 1), guide);
    h.steps(1);
    let over = hit_px(&h, widget::SIDEBAR, 1).unwrap();
    scrolls_every_way(&mut h, Bar::Sidebar, over);
    // Scrolled to its end, its last row (Settings) shows and opens.
    let rows = h.screen::<Shell>().unwrap().view().sidebar.rows.len();
    click_hit(&mut h, widget::SIDEBAR, u32::try_from(rows - 1).unwrap());
    let shell = h.screen::<Shell>().unwrap();
    assert_eq!(shell.view().header.page, PageRef::Settings.id());
}
