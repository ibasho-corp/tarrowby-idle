//! Tools, weapons and armor that are alike, by clicks (ticket 0722): they lie in one tray
//! of the bank with their count, the one in use beside it. A click sells, bundles, locks,
//! wears or upgrades the one meant, and what was picked stays picked as its number
//! changes. Which things sell one by one is the content's to say, so the tests look for
//! some.

use game::pages::bank::{BAND, Do, SlotMark, SlotView};
use game::pages::follow::counted;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::{ModalBody, PageView};
use rules::content::Content;
use rules::content::kinds::item::ItemDef;
use rules::gear::GearCmd;
use rules::rarity::How;
use rules::state::{Activity, Rarity, StackKey};
use rules::trade::cheap;
use rules::units::Pts;
use rules::{Command, Event, Holding, InstanceId, ItemId, Ql, Sim, bank_cmd};

use crate::bank::{bank, coins, go, order, press, shell};
use crate::{H, click_hit};

/// The question of how many: its Max and its OK.
const QUANTITY_MAX: usize = 4;
const QUANTITY_OK: usize = 5;
/// The question before a sale: its Yes.
const YES: usize = 0;

fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

fn sim_mut(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    &mut shell
        .unwrap_or_else(|| panic!("no shell"))
        .session_mut()
        .sim
}

fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The bank's page with no tools, weapons or armor in the bank.
fn bare() -> H {
    let mut h = crate::in_the_world();
    let world = &mut sim_mut(&mut h).world;
    world.bank.instances.clear();
    world.equipped.clear();
    go(&mut h, &PageRef::Bank);
    h.steps(1);
    h
}

/// The first single thing that is sold and is as `like` says.
fn some(h: &H, like: impl Fn(&Content, ItemId, &ItemDef) -> bool) -> ItemId {
    let content = &sim(h).content;
    let mut all = content.items.iter();
    let found =
        all.find(|&(id, def)| !def.stack && bank_cmd::sold(content, id) && like(content, id, def));
    found.unwrap_or_else(|| panic!("one")).0
}

/// A tool a trade upgrades that sells one by one even at quality 10.
fn dear_tool(h: &H) -> ItemId {
    some(h, |content, id, def| {
        def.tool.is_some() && def.improve.is_some() && !cheap(content, (id, Rarity::Common), ql(10))
    })
}

/// Something that is worn or held and is no tool, that sells one by one at quality 10.
fn dear_gear(h: &H) -> ItemId {
    some(h, |content, id, def| {
        def.equip.is_some()
            && def.tool.is_none()
            && !rules::wardrobe::is_for_work(content, id)
            && !cheap(content, (id, Rarity::Common), ql(10))
    })
}

/// Puts one `item` of each of `qualities` in the bank.
fn grant(h: &mut H, item: ItemId, qualities: &[u32]) {
    let sim = sim_mut(h);
    let content = sim.content.clone();
    for &of in qualities {
        sim.world.grant(&content, item, 1, ql(of));
    }
    h.steps(2);
}

/// The slots of `item`, each with its place: its tray first, then what lies by itself.
fn slots(h: &H, item: ItemId) -> Vec<(usize, SlotView)> {
    let all = bank(h).slots.into_iter().enumerate();
    let mut all: Vec<_> = all
        .filter(|(_, s)| s.item_id == item && s.bundles.is_none())
        .collect();
    all.sort_by_key(|(_, s)| s.copies.is_none());
    all
}

fn tray(h: &H, item: ItemId) -> (usize, SlotView) {
    let first = slots(h, item).into_iter().next();
    first
        .filter(|(_, s)| s.copies.is_some())
        .unwrap_or_else(|| panic!("no tray: {:?}", slots(h, item)))
}

/// Picks the tray of `item`.
fn open_tray(h: &mut H, item: ItemId) {
    let at = tray(h, item).0;
    press(h, widget::SLOT, at);
}

/// The slot of the one of `item` that is in use.
fn in_use(h: &H, item: ItemId) -> (usize, SlotView) {
    let mut all = slots(h, item).into_iter();
    all.find(|(_, s)| s.has(SlotMark::InUse))
        .unwrap_or_else(|| panic!("none in use"))
}

fn picked(h: &H) -> SlotView {
    bank(h).picked.unwrap_or_else(|| panic!("nothing picked"))
}

