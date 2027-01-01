//! Nothing leaves its box and nothing covers its neighbor, on every page, tab,
//! sheet and window of the game (ticket 0611): the gallery's pictures, and
//! every page of a world that has everything, each of its things picked. Each is
//! looked at twice: as it is, and with the longest name of its kind on
//! everything and the dearest price on all that is sold.
//!
//! What was laid where is the kit's own word (`game::skin::laid`), so a new page
//! painted with it is looked at too, once it is in the gallery's list or in the
//! menu. The console is always 1280 by 720 pixels, whatever the window: a larger
//! window shows the same one larger, so every scale, 16:9 and 16:10 all have this
//! layout.

use std::collections::{BTreeMap, BTreeSet};

use game::pages::{Place, one_of, rares, tabs, tool_pick};
use game::shell::intent::ModalOpen;
use game::shell::modal::hit as modal;
use game::shell::{Shell, cheats, guide};
use game::skin::laid::{self, Laid, What};
use game::skin::widget;
use game::view::overlay::ModalBody;
use game::view::sidebar::RowKind;
use game::view::{PageView, header};
use rules::Command;
use rules::allow::{self, Taker};
use rules::body::Meal;
use rules::cheat::CheatCmd;
use rules::combat::Foe;
use rules::content::kinds::action::ActionKind;
use rules::content::kinds::shop::Offer;
use rules::gear::ToolPick;
use rules::ids::Table;
use rules::mods::{Modifier, Target};
use rules::settings::SettingCmd;
use rules::state::{Activity, Instance, Rarity};
use rules::units::{Band, Coins, Pts, Ql, Worth, Wounds};
use shuyi::core::TurnRules;
use shuyi::core::timer::Countdown;
use shuyi::prelude::Rect;
use shuyi::ui::frame::{Hit, PxRect};

use crate::H;

/// The pictures of `scripts/gallery.sh`: a name, the tools' channels that show
/// it, and how long to wait.
pub fn gallery() -> Vec<[&'static str; 3]> {
    let script = include_str!("../../../../scripts/gallery.sh");
    let list = script.split_once("\nshots='").map(|(_, rest)| rest);
    let list = list.and_then(|rest| rest.split_once('\''));
    let list = list.map_or("", |(list, _)| list).lines();
    let shot = |line: &'static str| line.split('|').collect::<Vec<_>>().try_into().ok();
    list.filter_map(shot).collect()
}

/// What the next frame of `h` lays.
fn frame(h: &mut H) -> Vec<Laid> {
    laid::watch();
    h.steps(1);
    laid::taken()
}

/// The rows of the recipe list on the screen, or the trays of the bank: the hint says
/// the whole name of the one under the pointer.
fn rows(h: &H) -> Vec<PxRect> {
    let shell = h.screen::<Shell>();
    let bank = shell.is_some_and(|shell| matches!(shell.view().page, PageView::Bank(_)));
    let hits = h.game().buffer().hits().iter();
    let rows =
        hits.filter(|hit| hit.widget == widget::RECIPE || bank && hit.widget == widget::SLOT);
    rows.map(|hit| hit.rect).collect()
}

/// Whether `inner` lies whole in `outer`.
fn holds(outer: PxRect, inner: PxRect) -> bool {
    outer.x <= inner.x
        && outer.y <= inner.y
        && inner.x + inner.w <= outer.x + outer.w
        && inner.y + inner.h <= outer.y + outer.h
}

/// Whether `a` and `b` share more than a hair.
fn meet(a: PxRect, b: PxRect) -> bool {
    a.intersect(&b).is_some_and(|both| both.w > 1 && both.h > 1)
}

/// What is laid, in words.
fn words(one: &Laid) -> String {
    let what = match &one.what {
        What::Words(text) => format!("{text:?}"),
        What::Mark => "a coin".to_owned(),
        other => format!("{other:?}").to_lowercase(),
    };
    let r = one.rect;
    format!("{what} at {},{} ({} by {})", r.x, r.y, r.w, r.h)
}

/// Whether `text` has a sum of coins as `3c`, `20s` or `1g`, which are pictures wherever
/// the player sees them. Seconds alone, after minutes or before `ago` are a time; a dear
/// price ([`lengthen`]) has gold and copper too.
fn coins_in_letters(text: &str) -> bool {
    let part = |c: char| c.is_whitespace() || "+-()/,:·~?!".contains(c);
    let words: Vec<&str> = text.split(part).filter(|word| !word.is_empty()).collect();
    let count = |word: &str, unit| {
        let n = word.strip_suffix(unit);
        n.is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
    };
    (0..words.len()).any(|at| {
        let after = at > 0 && count(words[at - 1], 'm');
        let time = words.len() == 1 || after || words.get(at + 1) == Some(&"ago");
        let word = words[at];
        count(word, 'c') || count(word, 'g') || count(word, 's') && !time
    })
}

/// What is wrong in the frame `all`, a line each, `lists` being its [`rows`]. With `names` that long, what
/// is cut short with an ellipsis is as it should be.
fn wrong(all: &[Laid], lists: &[PxRect], long: bool) -> Vec<String> {
    let screen = Rect::new(0, 0, 1280, 720);
    // What is still seen: a window clears what is under it.
    let mut seen: Vec<&Laid> = Vec::new();
    for one in all {
        if one.what == What::Cleared {
            seen.retain(|under| !meet(under.rect, one.rect));
        } else {
            seen.push(one);
        }
    }
    let mut out = Vec::new();
    for (n, one) in seen.iter().enumerate() {
        match &one.what {
            What::LeftOut(rows) if !long => {
                out.push(format!(
                    "{} hides {rows} lines and says nothing",
                    words(one)
                ));
                continue;
            }
            What::Gone(text) if !long => {
                out.push(format!("{text:?} has no room and is left out"));
                continue;
            }
            What::Words(text) if coins_in_letters(text) => {
                out.push(format!("{text:?} says coins in letters"));
            }
            What::Words(_) | What::Mark => {}
            What::Button => {
                // Sewn round the patch it lies on, with nothing of its own between.
                let (x, y) = (one.rect.x + one.rect.w / 2, one.rect.y + one.rect.h / 2);
                let panel = |b: &&Laid| b.what == What::Panel && b.rect.contains(x, y);
                let from = seen[..n].iter().rposition(panel).unwrap_or(0);
                let mut seams = seen[from..n].iter().filter(|b| b.what == What::Seam);
                if seams.any(|b| b.over == one.over && meet(b.rect, one.rect)) {
                    out.push(format!("{} lies across a seam", words(one)));
                }
                continue;
            }
            _ => continue,
        }
        let said = words(one);
        if !holds(screen, one.rect) {
            out.push(format!("{said} leaves the screen"));
        }
        // The innermost box laid under its middle.
        let (x, y) = (one.rect.x + one.rect.w / 2, one.rect.y + one.rect.h / 2);
        let under = seen[..n].iter().enumerate();
        let under = under.filter(|(_, b)| b.over == one.over && b.rect.contains(x, y));
        let boxes = under.filter(|(_, b)| matches!(b.what, What::Button | What::Panel));
        let own = boxes.min_by_key(|(at, b)| (b.rect.w * b.rect.h, std::cmp::Reverse(*at)));
        // Letters at the very edge of their row touch those of the row next to it. A menu
        // or a window over the list has rows of its own.
        let row = lists.iter().find(|row| row.contains(x, y));
        let window = |b: &Laid| b.what == What::Cleared && b.rect.contains(x, y);
        let on_row = |row: &&PxRect| own.is_none_or(|(_, own)| holds(own.rect, **row));
        if let Some(row) = row.filter(|row| on_row(row) && !all.iter().any(window)) {
            let (top, foot) = (one.rect.y, one.rect.y + one.rect.h);
            if top <= row.y || foot >= row.y + row.h {
                let row = format!("{},{} ({} by {})", row.x, row.y, row.w, row.h);
                out.push(format!("{said} touches the edge of its row at {row}"));
            }
        }
        if let Some((_, own)) = own {
            if !holds(own.rect, one.rect) {
                out.push(format!("{said} leaves its {}", words(own)));
            }
            let cut = matches!(&one.what, What::Words(text) if text.ends_with('…'));
            // Only a name longer than any there is may be cut, and one in a list
            // whose row says it whole under the pointer.
            let told = lists.iter().any(|row| holds(*row, one.rect));
            if cut && !long && !told {
                out.push(format!("{said} is cut on its {}", words(own)));
            }
        }
        for (m, other) in seen.iter().enumerate() {
            if other.over != one.over || !meet(other.rect, one.rect) {
                continue;
            }
            let bad = match &other.what {
                // An outline is the same letters, a hair apart.
                What::Words(text) if m > n => {
                    let shift = (other.rect.x - one.rect.x, other.rect.y - one.rect.y);
                    let same = one.what == What::Words(text.clone());
                    !(same && shift.0.abs() < 6 && shift.1.abs() < 6)
                }
                What::Mark | What::Button | What::Panel => m > n,
                // On a plate of its own it may hang over the edge.
                What::Seam => m < n && own.is_none_or(|(at, _)| at < m),
                // On a plate of its own it may stand over a picture's edge.
                What::Picture => {
                    let plated = own.is_some_and(|(at, own)| at > m && holds(own.rect, one.rect));
                    !holds(other.rect, one.rect) && !plated
                }
                _ => false,
            };
            if bad {
                out.push(format!("{} covers {said}", words(other)));
            }
        }
    }
    out
}

/// The world of `h`.
fn sim(h: &mut H) -> Option<&mut rules::Sim> {
    let shell = h.screen_mut::<Shell>()?;
    Some(&mut shell.session_mut().sim)
}

/// Gives every kind of thing the longest name of its kind, everything sold a
/// price of silver and copper, longer than any it has, and the player a purse of gold too.
fn lengthen(h: &mut H) {
    let dear = Worth(98_76_54);
    let Some(sim) = sim(h) else { return };
    let mut content = (*sim.content).clone();
    // `item.oak_log`, and not `item.oak_log.about`.
    let kind = |key: &str| {
        let (kind, id) = key.split_once('.')?;
        (!id.contains('.')).then(|| kind.to_owned())
    };
    let mut longest: BTreeMap<String, String> = BTreeMap::new();
    for (key, name) in &content.text {
        let Some(kind) = kind(key) else { continue };
        let own = longest.entry(kind).or_default();
        if name.chars().count() > own.chars().count() {
            own.clone_from(name);
        }
    }
    for (key, name) in &mut content.text {
        if let Some(own) = kind(key).and_then(|kind| longest.get(&kind)) {
            name.clone_from(own);
        }
    }
    let shops = content.shops.iter().map(|(id, shop)| {
        let mut shop = shop.clone();
        // What comes so many at a time costs a few copper, by what a pack is.
        let one = |o: &&mut Offer| o.price.0 > 0 && o.pack == 1;
        for offer in shop.offers.iter_mut().filter(one) {
            offer.price = dear;
        }
        (content.shops.names.name(id).to_owned(), shop)
    });
    let shops = Table::new(shops.collect::<Vec<_>>());
    let species = content.species.iter().map(|(id, animal)| {
        let mut animal = animal.clone();
        animal.price = (dear, dear);
        (content.species.names.name(id).to_owned(), animal)
    });
    let species = Table::new(species.collect::<Vec<_>>());
    let items = content.items.iter().map(|(id, item)| {
        let mut item = item.clone();
        item.value = dear;
        (content.items.names.name(id).to_owned(), item)
    });
    let items = Table::new(items.collect::<Vec<_>>());
    (content.shops, content.species, content.items) = (shops, species, items);
    sim.content = std::sync::Arc::new(content);
    sim.world.coins = Coins(987_654_321);
}

/// What is wrong where, each line with the places it was seen at.
#[derive(Default)]
struct Found(BTreeMap<String, BTreeSet<String>>);

impl Found {
    /// Looks at the next frame of `h`, shown at `place`.
    fn look(&mut self, h: &mut H, place: &str, long: bool) {
        let all = frame(h);
        for line in wrong(&all, &rows(h), long) {
            self.0.entry(line).or_default().insert(place.to_owned());
        }
    }

    /// Fails with all that was found.
    fn none(self) {
        let line = |(line, places): (String, BTreeSet<String>)| {
            let some: Vec<String> = places.iter().take(3).cloned().collect();
            format!("{line} [{} places: {}]", places.len(), some.join(", "))
        };
        let all: Vec<String> = self.0.into_iter().map(line).collect();
        assert!(all.is_empty(), "{} faults:\n{}", all.len(), all.join("\n"));
    }
}

/// As [`check`], with the names there are alone: for what was picked as the longest.
pub fn check_as_it_is(h: &mut H, place: &str) {
    let mut found = Found::default();
    found.look(h, place, false);
    found.none();
}

/// Fails if anything in the next frame of `h` leaves its box or covers its
/// neighbor, as it is and with the longest names.
pub fn check(h: &mut H, place: &str) {
    let mut found = Found::default();
    found.look(h, place, false);
    lengthen(h);
    h.steps(1);
    found.look(h, place, true);
    found.none();
}

/// Whether all is asked for, with the time each picture waits, as
/// `TARROWBY_GALLERY=all` asks of the gallery's other test too.
fn whole() -> bool {
    std::env::var("TARROWBY_GALLERY").is_ok_and(|v| v == "all")
}

/// Every third picture of the gallery from the `part`th on.
fn part_of_the_gallery(part: usize) {
    let shots = gallery();
    assert!(shots.len() > 200, "{}", shots.len());
    let mut found = Found::default();
    for [name, channels, waits] in shots.iter().skip(part).step_by(3) {
        let mut h = if *name == "title" {
            game::game().harness()
        } else {
            crate::gpu::on_page(channels)
        };
        for wait in waits.split(' ') {
            let seconds: f32 = wait.parse().unwrap_or(0.0);
            h.wait(seconds.min(if whole() { 9.0 } else { 0.3 }));
        }
        // The clicks of its channels are played one a frame.
        h.steps(8);
        found.look(&mut h, name, false);
        lengthen(&mut h);
        h.steps(1);
        found.look(&mut h, name, true);
    }
    found.none();
}

#[test]
fn nothing_leaves_its_box_in_the_first_third_of_the_gallery() {
    part_of_the_gallery(0);
}

#[test]
fn nothing_leaves_its_box_in_the_second_third_of_the_gallery() {
    part_of_the_gallery(1);
}