/// Clicks the picked slot's button that does `what`.
fn click(h: &mut H, what: Do) {
    let at = picked(h).does.iter().position(|&d| d == what);
    press(
        h,
        widget::BUTTON,
        1 + at.unwrap_or_else(|| panic!("no {what:?}")),
    );
}

/// Whether the picked slot's button for `what` can be pressed.
fn enabled(h: &H, what: Do) -> bool {
    let at = picked(h).does.iter().position(|&d| d == what);
    let detail = bank(h).detail.unwrap_or_else(|| panic!("no sheet"));
    detail.buttons[at.unwrap_or_else(|| panic!("no {what:?}"))].enabled
}

/// What the sheet says beside `label`.
fn fact(h: &H, label: &str) -> Option<String> {
    let facts = bank(h).detail.unwrap_or_else(|| panic!("no sheet")).facts;
    let mut facts = facts.into_iter();
    facts.find(|f| f.label == label).map(|f| f.value)
}

/// The whole qualities of all of `item` in the bank, the worst first.
fn left(h: &H, item: ItemId) -> Vec<u32> {
    let all = sim(h).world.bank.instances.of_with(item);
    let all = all.flat_map(|(_, i, n)| (0..n).map(|_| i.ql.0 / Ql::SCALE));
    let mut all: Vec<u32> = all.collect();
    all.sort_unstable();
    all
}

/// Answers yes, if a sale is asked about.
fn yes(h: &mut H) {
    if shell(h).view().modal.is_some() {
        press(h, widget::MODAL, YES);
    }
}

/// Many alike are one tray with their count, and the one in use lies beside it; the
/// sheet says how many, from what to what quality, and its groups.
#[test]
fn many_alike_are_one_tray_with_its_quality_groups() {
    let mut h = bare();
    let tool = dear_tool(&h);
    let used = bank(&h).used;
    grant(&mut h, tool, &[10, 12, 12, 30, 30, 55, 70]);
    assert_eq!(bank(&h).used, used, "tools take no slot");
    let all = slots(&h, tool);
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!((&*all[0].1.count, &*all[1].1.count), ("6", ""));
    assert_eq!(in_use(&h, tool).1.ql, "70.00");
    assert!(!all[0].1.has(SlotMark::InUse));

    press(&mut h, widget::SLOT, all[0].0);
    let held = fact(&h, "You have");
    assert_eq!(held.as_deref(), Some("6, quality 10.00 to 55.00"));
    let sheet = bank(&h).detail.unwrap();
    let groups: Vec<_> = sheet.bands.iter().map(|b| (b.band, &*b.count)).collect();
    assert_eq!(groups, [(0, "3"), (1, "2"), (2, "1")]);
    // A group picked is told of by itself.
    press(&mut h, widget::BUTTON, BAND as usize + 1);
    assert_eq!(fact(&h, "You have").as_deref(), Some("2"));
    assert_eq!(bank(&h).detail.unwrap().ql, "30.00");
    // The best first in the order of quality; the tray goes by its average.
    order(&mut h, 2);
    let tools: Vec<_> = slots(&h, tool);
    assert!(tools[1].0 < tools[0].0, "{tools:?}");
}

/// One as good as the tool in use stays in the tray: it is not the one in use, and those
/// under it can still be sold.
#[test]
fn a_spare_as_good_as_the_one_in_use_is_a_spare() {
    let mut h = bare();
    let tool = dear_tool(&h);
    grant(&mut h, tool, &[10, 60, 60]);
    let (_, slot) = tray(&h, tool);
    assert_eq!(slot.count, "2");
    assert!(!slot.has(SlotMark::InUse), "{slot:?}");
    let marked = slots(&h, tool).into_iter();
    assert_eq!(marked.filter(|(_, s)| s.has(SlotMark::InUse)).count(), 1);
    let at = in_use(&h, tool).0;
    press(&mut h, widget::SLOT, at);
    assert!(enabled(&h, Do::SellBelow));
    click(&mut h, Do::SellBelow);
    assert_eq!(left(&h, tool), [60, 60]);
    // The tray's one is sold, the one in use stays.
    open_tray(&mut h, tool);
    click(&mut h, Do::SellOne);
    yes(&mut h);
    assert_eq!(left(&h, tool), [60]);
    assert_eq!(in_use(&h, tool).1.ql, "60.00");
}