#[test]
fn nothing_leaves_its_box_in_the_last_third_of_the_gallery() {
    part_of_the_gallery(2);
}

/// A notice doesn't lie on the name of what the pointer is over in the yard, however
/// long the two are: the name keeps beside it.
#[test]
fn a_notice_keeps_off_the_name_of_a_thing_in_the_yard() {
    let shots = gallery();
    for name in ["homestead-rare", "ware-yard-bare"] {
        let shot = shots.iter().find(|shot| shot[0] == name).unwrap();
        let mut h = crate::gpu::on_page(shot[1]);
        h.wait(9.0);
        check(&mut h, name);
    }
}

/// The picture of the gallery each kind of window is seen in. A new kind has none
/// until it is added there and here.
const fn picture_of(body: &ModalBody) -> &'static str {
    match body {
        ModalBody::CatchingUp(_) => "catching-up",
        ModalBody::Away(_) => "away-report",
        ModalBody::Confirm(_) => "confirm",
        ModalBody::Quantity(_) => "quantity",
        ModalBody::StorageFull(_) => "storage-full",
        ModalBody::Find(_) => "find-masterwork",
        ModalBody::Uses(_) => "rare-uses",
        ModalBody::Allow(_) => "need-list",
        ModalBody::AutoSell(_) => "auto-sell",
        ModalBody::Won(_) => "beasts-won",
        ModalBody::Pet(_) => "pet-card",
    }
}

/// Every kind of window comes up in its picture, with all the time it takes, and
/// nothing leaves its box there: the gallery's own tests wait less.
#[test]
fn nothing_leaves_its_box_in_any_kind_of_window() {
    let shots = gallery();
    let kinds = [
        "catching-up",
        "away-report",
        "confirm",
        "quantity",
        "storage-full",
        "find-masterwork",
        "rare-uses",
        "need-list",
        "beasts-won",
        "pet-card",
    ];
    let mut found = Found::default();
    for name in kinds {
        let shot = shots.iter().find(|[own, ..]| *own == name);
        let Some([_, channels, waits]) = shot else {
            panic!("no picture {name}")
        };
        let mut h = crate::gpu::on_page(channels);
        let private = sim(&mut h).is_some_and(|sim| !sim.content.crops.is_empty());
        for wait in waits.split(' ') {
            h.wait(wait.parse().unwrap_or(0.0));
        }
        let shown = h.screen::<Shell>().and_then(|s| s.view().modal.as_ref());
        let kind = shown.map(|modal| picture_of(&modal.body));
        assert!(kind == Some(name) || !private, "{name} shows {kind:?}");
        found.look(&mut h, name, false);
        lengthen(&mut h);
        h.steps(1);
        found.look(&mut h, name, true);
    }
    found.none();
}

/// What each kind of fault looks like: the check itself is checked.
#[test]
fn a_covered_line_and_a_word_left_out_are_faults() {
    let laid = |what, (x, y, w, h)| Laid {
        what,
        rect: PxRect::new(x, y, w, h),
        over: false,
    };
    let words = || laid(What::Words("Oak log".to_owned()), (100, 100, 60, 16));
    let panel = |at| laid(What::Panel, at);
    let around = || panel((90, 90, 100, 40));
    assert_eq!(wrong(&[around(), words()], &[], false).len(), 0);
    let covered = wrong(&[around(), words(), panel((120, 90, 80, 40))], &[], false);
    assert_eq!(covered.len(), 1, "{covered:?}");
    let gone = laid(What::Gone("Oak log".to_owned()), (0, 0, 0, 0));
    assert_eq!(wrong(&[around(), gone.clone()], &[], false).len(), 1);
    assert_eq!(wrong(&[around(), gone], &[], true).len(), 0);
    for bad in ["Coins: +3c", "Pays 2s-5s", "1g 20s 5c", "Sell it for 12s?"] {
        let bad = laid(What::Words(bad.to_owned()), (100, 100, 60, 16));
        assert_eq!(wrong(&[around(), bad], &[], true).len(), 1);
    }
    for good in [
        "59.0s",
        "3m 20s",
        "12s ago",
        "0s",
        "Coins: +3\u{E0C3}",
        "4kg",
        "Oak logs",
    ] {
        assert!(!coins_in_letters(good), "{good}");
    }
}

/// A tab with recipes to find says so under its list, however many of them are
/// known, up to where the list has filters.
#[test]
fn what_is_to_find_has_its_line_under_every_length_of_list() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = crate::in_the_world();
    h.show_debug("cheat_skill_50");
    h.show_debug("click_sidebar_cooking");
    h.steps(1);
    crate::click_hit(&mut h, widget::TAB, 2);
    let recipes = |h: &H| match h.screen::<Shell>().map(|s| s.view().page.clone()) {
        Some(game::view::PageView::Workbench(bench)) => bench.recipes.len(),
        _ => 0,
    };
    let hidden = |h: &mut H| {
        let content = sim(h)?.content.clone();
        let all = content.kitchen.hidden.iter().copied();
        let own = |id: &rules::ActionId| {
            let tab = &content.actions.get(*id).tab;
            tab.as_deref() == Some("beverages")
        };
        Some(all.filter(own).collect::<Vec<_>>())
    };
    let hidden = hidden(&mut h).unwrap_or_default();
    if hidden.is_empty() {
        return;
    }
    let mut found = Found::default();
    let mut lengths = BTreeSet::new();
    for n in 0..14 {
        if let Some(sim) = sim(&mut h) {
            sim.world.kitchen.learned = hidden.iter().copied().take(n).collect();
        }
        h.steps(2);
        lengths.insert(recipes(&h));
        found.look(&mut h, &format!("{n} known"), false);
        let line = (widget::BUTTON, game::pages::workbench::item::TO_FIND);
        let mut hits = h.game().buffer().hits().iter();
        assert!(hits.any(|hit| (hit.widget, hit.item) == line), "{n} known");
    }
    assert!((9..=12).all(|n| lengths.contains(&n)), "{lengths:?}");
    found.none();
}

/// Every list of what may be used, scrolled from end to end, with the names there are,
/// a long count and a long quality: beside "Only this" and the switch no name is cut. A
/// click on "Only this" leaves that one on, and a second one changes nothing.
#[test]
fn every_list_of_what_may_be_used_has_room_for_only_this() {
    let mut h = crate::in_the_world();
    let world = sim(&mut h).unwrap();
    let content = world.content.clone();
    world.world.bank.slots = 10_000;
    let hidden = content.kitchen.hidden.iter().copied();
    world.world.kitchen.learned.extend(hidden);
    let stacks = content.items.iter().filter(|(_, def)| def.stack);
    for (item, _) in stacks {
        let bank = &mut world.world.bank;
        bank.put(item, Rarity::Common, 888_800, Ql(88 * Ql::SCALE + 8_800));
    }
    let actions = content.actions.iter().map(|(id, _)| Taker::Action(id));
    let takers: Vec<Taker> = actions.chain([Taker::Trough, Taker::Bow]).collect();
    let mut found = Found::default();
    let mut lists = 0;
    for &tag in content.items_with_tag.keys() {
        let by = takers.iter().find(|by| by.takes(&content, tag));
        let Some(&by) = by.filter(|_| allow::fits(&content, tag).len() > 1) else {
            continue;
        };
        lists += 1;
        let name = content.tags.name(tag);
        let shell = h.screen_mut::<Shell>().unwrap();
        shell.ui_mut().open(ModalOpen::Allow(by, tag));
        for first in (0..allow::fits(&content, tag).len()).step_by(7) {
            let shell = h.screen_mut::<Shell>().unwrap();
            shell.ui_mut().modal_scroll = first.try_into().unwrap();
            h.steps(2);
            found.look(&mut h, name, false);
        }
        let hits = h.game().buffer().hits().iter();
        let only = |hit: &&Hit| {
            hit.widget == widget::MODAL && (modal::ONLY..modal::ONLY + 900).contains(&hit.item)
        };
        let on = hits.filter(only).map(|hit| hit.rect).next_back().unwrap();
        let on = (on.x + on.w / 2, on.y + on.h / 2);
        // A press on the spot of the last, in a window just opened, is no click yet.
        h.wait(0.6);
        // Not where the last one was: the pointer has to come here.
        h.point(on.0 - 1, on.1);
        h.point(on.0, on.1);
        h.steps(1);
        let hint = h.screen::<Shell>().unwrap().view().hint.clone();
        assert!(hint.contains("only this"), "{name}: {hint:?}");
        found.look(&mut h, name, false);
        for _ in 0..2 {
            h.click(on.0, on.1);
            h.steps(1);
            let world = sim(&mut h).unwrap();
            let rule = allow::rule(&content, &world.world, by, tag);
            let fits = allow::fits(&content, tag).iter();
            assert_eq!(fits.filter(|i| rule.may(**i)).count(), 1, "{name}");
        }
    }
    assert!(lists > 0);
    found.none();
}

/// The window that chooses the forge's fuel, scrolled from end to end, with every fuel
/// held, a long count and a long quality, and with none; and the line that opens it, on
/// the sheet of each recipe of the forge, with logs, with another fuel only and with
/// nothing that burns.
#[test]
fn the_forge_has_room_for_its_fuel() {
    let mut h = crate::in_the_world();
    let world = sim(&mut h).unwrap();
    let content = world.content.clone();
    world.world.bank.slots = 10_000;
    world.world.skills.fill(Pts::points(60));
    let forge = content.projects.find("forge").unwrap().0;
    let fuels = content.items.iter().map(|(item, _)| item);
    let burns = |item: &rules::ItemId| rules::fires::fuel(&content, *item).is_some();
    let fuels: Vec<_> = fuels.filter(burns).collect();
    let log = rules::fires::basic(&content).unwrap();
    let logs = allow::fits(&content, log).to_vec();
    let recipes = content.actions.iter().filter(|(_, def)| {
        let needs = rules::fires::needed(&content, &world.world, def);
        needs == Some(forge) && matches!(def.kind, ActionKind::Make)
    });
    let recipes: Vec<_> = recipes.map(|(action, _)| action).collect();
    assert!(
        recipes.len() > 50 || !game::has_private_files(),
        "{}",
        recipes.len()
    );
    let mut found = Found::default();
    for held in ["every fuel", "no log", "no fuel"] {
        let bank = &mut sim(&mut h).unwrap().world.bank;
        bank.stacks.retain(|key, _| !fuels.contains(&key.item));
        for &item in &fuels {
            if held == "every fuel" || held == "no log" && !logs.contains(&item) {
                let ql = Ql(88 * Ql::SCALE + 8_800);
                bank.put(item, Rarity::Common, 888_800, ql);
            }
        }
        h.screen_mut::<Shell>().unwrap().ui_mut().modal = None;
        for &action in &recipes {
            let world = sim(&mut h).unwrap().clone();
            let place = game::pages::source::place_of_work(&world, action).unwrap();
            guide::go_to(h.screen_mut::<Shell>().unwrap().ui_mut(), &world, &place);
            h.steps(1);
            let PageView::Workbench(bench) = &h.screen::<Shell>().unwrap().view().page else {
                panic!("no workbench");
            };
            let detail = bench.detail.as_ref().unwrap();
            let line = detail.fuel.as_ref().unwrap();
            assert_eq!(line.missing, held != "every fuel", "{held}");
            let place = format!("{} with {held}", detail.action);
            found.look(&mut h, &place, false);
        }
        let shell = h.screen_mut::<Shell>().unwrap();
        shell.ui_mut().open(ModalOpen::Fuel(forge));
        for first in (0..=fuels.len()).step_by(7) {
            let shell = h.screen_mut::<Shell>().unwrap();
            shell.ui_mut().modal_scroll = first.try_into().unwrap();
            h.steps(2);
            found.look(&mut h, held, false);
        }
    }
    found.none();
}

/// The windows that pick a material of an entry, scrolled from end to end, with a long
/// count and a long quality, open and closed; and the line that opens each on its sheet,
/// with the material and with none.
#[test]
fn every_entry_of_several_materials_has_room_for_them() {
    let mut h = crate::in_the_world();
    let world = sim(&mut h).unwrap();
    let content = world.content.clone();
    world.world.bank.slots = 10_000;
    let entries = content.actions.iter().filter(|(_, a)| a.one_of.is_some());
    let entries: Vec<_> = entries.map(|(action, _)| action).collect();
    assert!(entries.len() > 1, "{entries:?}");
    let mut found = Found::default();
    for (level, held) in [(1, true), (100, true), (100, false)] {
        let world = sim(&mut h).unwrap();
        world.world.skills.fill(Pts::points(level));
        for &action in &entries {
            let item = one_of::material(&content, action).unwrap();
            let bank = &mut world.world.bank;
            bank.stacks.retain(|key, _| key.item != item);
            if held {
                bank.put(item, Rarity::Common, 888_800, Ql(88 * Ql::SCALE + 8_800));
            }
        }
        for (n, &action) in entries.iter().enumerate() {
            let world = sim(&mut h).unwrap().clone();
            let place = game::pages::source::place_of_work(&world, action).unwrap();
            let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
            ui.modal = None;
            guide::go_to(ui, &world, &place);
            h.steps(1);
            let at = format!("{} at {level}, held: {held}", place.action);
            found.look(&mut h, &at, false);
            let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
            ui.open(ModalOpen::OneOf(action));
            ui.modal_scroll = n.try_into().unwrap();
            h.steps(2);
            found.look(&mut h, &at, false);
        }
    }
    found.none();
}

/// Letters are drawn by the kit alone, which says where it lays them: a painter
/// that drew its own would not be looked at here.
#[test]
fn letters_are_drawn_by_the_kit_alone() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut folders = vec![src];
    let mut others = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if !path.ends_with("skin/kit.rs")
                // The game's name, drawn over the one the kit laid; and the
                // letters that stand for icons where there are no pictures.
                && !path.ends_with("skin/glyph/title.rs")
                && !path.ends_with("skin/glyph/mod.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                let draws = ["add_text(", "add_text_in(", "print_fg(", ".print("];
                if draws.iter().any(|draw| text.contains(draw)) {
                    others.push(name);
                }
            }
        }
    }
    assert!(others.is_empty(), "{others:?}");
}

/// What a page is not looked at by clicking: the shell round it, and what takes
/// the player elsewhere.
const ROUND_IT: [shuyi::ui::frame::WidgetKey; 6] = [
    widget::SIDEBAR,
    widget::HEADER,
    widget::TAB,
    widget::SCROLL,
    widget::TOAST,
    widget::GUIDE,
];

/// The most things clicked on one tab, and the most screens of its list; four
/// times as many if all is asked for ([`whole`]).
const PICKS: usize = 14;
const SCREENS: u32 = 2;

/// The worlds every page is looked at in: one that has everything, the same with
/// the longest names, and the same with nothing left in the bank, where each page
/// has the most to say of what lacks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum World {
    Rich,
    Long,
    Bare,
}