/// "Sell all" of a tray sells what lies in it, and of a group picked only that: what is in
/// use, locked or worn stays.
#[test]
fn a_tray_and_one_group_of_it_are_sold_and_what_is_kept_stays() {
    let mut h = bare();
    let tool = dear_tool(&h);
    grant(&mut h, tool, &[10, 12, 30, 31, 32, 55, 70]);
    // The best of the tray is locked.
    open_tray(&mut h, tool);
    click(&mut h, Do::Lock);
    let at = tray(&h, tool);
    assert_eq!(at.1.count, "5");
    press(&mut h, widget::SLOT, at.0);
    press(&mut h, widget::BUTTON, BAND as usize + 1);
    let paid = coins(&h);
    let offer = fact(&h, "Price for all 3");
    assert!(offer.is_some());
    click(&mut h, Do::SellAll);
    yes(&mut h);
    assert_eq!(left(&h, tool), [10, 12, 55, 70], "one group");
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert!(coins(&h) > paid);
    // Sold out, that group's sheet goes; the tray whole.
    open_tray(&mut h, tool);
    let paid = coins(&h);
    click(&mut h, Do::SellAll);
    yes(&mut h);
    assert_eq!(left(&h, tool), [55, 70], "locked and in use");
    assert!(coins(&h) > paid);
    assert!(slots(&h, tool).iter().all(|(_, s)| s.copies.is_none()));
    assert!(bank(&h).detail.is_none(), "nothing is picked in its place");

    // What is worn stays too.
    let gear = dear_gear(&h);
    grant(&mut h, gear, &[10, 20, 30]);
    let best = sim(&h).world.bank.instances.of(gear);
    let best = best.max_by_key(|(_, i)| i.ql).unwrap().0;
    let wear = Command::Gear(GearCmd::Wear(best));
    sim_mut(&mut h)
        .apply_to(&wear, &mut rules::event::Discard)
        .unwrap();
    h.steps(1);
    open_tray(&mut h, gear);
    click(&mut h, Do::SellAll);
    yes(&mut h);
    assert_eq!(left(&h, gear), [30]);
    assert_eq!(sim(&h).world.equipped.len(), 1);
}

/// What sells only in bundles is bundled from its tray, never the one in use.
#[test]
fn a_tray_is_turned_into_bundles() {
    let mut h = bare();
    let poor = |content: &Content, id, _: &ItemDef| {
        let kind = (id, Rarity::Common);
        content.items.get(id).tool.is_some()
            && cheap(content, kind, ql(5))
            && !cheap(content, kind, ql(90))
    };
    let tool = some(&h, poor);
    grant(&mut h, tool, &[5; 40]);
    grant(&mut h, tool, &[90]);
    open_tray(&mut h, tool);
    click(&mut h, Do::Bundle);
    let Some(ModalBody::Quantity(_)) = shell(&h).view().modal.as_ref().map(|m| &m.body) else {
        panic!("no question");
    };
    press(&mut h, widget::MODAL, QUANTITY_MAX);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    h.steps(1);
    let key = StackKey::common(tool);
    let (bundles, units) = sim(&h).world.bank.bundled(key);
    assert!(bundles > 0 && units + left(&h, tool).len() as u64 == 41);
    assert_eq!(in_use(&h, tool).1.ql, "90.00");
    // The bundles have a slot of their own, whose sale is of them alone.
    let packed = bank(&h)
        .slots
        .iter()
        .position(|s| s.item_id == tool && s.bundles.is_some());
    press(&mut h, widget::SLOT, packed.unwrap());
    let (loose, paid) = (left(&h, tool), coins(&h));
    click(&mut h, Do::SellAll);
    yes(&mut h);
    assert_eq!(sim(&h).world.bank.bundled(key).0, 0);
    assert_eq!(left(&h, tool), loose);
    assert!(coins(&h) > paid);
}

/// A tray of weapons with a wishbone in the bank has eight buttons: the one for bundles
/// has a row of its own until then, and shares one after.
#[test]
fn a_tray_with_a_wishbone_has_no_fifth_row_of_buttons() {
    let mut h = bare();
    let weapon = some(&h, |content, id, def| {
        let both = !cheap(content, (id, Rarity::Common), ql(90))
            && cheap(content, (id, Rarity::Common), ql(5));
        def.equip.is_some() && def.tool.is_none() && def.improve.is_some() && both
    });
    grant(&mut h, weapon, &[5; 40]);
    grant(&mut h, weapon, &[90; 3]);
    open_tray(&mut h, weapon);
    let sheet = bank(&h).detail.unwrap();
    assert!(sheet.wide.is_some() && sheet.buttons.len() < 8);
    let bone = sim(&h).content.items.find("wishbone");
    // The wishbone is in the private files.
    if bone.is_none() && !game::has_private_files() {
        return;
    }
    let bone = bone.unwrap().0;
    let world = &mut sim_mut(&mut h).world;
    world.bank.put(bone, Rarity::Common, 1, ql(50));
    h.steps(1);
    let sheet = bank(&h).detail.unwrap();
    assert_eq!((sheet.wide, sheet.buttons.len()), (None, 8));
    let bundles = sheet
        .buttons
        .iter()
        .filter(|b| b.label.starts_with("Bundle ("));
    assert_eq!(bundles.count(), 1);
}

/// "Lock one" takes the best out of the tray into a slot of its own, which stays picked;
/// unlocked it is one of the tray again, and the tray is picked.
#[test]
fn one_of_a_tray_is_locked_and_stays_picked() {
    let mut h = bare();
    let tool = dear_tool(&h);
    grant(&mut h, tool, &[10, 40, 40, 70]);
    open_tray(&mut h, tool);
    let sheet = bank(&h).detail.unwrap();
    assert!(sheet.buttons.iter().any(|b| b.label == "Lock one"));
    click(&mut h, Do::Lock);
    let own = picked(&h);
    assert!(own.has(SlotMark::Locked) && own.copies.is_none(), "{own:?}");
    assert_eq!((&*own.ql, &*tray(&h, tool).1.count), ("40.00", "2"));
    assert!(!enabled(&h, Do::SellOne));
    // Time that passes doesn't lose it.
    h.wait(1.0);
    assert_eq!(picked(&h).holding, own.holding);
    click(&mut h, Do::Lock);
    let back = picked(&h);
    assert!(!back.has(SlotMark::Locked) && back.copies.is_some());
    assert_eq!(back.count, "3");
}

/// "Wear" of a tray puts its best on, which stays picked; another worn in its place, it
/// goes back among the others.
#[test]
fn one_of_a_tray_is_worn_and_stays_picked() {
    let mut h = bare();
    let gear = dear_gear(&h);
    grant(&mut h, gear, &[10, 20, 30]);
    open_tray(&mut h, gear);
    click(&mut h, Do::Wear);
    h.steps(1);
    let own = picked(&h);
    assert!(own.copies.is_none(), "{own:?}");
    let Holding::Instance(id) = own.holding else {
        panic!("{own:?}");
    };
    assert!(!counted(id));
    let worn: Vec<InstanceId> = sim(&h).world.equipped.values().copied().collect();
    assert_eq!(worn, [id]);
    assert_eq!(left(&h, gear), [10, 20, 30]);
}

/// "Upgrade" of a tray opens the tab on its best, which gets a number of its own once it
/// is worked on and stays the one told of; the others are as they were.
#[test]
fn the_best_of_a_tray_is_upgraded_and_stays_picked() {
    let mut h = bare();
    let content = sim(&h).content.clone();
    let (hatchet, _) = content.items.find("hatchet").unwrap();
    for (id, _) in content.skills.iter() {
        sim_mut(&mut h).world.skills[usize::from(id.0)] = Pts::points(50);
    }
    h.show_debug("cheat_kit_slice");
    h.steps(2);
    let others = |_: &InstanceId, i: &mut rules::state::Instance| i.item != hatchet;
    sim_mut(&mut h).world.bank.instances.retain(others);
    grant(&mut h, hatchet, &[5, 6, 7, 70]);
    press(&mut h, widget::BUTTON, 0);
    h.type_text("iron hatchet");
    open_tray(&mut h, hatchet);
    click(&mut h, Do::Upgrade);
    let told = |h: &H| match &shell(h).view().page {
        PageView::Upgrade(view) => {
            let detail = view
                .detail
                .clone()
                .unwrap_or_else(|| panic!("nothing told of"));
            (detail.ql, detail.foot.button.enabled, detail.foot.first)
        }
        other => panic!("{other:?}"),
    };
    let (of, can, why) = told(&h);
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert!(can, "{why}");
    assert_eq!(of, "7.00");
    press(&mut h, widget::BUTTON, 0);
    h.wait(1.0);
    let Activity::Working(work) = &sim(&h).world.activity else {
        panic!("{:?}", sim(&h).world.activity);
    };
    let target = work.target.unwrap();
    assert!(!counted(target));
    h.wait(20.0);
    let of = told(&h).0;
    assert_ne!(of, "70.00", "the one picked, not the best there is");
    let all = left(&h, hatchet);
    assert_eq!((all[0], all[1], all[3]), (5, 6, 70));
    assert!(all[2] >= 7, "{all:?}");
}