/// The game in `world`.
fn rich(world: World) -> H {
    let mut h = crate::in_the_world();
    let all = [
        cheats::SKILL_50,
        cheats::HOARD,
        cheats::GOODS,
        cheats::RARES,
        cheats::GEAR,
        cheats::WORN,
        cheats::WARES,
        cheats::FARM,
        cheats::GROVE,
        cheats::VEINS,
        cheats::TREASURE,
        cheats::CLOTH,
        cheats::DRAUGHTS,
        cheats::FIND_ALL,
        cheats::HOMESTEAD_TOP,
        cheats::HOMESTEAD_RARE,
        cheats::ROADS_ALL,
        cheats::RANCH_FULL,
        cheats::PETS_ALL,
        cheats::HUNTER,
        cheats::CAMP_CHESTS,
    ];
    h.show_debug(&all.join(","));
    h.steps(2);
    if let Some(sim) = sim(&mut h) {
        sim.world.skills.fill(Pts::points(99));
        sim.world.coins = Coins(987_654_321);
    }
    if world == World::Long {
        lengthen(&mut h);
    }
    if world == World::Bare {
        h.show_debug(cheats::FARM_SHORT);
        h.steps(2);
        if let Some(sim) = sim(&mut h) {
            sim.world.bank.stacks.clear();
            sim.world.coins = Coins(330);
        }
    }
    // A notice that slides in is past the screen's edge on its way.
    if let Some(shell) = h.screen_mut::<Shell>() {
        shell.ui_mut().still = true;
    }
    // The news of all that is over.
    h.wait(12.0);
    h
}

/// The game in a world that has everything.
pub fn everything() -> H {
    rich(World::Rich)
}

/// The same with the bank empty and little money: much of it is off.
pub fn used_up() -> H {
    rich(World::Bare)
}

/// Looks at every page and tab, at each thing on
/// it picked, and at its list scrolled down, in `world`.
fn every_page(world: World) {
    let long = world == World::Long;
    let mut h = rich(world);
    // On the public files alone there is little to look at.
    let private = sim(&mut h).is_some_and(|sim| !sim.content.crops.is_empty());
    let rows = |h: &H| {
        let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
        let rows = shell.view().sidebar.rows.iter();
        rows.map(|r| (r.id.clone(), r.kind)).collect::<Vec<_>>()
    };
    let page_of = |h: &H| h.screen::<Shell>().map(|s| s.view().header.page.clone());
    let mut found = Found::default();
    let mut seen = 0;
    let times = if whole() { 4 } else { 1 };
    for (row, (id, kind)) in rows(&h).into_iter().enumerate() {
        if kind == RowKind::Group {
            continue;
        }
        let row = u32::try_from(row).unwrap_or(u32::MAX);
        for tab in 0..12 {
            let open = |h: &mut H| {
                crate::click_hit(h, widget::SIDEBAR, row);
                let there = crate::hit_px(h, widget::TAB, tab);
                if let Some((x, y)) = there {
                    h.click(x, y);
                }
                there.is_some()
            };
            if !open(&mut h) && tab > 0 {
                break;
            }
            let page = page_of(&h);
            found.look(&mut h, &format!("{id} {tab}"), long);
            let mut clicked = BTreeSet::new();
            while clicked.len() < PICKS * times {
                let hits = h.game().buffer().hits();
                // Where a book leads, `links` looks at.
                let book = |hit: &Hit| hit.widget == widget::ALMANAC && id != "almanac";
                let new = |hit: &&Hit| {
                    !ROUND_IT.contains(&hit.widget)
                        && !book(hit)
                        && !clicked.contains(&(hit.widget.0, hit.item))
                };
                let Some(hit) = hits.iter().find(new).copied() else {
                    break;
                };
                clicked.insert((hit.widget.0, hit.item));
                let (x, y) = (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2);
                h.click(x, y);
                seen += 1;
                let place = format!("{id} {tab}, a click on {}:{}", hit.widget.0, hit.item);
                found.look(&mut h, &place, long);
                assert_eq!(h.screens(), ["title", "shell"], "{place}");
                // Out of a window, and back from another page.
                if let Some((x, y)) = crate::hit_px(&h, widget::MODAL, modal::CLOSE) {
                    h.click(x, y);
                } else if crate::hit_px(&h, widget::MODAL, modal::OUTSIDE).is_some() {
                    h.click(2, 2);
                }
                if page_of(&h) != page {
                    open(&mut h);
                }
            }
            open(&mut h);
            for screen in 1..=SCREENS * u32::try_from(times).unwrap_or(1) {
                h.point(500, 500);
                h.wheel(-9);
                found.look(&mut h, &format!("{id} {tab}, {screen} down"), long);
            }
        }
    }
    assert!(seen > 300 || !private, "{seen}");
    if !game::has_private_files() {
        // The public files' boar leaves more than its line has room for.
        found
            .0
            .retain(|line, _| !line.starts_with("\"Drops bone, boar meat"));
    }
    found.none();
}

#[test]
fn nothing_leaves_its_box_on_any_page_whatever_is_picked() {
    every_page(World::Rich);
}

#[test]
fn what_lacks_is_said_within_its_box_on_every_page() {
    every_page(World::Bare);
}

#[test]
fn the_longest_names_and_the_dearest_prices_stay_in_their_boxes() {
    every_page(World::Long);
}

/// Every place of the pages and their painters where a list may end early says
/// why nothing is lost by it, in a comment `cut:` on it or over it: it scrolls,
/// it says how many more there are, a click brings the next, or a test fails if
/// some are left out. A list that silently leaves rows out is a thing the player
/// can't get at.
#[test]
fn no_list_ends_early_without_a_word() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    let mut folders: Vec<_> = ["pages", "view", "skin/glyph", "shell"]
        .map(|f| src.join(f))
        .into();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    // The tools' own, and what draws a figure, not a list.
    let apart = [
        "specimen.rs",
        "cheats.rs",
        "work.rs",
        "gather.rs",
        "wheel.rs",
    ];
    let (mut silent, mut told) = (Vec::new(), 0);
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if apart.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap_or("");
        let lines: Vec<&str> = code.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            let own = line.trim();
            let cuts = [".take(", ".truncate(", "break;"];
            let own = own.replace(".take()", "");
            if own.starts_with("//") || !cuts.iter().any(|cut| own.contains(cut)) {
                continue;
            }
            if lines[n.saturating_sub(4)..=n]
                .iter()
                .any(|l| l.contains("// cut:"))
            {
                told += 1;
            } else {
                silent.push(format!("{name}:{}: {own}", n + 1));
            }
        }
    }
    assert!(told > 20, "{told}");
    assert!(silent.is_empty(), "{}", silent.join("\n"));
}