/// A tray that another tool is used in place of can be sold whole all the same, beside
/// the button that uses it for all work.
#[test]
fn a_tray_of_another_tool_keeps_sell_all() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = bare();
    let used = dear_tool(&h);
    let kind = |def: &ItemDef| def.tool.as_ref().map(|t| t.kind);
    let own = kind(sim(&h).content.items.get(used));
    let other = some(&h, |content, id, def| {
        let sells = !cheap(content, (id, Rarity::Common), ql(40));
        id != used && sells && kind(def) == own && def.value.0 > 0
    });
    grant(&mut h, used, &[90]);
    grant(&mut h, other, &[40, 40, 41]);
    open_tray(&mut h, other);
    assert!(enabled(&h, Do::Pick));
    click(&mut h, Do::SellAll);
    yes(&mut h);
    assert_eq!(left(&h, other), [0; 0]);
    assert_eq!(left(&h, used), [90]);
}

/// The Upgrade tab lists equal copies once, with how many they are: the one in use with
/// those just like it, and the others by the best of them.
#[test]
fn the_upgrade_tab_counts_equal_copies() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = bare();
    let tool = dear_tool(&h);
    grant(&mut h, tool, &[10, 30, 60, 60]);
    open_tray(&mut h, tool);
    click(&mut h, Do::Upgrade);
    h.steps(1);
    let PageView::Upgrade(page) = &shell(&h).view().page else {
        panic!("not the Upgrade tab");
    };
    let rows = page.things.iter().map(|t| (&*t.ql, &*t.count, t.used));
    let rows: Vec<_> = rows.collect();
    assert_eq!(rows, [("60.00", "2", true), ("30.00", "2", false)]);
}

/// A bank with no free slot still takes tools, however they come.
#[test]
fn a_bank_full_of_stacks_still_takes_a_tool() {
    let mut h = bare();
    let content = sim(&h).content.clone();
    let world = &mut sim_mut(&mut h).world;
    for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
        if world.bank.free(&content) == 0 {
            break;
        }
        world.grant(&content, item, 1, ql(50));
    }
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(world.bank.free(&content), 0);
    let tool = dear_tool(&h);
    grant(&mut h, tool, &[20, 30]);
    // The shop sells one too.
    go(&mut h, &PageRef::Shop);
    let PageView::Shop(shop) = &shell(&h).view().page else {
        panic!("no shop");
    };
    let names: Vec<String> = shop.offers.iter().map(|o| o.name.clone()).collect();
    let text = game::text::Text::of(h.ctx());
    let tools = content.items.iter().filter(|(_, d)| d.tool.is_some());
    let mut sold = tools.filter_map(|(id, def)| {
        let name = text.get(&format!("item.{}", def.id));
        Some((id, names.iter().position(|n| *n == name)?))
    });
    // One in sight: the page scrolls.
    let hits: Vec<usize> = h
        .game()
        .buffer()
        .hits()
        .iter()
        .filter(|hit| hit.widget == widget::OFFER)
        .map(|hit| hit.item as usize)
        .collect();
    let mut sold = sold.by_ref().filter(|(_, at)| hits.contains(at));
    let (bought, offer) = sold.next().unwrap_or_else(|| panic!("no tool: {names:?}"));
    let before = left(&h, bought).len();
    sim_mut(&mut h).world.coins = rules::Coins(1_000_000);
    h.steps(1);
    press(&mut h, widget::OFFER, offer);
    if shell(&h).view().modal.is_some() || left(&h, bought).len() == before {
        press(&mut h, widget::MODAL, usize::from(game::pages::shop::BUY));
    }
    h.steps(1);
    assert_eq!(left(&h, bought).len(), before + 1);
    assert_eq!(shell(&h).view().header.stopped, None);
}