/// The trap slot says whole for which fights its trap is, in each of its settings, on
/// Places and on Great beasts, and the log what each kind did to a creature.
#[test]
fn what_a_trap_is_set_for_is_said_whole() {
    use rules::combat::threat::Threat;
    let mut h = crate::in_the_world();
    if sim(&mut h).is_none_or(|sim| sim.content.items.find("jaw_trap_iron").is_none()) {
        return;
    }
    h.show_debug("cheat_traps,cheat_skill_50,click_sidebar_combat__button_24__modal_6");
    h.steps(8);
    let mut found = Found::default();
    for tab in ["places", "beasts"] {
        for from in [Threat::Easy, Threat::Fair, Threat::Hard, Threat::Deadly] {
            let sim = sim(&mut h).unwrap();
            assert!(sim.world.hunt.traps.item.is_some());
            sim.world.hunt.traps.from = from;
            h.steps(1);
            found.look(&mut h, &format!("{tab} {from:?}"), false);
        }
        h.show_debug("click_tab_1");
        h.steps(3);
    }
    found.none();
}

/// Combat says the name of any weapon held whole.
#[test]
fn the_name_of_each_weapon_is_whole_on_combat() {
    let mut h = crate::in_the_world();
    h.show_debug("click_sidebar_combat");
    h.steps(8);
    let content = sim(&mut h).unwrap().content.clone();
    let mut found = Found::default();
    for (item, def) in content.items.iter() {
        let equip = def.equip.as_ref();
        let Some(equip) = equip.filter(|e| e.weapon.is_some()) else {
            continue;
        };
        let world = &mut sim(&mut h).unwrap().world;
        let id = world.new_instance();
        let held = Instance::new(item, Ql(88 * Ql::SCALE + 8_800));
        world.bank.instances.insert(id, held);
        world.equipped.insert(equip.slot, id);
        h.steps(1);
        found.look(&mut h, &def.id, false);
    }
    found.none();
}

/// The menus of a list's kinds of ingredient and of its metals are as tall as eleven
/// of them and the row for all have room under it.
#[test]
fn the_menu_of_kinds_has_room_for_all_there_are() {
    let mut h = crate::in_the_world();
    let Some(sim) = sim(&mut h) else {
        panic!("no world");
    };
    for (_, page) in sim.content.pages.iter() {
        for (_, actions) in game::pages::tabs(sim, page) {
            let kinds = game::pages::bench_list::kinds(&sim.content, &actions);
            let metals = game::pages::bench_list::metals(&sim.content, &actions);
            assert!(kinds.len() <= 11, "{}: {}", page.id, kinds.len());
            assert!(metals.len() <= 11, "{}: {}", page.id, metals.len());
        }
    }
}

/// The longest names a tool has are those of the smith's longest metal: each is
/// whole on the sheet of every recipe its kind is for, and in every step of an
/// upgrade (ticket 0665).
#[test]
fn a_tool_of_the_longest_name_is_whole_wherever_it_is_used() {
    const LONGEST: &str = "black_bronze";
    let mut h = rich(World::Rich);
    let mut places = Vec::new();
    if let Some(sim) = sim(&mut h) {
        let content = sim.content.clone();
        for (item, def) in content.items.iter() {
            let Some(tool) = def.tool.as_ref().filter(|_| def.id.ends_with(LONGEST)) else {
                continue;
            };
            sim.world.grant(&content, item, 1, Ql(90 * Ql::SCALE));
            let pick = SettingCmd::Tool {
                kind: tool.kind,
                skill: None,
                pick: Some(ToolPick::Item(item)),
            };
            sim.apply(&Command::Setting(pick)).unwrap();
        }
        for (_, page) in content.pages.iter() {
            for (tab, (_, actions)) in (0u8..).zip(tabs(sim, page)) {
                places.extend(actions.into_iter().filter_map(|action| {
                    let def = content.actions.get(action);
                    let used = def.tool.is_some() && def.kind == ActionKind::Make;
                    (used || def.kind == ActionKind::Improve).then(|| Place {
                        page: page.id.clone(),
                        tab,
                        action: def.id.clone(),
                    })
                }));
            }
        }
    }
    let (mut seen, mut cut) = (0, BTreeSet::new());
    for place in &places {
        let world = h.screen::<Shell>().map(|s| s.session().sim.clone());
        if let (Some(sim), Some(shell)) = (world, h.screen_mut::<Shell>()) {
            guide::go_to(shell.ui_mut(), &sim, place);
        }
        let all = frame(&mut h);
        let hits = h.game().buffer().hits();
        let rows = hits.iter().filter(|hit| hit.widget == widget::RECIPE);
        let rows: Vec<PxRect> = rows.map(|hit| hit.rect).collect();
        for one in &all {
            let What::Words(text) = &one.what else {
                continue;
            };
            let listed = rows.iter().any(|row| holds(*row, one.rect));
            if listed || !text.starts_with("Black") {
                continue;
            }
            seen += 1;
            if text.ends_with('…') {
                cut.insert(format!("{}: {}", place.action, words(one)));
            }
        }
    }
    // The Tools page's list, each of its kinds told of, and its window.
    let page = |h: &mut H, item: u32| {
        let rows = h.screen::<Shell>().map(|s| s.view().sidebar.rows.clone());
        let mut rows = (0..).zip(rows.into_iter().flatten());
        let tools = rows.find(|(_, row)| row.id == "tools").map(|(n, _)| n);
        crate::click_hit(h, widget::SIDEBAR, tools.unwrap());
        crate::click_hit(h, widget::RECIPE, item);
    };
    page(&mut h, 0);
    let kinds = h.game().buffer().hits().iter();
    let kinds = kinds.filter(|hit| hit.widget == widget::RECIPE).count();
    for kind in (0..).take(kinds) {
        page(&mut h, kind);
        for window in [false, true] {
            if window {
                let there = h.game().buffer().hits().iter();
                let mut there = there.map(|hit| (hit.widget, hit.item));
                if !there.any(|hit| hit == (widget::BUTTON, 0)) {
                    continue;
                }
                crate::click_hit(&mut h, widget::BUTTON, 0);
            }
            for one in &frame(&mut h) {
                if let What::Words(text) = &one.what
                    && text.starts_with("Black")
                {
                    seen += 1;
                    if text.ends_with('…') {
                        cut.insert(format!("tools {kind}: {}", words(one)));
                    }
                }
            }
            if window {
                crate::click_hit(&mut h, widget::MODAL, modal::CLOSE);
            }
        }
    }
    assert!(seen > 200 || places.len() < 100, "{seen}");
    assert!(cut.is_empty(), "{} are cut: {cut:#?}", cut.len());
}

/// The hint of the tool at a page's head is whole on the hint row, with the
/// longest name, the longest line of a metal, and wear (ticket 0668).
#[test]
fn the_longest_hint_of_a_heads_tool_is_whole() {
    let mut seen = 0;
    for metal in ["black_bronze", "sky_steel"] {
        let mut h = rich(World::Rich);
        let Some(sim) = sim(&mut h) else {
            return;
        };
        let content = sim.content.clone();
        for (item, def) in content.items.iter() {
            if def.tool.is_some() && def.id.ends_with(metal) {
                sim.world.grant(&content, item, 1, Ql(90 * Ql::SCALE));
                let last = sim.world.bank.instances.values_mut().next_back();
                last.unwrap().ql = Ql(88 * Ql::SCALE + 88);
            }
        }
        h.steps(1);
        let rows = h.screen::<Shell>().map(|s| s.view().sidebar.rows.clone());
        for (row, what) in (0..).zip(rows.into_iter().flatten()) {
            if what.kind == RowKind::Group {
                continue;
            }
            crate::click_hit(&mut h, widget::SIDEBAR, row);
            let head = h
                .screen::<Shell>()
                .and_then(|s| s.view().header.tool.clone());
            let at = head.and_then(|tool| crate::hit_px(&h, widget::NEED, tool.need.hit));
            let Some((x, y)) = at else {
                continue;
            };
            h.point(x, y);
            h.steps(2);
            let hint = h.screen::<Shell>().map(|s| s.view().hint.clone());
            let hint = hint.unwrap_or_default();
            let all = frame(&mut h);
            let own = |one: &&Laid| one.what == What::Words(hint.clone());
            let drawn = all.iter().find(own);
            let drawn = drawn.unwrap_or_else(|| panic!("no hint {hint:?}"));
            assert!(
                holds(Rect::new(0, 0, 1280, 720), drawn.rect),
                "{}",
                words(drawn)
            );
            seen += u32::from(hint.contains("Click to pick"));
        }
    }
    assert!(seen > 3, "{seen}");
}

/// The slip under a page's skill names what adds to it in whole: each food and each thing
/// worn or at home, of every rarity, with Rested beside it (ticket 0693).
#[test]
fn what_adds_to_skill_is_named_in_whole() {
    let mut h = crate::in_the_world();
    let content = sim(&mut h).unwrap().content.clone();
    let foods = content.items.iter().filter(|(_, def)| def.food.is_some());
    let foods: Vec<_> = foods.map(|(item, _)| item).collect();
    let gains = |mods: &[Modifier]| mods.iter().any(|m| matches!(m.target, Target::Gain(_)));
    let mut things = content.items.iter().filter(|(_, def)| {
        let worn = def.equip.as_ref().is_some_and(|e| gains(&e.mods));
        worn || def.home.as_ref().is_some_and(|h| gains(&h.mods))
    });
    let (x, y) = crate::hit_px(&h, widget::HEADER, header::SKILL).unwrap();
    h.point(x, y);
    let (mut seen, mut cut) = (0, BTreeSet::new());
    for (n, &item) in foods.iter().enumerate() {
        let thing = things.next();
        for rarity in [Rarity::Rare, Rarity::Supreme, Rarity::Fantastic] {
            if n > 0 && thing.is_none() && rarity != Rarity::Supreme {
                continue;
            }
            let world = &mut sim(&mut h).unwrap().world;
            world.buffs.rested = 1_000_000_000;
            world.body.meal = Some(Meal {
                item,
                ql: Ql::MAX,
                left: Countdown::new(9_999),
                rarity,
            });
            world.equipped.clear();
            if let Some((own, def)) = thing {
                world.bank.stacks.retain(|key, _| key.item == own);
                if let Some(equip) = &def.equip {
                    let id = world.new_instance();
                    let held = Instance {
                        rarity,
                        ..Instance::new(own, Ql::MAX)
                    };
                    world.bank.instances.insert(id, held);
                    world.equipped.insert(equip.slot, id);
                } else {
                    world.bank.put(own, rarity, 1, Ql::MAX);
                }
            }
            h.steps(2);
            let head = h.screen::<Shell>().map(|s| s.view().header.skill.clone());
            let facts = head.flatten().unwrap().more;
            let all = frame(&mut h);
            for fact in facts {
                seen += 1;
                let drawn = |own: &str| all.iter().any(|l| l.what == What::Words(own.to_owned()));
                if !drawn(&fact.label) || !drawn(&fact.value) {
                    cut.insert(fact.label);
                }
            }
        }
    }
    assert!(seen > foods.len() * 3, "{seen}");
    assert!(cut.is_empty(), "{} are cut: {cut:#?}", cut.len());
}