/// What is marked new: a kind or a rarity the player had not seen, and one better than all
/// before; not one more of what the player knows, nor what the player's work made better.
#[test]
fn only_a_better_one_or_another_kind_is_marked_new() {
    let mut h = bare();
    let content = sim(&h).content.clone();
    let tool = dear_tool(&h);
    // Something besides, as a mark on most things marks nothing.
    for (item, _) in content.items.iter().filter(|(_, d)| d.stack).take(12) {
        sim_mut(&mut h).world.grant(&content, item, 1, ql(50));
    }
    grant(&mut h, tool, &[20, 40]);
    let come_back = |h: &mut H| {
        go(h, &PageRef::Shop);
        go(h, &PageRef::Bank);
    };
    come_back(&mut h);
    let new = |h: &H| -> Vec<(ItemId, String)> {
        let all = bank(h).slots.into_iter();
        let all = all.filter(|s| s.has(SlotMark::New));
        all.map(|s| (s.item_id, s.ql)).collect()
    };
    assert_eq!(new(&h), []);
    // One more, as good or worse.
    grant(&mut h, tool, &[40, 30, 5]);
    assert_eq!(new(&h), []);
    // A better one, which is taken into use: it alone.
    grant(&mut h, tool, &[60]);
    assert_eq!(new(&h), [(tool, "60.00".to_owned())]);
    // The mouse over it is enough.
    let (at, _) = in_use(&h, tool);
    let slot = h.game().buffer().hits().iter();
    let mut slot = slot.filter(|hit| hit.widget == widget::SLOT && hit.item as usize == at);
    let r = slot.next().unwrap().rect;
    h.point(r.x + r.w / 2, r.y + r.h / 2);
    h.steps(2);
    assert_eq!(new(&h), []);
    // Another rarity is new, whatever its quality.
    sim_mut(&mut h).world.bank.instances.add(
        &rules::state::Instance {
            rarity: Rarity::Rare,
            ..rules::state::Instance::new(tool, ql(10))
        },
        1,
    );
    h.steps(1);
    assert_eq!(new(&h), [(tool, "10.00".to_owned())]);
    come_back(&mut h);
    assert_eq!(new(&h), []);
    // The player's own work is no news.
    let best = sim(&h).world.bank.instances.of(tool);
    let best = best.filter(|(_, i)| i.rarity == Rarity::Common);
    let best = best.max_by_key(|(_, i)| i.ql).unwrap().0;
    let shell = h.screen_mut::<Shell>().unwrap();
    let mut own = shell.session().sim.clone();
    let id = own.world.own(best);
    let held = own.world.bank.instances.get_mut(&id).unwrap();
    (held.ql, held.best) = (ql(65), ql(65));
    shell.session_mut().sim = own.clone();
    game::pages::bank::worked(shell.ui_mut(), &own, (id, tool), ql(65));
    h.steps(1);
    assert_eq!(new(&h), []);
}

/// A rare tool just made is counted at once; its card still shows, and leads to it.
#[test]
fn the_card_of_a_rare_tool_leads_to_its_tray() {
    let mut h = bare();
    let tool = dear_tool(&h);
    grant(&mut h, tool, &[80]);
    let one = |of| rules::state::Instance {
        rarity: Rarity::Rare,
        ..rules::state::Instance::new(tool, ql(of))
    };
    let made = sim(&h).world.next_instance;
    let instances = &mut sim_mut(&mut h).world.bank.instances;
    instances.add(&one(12), 1);
    instances.add(&one(15), 1);
    let sim = sim(&h).clone();
    let instance = InstanceId(made);
    let events = [
        Event::Made {
            instance,
            item: tool,
            ql: ql(12),
        },
        Event::Rarity {
            tier: Rarity::Rare,
            item: tool,
            instance: Some(instance),
            how: How::Luck,
        },
    ];
    let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
    ui.finds.events(&events, &sim, false);
    go(&mut h, &PageRef::Shop);
    h.steps(1);
    let find = shell(&h).view().find.clone();
    assert!(
        find.unwrap_or_else(|| panic!("no card"))
            .name
            .starts_with("Rare ")
    );
    click_hit(&mut h, widget::FIND, game::shell::finds::hit::SEE);
    let own = picked(&h);
    assert_eq!((own.item_id, own.rarity), (tool, 1));
    assert!(bank(&h).detail.is_some());
}