/// What the metal of a tool gives is whole on its sheet in the bank, also where it
/// gives two things, and no line of the sheet lies on another.
#[test]
fn the_bonus_of_a_metal_tool_is_whole_on_its_sheet() {
    let mut h = rich(World::Rich);
    let content = sim(&mut h).unwrap().content.clone();
    let more = game::text::Text::of(h.ctx()).get("combat.drop_sep");
    let (mut seen, mut bad) = (0, BTreeSet::new());
    for (item, def) in content.items.iter() {
        if def.tool.is_none() || rules::gear::metal(&content, item).is_none() {
            continue;
        }
        let sim = sim(&mut h).unwrap();
        sim.world.grant(&content, item, 1, Ql(90 * Ql::SCALE));
        let newest = sim.world.bank.instances.own().keys().next_back();
        let what = rules::Holding::Instance(*newest.unwrap());
        let world = sim.clone();
        let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let words = game::text::Text::over(&ctx, &content.text);
        let shell = h.screen_mut::<Shell>().unwrap();
        game::pages::bank::show(shell.ui_mut(), &world, what, 8, &words);
        h.steps(2);
        let all = frame(&mut h);
        let said = |one: &Laid| matches!(&one.what, What::Words(text) if text.contains(&more) && text.contains('%'));
        seen += usize::from(all.iter().any(said));
        for line in wrong(&all, &rows(&h), false) {
            bad.insert(format!("{}: {line}", def.id));
        }
        let sim = self::sim(&mut h).unwrap();
        if let rules::Holding::Instance(id) = what {
            sim.world.bank.instances.remove(&id);
        }
    }
    assert!(seen > 10 || !game::has_private_files(), "{seen}");
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The sheet of a tray of many alike has room for all it says, whatever the thing: how
/// many, its groups, what one just as good is used in its place and every button. So has
/// the sheet of one group of it (ticket 0722).
#[test]
fn the_sheet_of_many_alike_has_room_for_all_it_says() {
    let mut h = crate::in_the_world();
    h.show_debug(cheats::SPARES);
    h.steps(2);
    // Of rare ones there are never that many.
    let some = sim(&mut h).unwrap();
    for item in some.content.clone().items.names.ids() {
        for ql in [30, 90, 90] {
            let give = CheatCmd::Stock {
                item,
                rarity: Rarity::Rare,
                count: 1,
                ql: Ql(ql * Ql::SCALE),
                best: Ql(ql * Ql::SCALE),
            };
            let _ = some.apply(&Command::Cheat(give));
        }
    }
    h.steps(1);
    let world = sim(&mut h).unwrap().clone();
    let content = world.content.clone();
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let words = game::text::Text::over(&ctx, &content.text);
    let as_good = words.get("use.as_good").replace("{thing}", "");
    let (mut seen, mut spares, mut bad) = (0, 0, BTreeSet::new());
    for (item, def) in content.items.iter().filter(|(_, def)| !def.stack) {
        let common = rules::state::StackKey::common(item);
        let rare = rules::state::StackKey {
            rarity: Rarity::Rare,
            ..common
        };
        for (key, band) in [(common, None), (common, Some(Band(3))), (rare, None)] {
            let what = rules::Holding::Stack(key);
            let shell = h.screen_mut::<Shell>().unwrap();
            game::pages::bank::show(shell.ui_mut(), &world, what, 8, &words);
            shell.ui_mut().room_mut().band = band;
            h.steps(1);
            let all = frame(&mut h);
            let PageView::Bank(view) = &h.screen::<Shell>().unwrap().view().page else {
                panic!("{}: not the bank", def.id);
            };
            let detail = view.detail.as_ref();
            let detail = detail.unwrap_or_else(|| panic!("{}: no sheet", def.id));
            let bands = if key == common { 6 } else { 2 };
            assert_eq!(detail.bands.len(), bands, "{}", def.id);
            seen += 1;
            let said = detail.used.as_ref().map(|used| &used.words);
            spares += usize::from(said.is_some_and(|said| said.starts_with(&as_good)));
            for line in wrong(&all, &rows(&h), false) {
                bad.insert(format!("{} {:?} {band:?}: {line}", def.id, key.rarity));
            }
        }
    }
    assert!(
        (seen > 10 && spares > 10) || !game::has_private_files(),
        "{seen}, {spares}"
    );
    assert!(bad.is_empty(), "{} {bad:#?}", bad.len());
}

/// What a thing does, in two lines over why it can't be made, begins inside the
/// seam round it: a hatchet's metal and its blows, and a table for the home.
#[test]
fn two_lines_of_what_a_thing_does_are_inside_the_seam() {
    let shots = gallery();
    for (name, begins) in [
        ("smithing-tools", "Hard silver: "),
        ("rare-home-make", "At home: "),
    ] {
        let shot = shots.iter().find(|shot| shot[0] == name);
        let mut h = crate::gpu::on_page(shot.unwrap()[1]);
        h.steps(30);
        let all = frame(&mut h);
        let first = |one: &&Laid| matches!(&one.what, What::Words(t) if t.starts_with(begins));
        // This needs the private files' things.
        if !game::has_private_files() {
            return;
        }
        let line = all.iter().find(first).unwrap();
        let around = |b: &&Laid| b.what == What::Panel && b.rect.contains(line.rect.x, line.rect.y);
        let patch = all
            .iter()
            .filter(around)
            .min_by_key(|b| b.rect.w * b.rect.h);
        let under = line.rect.y - patch.unwrap().rect.y;
        assert!(under >= 12, "{name}: {under}");
        assert_eq!(
            wrong(&all, &rows(&h), false),
            Vec::<String>::new(),
            "{name}"
        );
    }
}

/// The strap of a recipe names the one rare thing there is whole, also the longest names
/// (ticket 0775).
#[test]
fn a_strap_has_room_for_the_name_of_its_one_rare_thing() {
    let mut h = crate::in_the_world();
    h.show_debug(cheats::SKILL_50);
    h.steps(2);
    let now = sim(&mut h).unwrap().clone();
    let content = now.content.clone();
    let names = |id: &str| content.text[&format!("item.{id}")].chars().count();
    let mut items: Vec<_> = content.items.iter().collect();
    items.sort_by_key(|(_, def)| std::cmp::Reverse(names(&def.id)));
    let mut found = Found::default();
    let mut seen = 0;
    for (item, def) in items {
        // Of each thing one Masterwork, the longest tier.
        let mut world = now.clone();
        let one = Command::Cheat(CheatCmd::Stock {
            item,
            rarity: Rarity::Supreme,
            count: 1,
            ql: Ql(400_000),
            best: Ql(400_000),
        });
        if world.apply(&one).is_err() {
            continue;
        }
        let place = content.actions.iter().find_map(|(action, work)| {
            let open = work.uses_up(&content, item) && world.unlocked(action);
            open.then(|| rares::place_of(&world, action)).flatten()
        });
        let Some(place) = place else { continue };
        *sim(&mut h).unwrap() = world.clone();
        guide::go_to(h.screen_mut::<Shell>().unwrap().ui_mut(), &world, &place);
        h.steps(2);
        let PageView::Workbench(bench) = &h.screen::<Shell>().unwrap().view().page else {
            continue;
        };
        let strap = bench.detail.as_ref().and_then(|d| d.rare.as_ref());
        let Some(strap) = strap else { continue };
        assert!(
            strap.odds.starts_with("Click to use 1 × "),
            "{}",
            strap.odds
        );
        found.look(&mut h, &def.id, false);
        seen += 1;
        if seen == 40 {
            break;
        }
    }
    assert!(seen == 40 || !game::has_private_files(), "{seen}");
    found.none();
}

/// The two buttons that say whose work a pick is for are whole in the window of
/// every tool, from the page of every skill that uses it (ticket 0669).
#[test]
fn whose_work_a_tool_is_picked_for_is_said_in_whole() {
    let mut h = crate::in_the_world();
    let content = sim(&mut h).unwrap().content.clone();
    let (mut seen, mut cut) = (0, BTreeSet::new());
    for &(kind, skill) in content.tool_work.keys() {
        let open = tool_pick::at_head(sim(&mut h).unwrap(), (kind, skill, 0));
        let shell = h.screen_mut::<Shell>().unwrap();
        shell.ui_mut().open(ModalOpen::Tool(open.unwrap()));
        h.steps(2);
        let all = frame(&mut h);
        let said = all.iter().filter_map(|one| match &one.what {
            What::Words(text) => Some(text),
            _ => None,
        });
        for text in said.filter(|t| t.starts_with("Only for ") || t.starts_with("For all work: ")) {
            seen += 1;
            if text.ends_with('…') {
                cut.insert(text.clone());
            }
        }
    }
    assert!(seen > content.tool_work.len(), "{seen}");
    assert!(cut.is_empty(), "{cut:#?}");
}

/// Each creature's column in a fight, whatever is in hand: what it is weak to, what it
/// resists, its damage and what the weapon does have room, at the longest names too.
#[test]
fn the_facts_of_every_creature_have_room_in_a_fight() {
    let mut found = Found::default();
    for weapon in ["longsword_iron", "sharpened_spear", "club"] {
        let mut h = crate::gpu::on_page("cheat_hunter,click_sidebar_combat__place_1__creature_257");
        h.wait(3.0);
        let own = sim(&mut h).unwrap_or_else(|| panic!("no world"));
        let content = std::sync::Arc::clone(&own.content);
        let Some(item) = content.items.names.get(weapon) else {
            return;
        };
        let id = own.world.new_instance();
        let thing = Instance::new(item, Ql(50 * Ql::SCALE));
        own.world.bank.instances.insert(id, thing);
        let slot = content
            .items
            .get(item)
            .equip
            .as_ref()
            .map(|equip| equip.slot);
        own.world
            .equipped
            .insert(slot.unwrap_or_else(|| panic!("no slot")), id);
        for long in [false, true] {
            if long {
                lengthen(&mut h);
            }
            for (creature, def) in content.creatures.iter() {
                let own = sim(&mut h).unwrap_or_else(|| panic!("no world"));
                let Activity::Fighting(fight) = &mut own.world.activity else {
                    panic!("no fight")
                };
                fight.foe = Some(Foe {
                    creature,
                    prefix: None,
                    wounds: Wounds::ZERO,
                    swing: Countdown::new(600),
                });
                h.steps(1);
                found.look(&mut h, &format!("{}, {weapon}", def.id), long);
            }
        }
    }
    found.none();
}
