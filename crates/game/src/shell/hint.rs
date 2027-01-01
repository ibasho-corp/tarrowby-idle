//! The hint row (architecture §13.5): what a click does on the thing under
//! the pointer, in words. It names no key (ADR-0011); over nothing to
//! click it is empty.

use crate::pages::PlanView;
use crate::pages::bank::{BAND, BankView, OTHER, SHOW, Says, SlotMark};
use crate::pages::character::CharacterBody;
use crate::pages::collection::item::IN_HEAD;
use crate::pages::grove::GroveView;
use crate::pages::homestead::HomesteadView;
use crate::pages::hunt::BeastsView;
use crate::pages::kitchen::{IngredientView, KitchenView};
use crate::pages::loads::{self, LoadsView};
use crate::pages::picks;
use crate::pages::plots::{self, PlotsView};
use crate::pages::roads::RoadsView;
use crate::pages::search::CLEAR_SEARCH;
use crate::pages::settings::{self, VolumePart};
use crate::pages::sheet::{HeldView, UPGRADE, UPKEEP, WEAR};
use crate::pages::traps::TrapsView;
use crate::pages::upgrade::UpgradeView;
use crate::pages::workbench::{self, WorkbenchView};
use crate::pages::yard::Go;
use crate::pages::{bag, bank_sort, camps, cards, grove};
use crate::skin::widget;
use crate::text::Text;

use crate::view::header::{COINS, MEAL, MENU, RESTED, SKILL, STOP};
use crate::view::overlay::ModalBody;
use crate::view::sidebar::{RowKind, SidebarRow};
use crate::view::{CampsView, CombatView, HoverRef, PageView, PensView, ShellView};
use shuyi::ui::frame::WidgetKey;

/// The button of which quality a craft uses.
const PICK: HoverRef = HoverRef {
    widget: widget::BUTTON.0,
    item: picks::ITEM,
};

/// The hint of a number that can be typed, and of "Only this" in the list of what may be used.
fn of_only(over: HoverRef, view: &ShellView, text: &Text<'_>) -> Option<String> {
    if super::amount::is(view, WidgetKey(over.widget), over.item) {
        return Some(text.get("hint.amount"));
    }
    let ModalBody::Allow(allow) = &view.modal.as_ref()?.body else {
        return None;
    };
    let row = over.item.checked_sub(super::modal::hit::ONLY);
    let row = row.filter(|_| over.widget == widget::MODAL.0)?;
    let row = allow.rows.get(usize::try_from(row).ok()?)?;
    let key = if row.only.as_ref()?.enabled {
        "hint.only"
    } else {
        "hint.only_on"
    };
    // check-text: not a data name, the view's, already as the player reads it
    Some(text.ctx().text_with(key, &[("item", &row.name)]))
}

/// The hint of `view`'s frame for what the pointer is over.
pub fn of(view: &ShellView, text: &Text<'_>) -> String {
    let Some(over) = view.hover else {
        return String::new();
    };
    let item = usize::try_from(over.item).unwrap_or(usize::MAX);
    let own = opens(over, view, text).or_else(|| of_page(over, &view.page, text));
    let own = own.or_else(|| of_pet(over, view, text));
    if let Some(hint) = own.or_else(|| of_only(over, view, text)) {
        return hint;
    }
    if over.widget == widget::ALMANAC.0 && !matches!(view.page, PageView::Almanac(_)) {
        return text.get("hint.almanac");
    }
    let gone = view
        .guide
        .as_ref()
        .is_some_and(|g| g.id == super::guide::GONE);
    let key = match over {
        HoverRef { widget, item: MENU } if widget == widget::HEADER.0 => "hint.menu",
        HoverRef { widget, item: STOP } if widget == widget::HEADER.0 => "hint.stop_work",
        HoverRef {
            widget,
            item: COINS,
        } if widget == widget::HEADER.0 => "hint.coins",
        HoverRef { widget, item: MEAL } if widget == widget::HEADER.0 => "hint.meal",
        HoverRef {
            widget,
            item: SKILL,
        } if widget == widget::HEADER.0 => "hint.gain",
        HoverRef {
            widget,
            item: RESTED,
        } if widget == widget::HEADER.0 => match &view.header.rested {
            Some(rested) if rested.kept => "hint.rested_kept",
            _ => "hint.rested",
        },
        HoverRef { widget, .. } if widget == widget::SIDEBAR.0 => {
            let row = view.sidebar.rows.get(item);
            return row.map_or_default(|row| of_row(row, text));
        }
        HoverRef { widget, .. } if widget == widget::CARD.0 => {
            let PageView::Cards(cards) = &view.page else {
                return String::new();
            };
            match cards.cards.get(item) {
                Some(card) if card.active => "hint.stop",
                Some(card) if card.locked.is_some() => "hint.locked",
                Some(card) => return start(&card.plan, text),
                None => return String::new(),
            }
        }
        HoverRef { widget, .. } => match widget {
            w if w == widget::TAB.0 => "hint.tab",
            w if w == widget::RECIPE.0 => "hint.skill",
            w if w == widget::SLOT.0 => "hint.slot",
            w if w == widget::OFFER.0 => "hint.offer",
            w if w == widget::CREATURE.0 => match crate::pages::combat::untarget(over.item) {
                (_, 0) => "hint.fight_any",
                _ => "hint.fight",
            },
            w if w == widget::TOAST.0 => "hint.toast",
            w if w == widget::FIND.0 => super::finds::hint(over.item),
            w if w == widget::GUIDE.0 && over.item == super::guide::item::CLOSE => {
                if gone {
                    "hint.toast"
                } else {
                    "hint.guide_away"
                }
            }
            w if w == widget::GUIDE.0 && gone => "hint.guide_back",
            w if w == widget::GUIDE.0 => "hint.guide",
            w if w == widget::SCROLL.0 => "hint.scroll",
            w if w == widget::BUTTON.0
                && over.item == CLEAR_SEARCH
                && matches!(view.page, PageView::Workbench(_) | PageView::Bank(_)) =>
            {
                "hint.clear_search"
            }
            w if w == widget::BUTTON.0
                && over.item >= workbench::USES
                && matches!(view.page, PageView::Workbench(_)) =>
            {
                "hint.use"
            }
            w if w == widget::BUTTON.0
                && matches!(view.page, PageView::Sheet(_) | PageView::Character(_)) =>
            {
                "hint.rises"
            }
            w if w == widget::BUTTON.0 && matches!(view.page, PageView::Settings(_)) => {
                match settings::part_of(over.item) {
                    Some((_, VolumePart::Mute)) => "hint.mute",
                    Some(_) => "hint.volume",
                    None if over.item == settings::FILL => "hint.fill_window",
                    None => return String::new(),
                }
            }
            _ => return String::new(),
        },
    };
    text.get(key)
}

/// The hint of the menu's `row`: what opens it, or what a click does.
fn of_row(row: &SidebarRow, text: &Text<'_>) -> String {
    if let Some(opens) = &row.locked {
        return opens.clone();
    }
    // check-text: not player text, text keys
    let key = match (row.kind, row.open) {
        (RowKind::Group, _) if row.shut.is_some() => "hint.unfold_locked",
        (RowKind::Group, Some(true)) => "hint.fold",
        (RowKind::Group, _) => "hint.unfold",
        _ => "hint.page",
    };
    // check-text: not a data name, the row's words from its text key
    text.ctx().text_with(key, &[("name", &row.name)])
}

/// The hint of the pet beside the work, and of the Collection page's tiles.
fn of_pet(over: HoverRef, view: &ShellView, text: &Text<'_>) -> Option<String> {
    if over.widget != widget::PET.0 {
        return None;
    }
    if let (Some(pet), IN_HEAD) = (&view.header.pet, over.item) {
        return Some(pet.hint.clone());
    }
    let on = matches!(view.page, PageView::Collection(_));
    on.then(|| text.get("hint.pet_tile"))
}

/// The hint of a tab that is closed: what opens it; and of a toast that leads
/// to what opened.
fn opens(over: HoverRef, view: &ShellView, text: &Text<'_>) -> Option<String> {
    let item = usize::try_from(over.item).ok()?;
    if let (widget::TAB, PageView::Shop(shop)) = (WidgetKey(over.widget), &view.page) {
        return shop.tabs.get(item)?.closed.clone();
    }
    if over.widget == widget::TAB.0 {
        return view.page.tabs().get(item)?.closed.clone();
    }
    let toast = view.toasts.get(item).filter(|t| !t.lines.is_empty())?;
    (over.widget == widget::TOAST.0 && !toast.text.is_empty()).then(|| text.get("hint.toast_go"))
}

/// The hint of a card whose work can start: when its skill reaches the next
/// level at it, and what trying again and again comes to.
fn start(plan: &PlanView, text: &Text<'_>) -> String {
    let gives = &plan.familiarity.gives;
    if plan.next_level.is_empty() {
        return text.ctx().text_with("hint.start", &[("gives", gives)]);
    }
    let next = &plan.next_level;
    text.ctx()
        .text_with("hint.start_next", &[("next", next), ("gives", gives)])
}

/// The hint of the bank's or the pantry's button `item`.
fn bank_button(item: u32, bank: &BankView, text: &Text<'_>) -> Option<String> {
    match item {
        // check-text: not player text, text keys
        SHOW => Some(text.get(match bank.says {
            Says::Name => "hint.show",
            Says::Quality => "hint.show_name",
        })),
        bank_sort::WAY => Some(text.get("hint.way")),
        OTHER => {
            bank.detail.as_ref()?.used.as_ref()?.other?;
            Some(text.get("hint.other"))
        }
        BAND..OTHER => {
            let bands = bank.detail.iter().flat_map(|d| &d.bands);
            let mut on = bands.filter(|b| BAND + u32::from(b.band) == item);
            let lit = on.next()?.lit;
            // check-text: not player text, text keys
            Some(text.get(if lit { "hint.band_off" } else { "hint.band" }))
        }
        _ => None,
    }
}

/// The hint of the bank's or the pantry's tray `item`: the whole name of what is in it,
/// its quality and what a click does.
// check-text: not a data name, the view's words in the player's language
fn tray(item: u32, bank: &BankView, text: &Text<'_>) -> Option<String> {
    let slot = bank.slot(u16::try_from(item).ok()?)?;
    // check-text: not player text, text keys
    let does = text.get(if bank.hold.is_some() {
        "hint.slot_hold"
    } else if slot.has(SlotMark::InUse) {
        "hint.slot_used"
    } else {
        "hint.slot"
    });
    Some(text.ctx().text_with(
        "hint.slot_is",
        &[("name", &slot.name), ("ql", &slot.ql), ("hint", &does)],
    ))
}

/// The hint of what is `over` on `page`, where the page has its own words.
fn of_page(over: HoverRef, page: &PageView, text: &Text<'_>) -> Option<String> {
    match page {
        _ if over == PICK && matches!(page, PageView::Workbench(_) | PageView::Upgrade(_)) => {
            Some(text.get("hint.pick"))
        }
        PageView::Bank(bank) if over.widget == widget::BUTTON.0 => {
            bank_button(over.item, bank, text)
        }
        PageView::Bank(bank) if over.widget == widget::SLOT.0 => tray(over.item, bank, text),
        PageView::Workbench(bench) if (over.widget, over.item) == (widget::BUTTON.0, 0) => {
            loops(bench.detail.as_ref()?, text)
        }
        PageView::Cards(cards)
            if over.widget == widget::BUTTON.0
                && over.item == cards::BOW
                && cards.bow.is_some() =>
        {
            // check-text: not player text, text keys
            let bow = cards.bow.as_ref()?;
            Some(text.get(if bow.lit {
                "hint.bow_off"
            } else {
                "hint.bow_on"
            }))
        }
        PageView::Grove(grove) if over.widget == widget::GROVE.0 => {
            grove_of(over.item, grove, text)
        }
        PageView::Workbench(bench) => long_list(over, bench, text),
        PageView::Kitchen(page) => kitchen(over, page, text),
        PageView::Upgrade(page) => upgrade(over, page, text),
        PageView::Plots(page) => plots(over, page, text),
        PageView::Pens(page) => ranch(over, page, text),
        PageView::Roads(page) => roads(over, page, text),
        _ if over.widget == widget::ROAD.0 => Some(text.get("hint.road_tag")),
        PageView::Loads(page) => loads(over, page, text),
        // A cure there is no use for says so by its button.
        PageView::Bag(page) if over.widget == widget::CLOTH.0 && bag::off(page, over.item) => None,
        PageView::Bag(page) if over.widget == widget::CLOTH.0 => {
            use crate::pages::bag::item::{PICK, USE};
            // One alone may show as its icon only: its name is told here.
            let one = page.choice(over.item).filter(|c| c.icon.is_some());
            if let Some(one) = one {
                // check-text: not a data name, the view's words
                let name = [("name", &one.name as _)];
                return Some(text.ctx().text_with("hint.bag_pick_one", &name));
            }
            // check-text: not player text, text keys
            Some(text.get(match over.item {
                PICK.. => "hint.bag_pick",
                USE.. => "hint.bag_use",
                _ => "hint.bag_line",
            }))
        }
        PageView::Combat(page) => combat(over, page, text),
        PageView::Beasts(page) => beasts(over, page, text),
        PageView::Camps(page) => camps(over, page, text),
        PageView::Homestead(page) => homestead(over, page, text),
        PageView::Cards(page) if over.widget == widget::BUTTON.0 && page.rock.is_some() => {
            let mine = over.item == crate::pages::veins::item::MINE;
            Some(text.get(if mine { "hint.mine_veins" } else { "hint.look" }))
        }
        PageView::Shop(page) if over.widget == widget::OFFER.0 => {
            let offer = page.offers.get(usize::try_from(over.item).ok()?)?;
            if offer.copper == 0 && !offer.locked {
                return Some(text.get("hint.offer_free"));
            }
            offer.why.clone().filter(|_| offer.locked)
        }
        PageView::Closed(page) if over.widget == widget::BUTTON.0 => {
            let way = page.ways.get(usize::try_from(over.item).ok()?)?;
            let name = text.get(&format!("page.{}", way.go.as_ref()?.page));
            Some(text.ctx().text_with("hint.page", &[("name", &name)]))
        }
        PageView::Treasure(_) if over.widget == widget::BUTTON.0 => {
            let go = over.item == crate::pages::treasure::item::GO;
            Some(text.get(if go { "hint.trail" } else { "hint.open_casket" }))
        }
        PageView::Kit(page) => {
            let held = page.detail.as_ref().and_then(|d| d.held.as_ref());
            kit(over, held, text)
        }
        PageView::Sheet(_) | PageView::Character(_) if over.widget == widget::RECIPE.0 => {
            opens_skill(over.item, page)
        }
        PageView::Sheet(_) | PageView::Character(_) if over.widget == widget::BUTTON.0 => {
            let detail = match page {
                PageView::Sheet(page) => page.detail.as_ref(),
                PageView::Character(page) => page.detail.as_ref(),
                _ => None,
            };
            match over.item {
                UPKEEP => Some(text.get("hint.upkeep")),
                UPGRADE => Some(text.get(better(detail.and_then(|d| d.held.as_ref())))),
                WEAR => Some(text.get("hint.wear")),
                _ => None,
            }
        }
        _ => None,
    }
}

/// What opens the skill of row `item` of `page`, if it is locked: the row is its name and
/// a padlock.
fn opens_skill(item: u32, page: &PageView) -> Option<String> {
    let at = usize::try_from(item).ok()?;
    let row = match page {
        PageView::Sheet(page) => page.groups.iter().flat_map(|g| &g.skills).nth(at),
        PageView::Character(page) => match &page.body {
            CharacterBody::Tree(rows) => rows.get(at),
            _ => None,
        },
        _ => None,
    };
    row?.opens.clone()
}

/// The hint of what is `over` on the Great beasts tab: Fight, or the fight's own.
fn beasts(over: HoverRef, page: &BeastsView, text: &Text<'_>) -> Option<String> {
    match &page.fight {
        Some(fight) => combat(over, fight, text),
        None if over.widget == widget::CREATURE.0 => Some(text.get("hint.fight_beast")),
        None => traps(over, page.traps.as_ref()?, text),
    }
}

/// The hint of what is `over` on the trap slot.
fn traps(over: HoverRef, slot: &TrapsView, text: &Text<'_>) -> Option<String> {
    use crate::pages::traps::item;
    let on = (over.widget == widget::BUTTON.0).then_some(over.item)?;
    // check-text: not player text, text keys
    match on {
        item::KIND => {
            let pick = text.get("hint.trap");
            let does = Some(&slot.does).filter(|does| !does.is_empty());
            Some(does.map_or(pick.clone(), |does| format!("{does}. {pick}")))
        }
        item::FROM => Some(text.get("hint.trap_from")),
        _ => None,
    }
}

/// The key of the hint of `held`'s button for a better one.
fn better(held: Option<&HeldView>) -> &'static str {
    // check-text: not player text, text keys
    match held {
        Some(held) if held.better.is_some() => "hint.better_thing",
        _ => "hint.upgrade_thing",
    }
}

/// The hint of what is `over` on the Tools page's list, which tells of `held`.
fn kit(over: HoverRef, held: Option<&HeldView>, text: &Text<'_>) -> Option<String> {
    // check-text: not player text, text keys
    let key = match over.item {
        _ if over.widget == widget::RECIPE.0 => "hint.kit",
        _ if over.widget != widget::BUTTON.0 => return None,
        UPKEEP => "hint.upkeep",
        UPGRADE => better(held),
        _ => "hint.kit_pick",
    };
    Some(text.get(key))
}

/// The hint of what is `over` on the farm.
fn plots(over: HoverRef, page: &PlotsView, text: &Text<'_>) -> Option<String> {
    if over.widget == widget::SLOT.0 {
        return Some(text.get("hint.farm_plot"));
    }
    if over.widget == widget::RECIPE.0 {
        let locked = plots::locked(page, over.item);
        return Some(
            locked
                .cloned()
                .unwrap_or_else(|| text.get("hint.farm_crop")),
        );
    }
    let button = over.widget == widget::BUTTON.0;
    let why = plots::why_off(page, over.item);
    if let Some(why) = why.filter(|_| button) {
        return Some(why);
    }
    if button && plots::buttons(page).any(|(item, b)| item == over.item && !b.enabled) {
        return Some(String::new());
    }
    if let Some(step) = page.step_at(over.item).filter(|_| button) {
        return Some(step.hint(text));
    }
    let key = button.then(|| plots::hint(over.item, page))?;
    key.map(|key| text.get(key))
}

/// The hint of what is `over` on the ranch's pens.
// check-text: not a data name, the view's words in the player's language
fn ranch(over: HoverRef, page: &PensView, text: &Text<'_>) -> Option<String> {
    use crate::pages::ranch::item::{ANIMAL, BOOK, FEMALE, FILL, GENES, MALE, PEN, ROUNDS, SHEET};
    if over.widget != widget::RANCH.0 {
        return None;
    }
    if let Some(book) = &page.open
        && let Some(kind) = book.kinds.iter().find(|k| k.hit == over.item)
    {
        return Some(kind.leads.clone());
    }
    let mut chips = page.homes.iter().flat_map(|h| {
        let animals = h.animals.iter();
        (h.first..).zip(animals)
    });
    let key = match over.item {
        // What is said beside them is why they are off.
        ROUNDS if !page.rounds.enabled => return Some(page.ready_text.clone()),
        FILL if !page.fill.enabled => return Some(page.fill_text.clone()),
        ROUNDS if page.progress.is_some() => "hint.stop",
        ROUNDS => "hint.rounds",
        FILL => "hint.fill",
        BOOK if page.open.is_some() => "hint.herd_book_close",
        BOOK => "hint.herd_book",
        GENES => "ranch.about_mark",
        FEMALE => "hint.female",
        MALE => "hint.male",
        n if n >= ANIMAL => {
            let (_, chip) = chips.find(|(item, _)| *item == n)?;
            let key = match (chip.carrying, chip.young) {
                (true, _) if chip.hatches => "hint.animal_eggs",
                (true, _) => "hint.animal_carrying",
                (_, true) => "hint.animal_young",
                _ => "hint.animal",
            };
            let words = [("name", &chip.name as _), ("what", &chip.what as _)];
            return Some(text.ctx().text_with(key, &words));
        }
        n if n >= PEN => "hint.pen",
        n if n >= SHEET => {
            let rows = page.sheet.rows.iter().flat_map(|r| &r.buttons);
            let mut all = rows.chain(&page.sheet.buttons);
            let button = all.find(|b| b.hit == n)?;
            return (!button.hint.is_empty()).then(|| button.hint.clone());
        }
        _ => return None,
    };
    Some(text.get(key))
}

/// The hint of what is `over` on the homestead.
fn homestead(over: HoverRef, page: &HomesteadView, text: &Text<'_>) -> Option<String> {
    use crate::pages::homestead::item::{AGAIN, BUILD, CHOOSE, FUEL, MORE, ROOM};
    if over.widget == widget::RECIPE.0 {
        return Some(text.get("hint.station"));
    }
    if over.widget == widget::YARD.0 {
        return Some(match page.yard.at(over.item)?.2? {
            Go::Pick(_) => text.get("hint.station"),
            Go::Pet(_) | Go::OldPet(_) => text.get("hint.pet_tile"),
            Go::To(place) => {
                let name = text.get(&format!("page.{}", place.page));
                text.ctx().text_with("hint.page", &[("name", &name)])
            }
        });
    }
    let detail = page.detail.as_ref();
    let detail = detail.filter(|_| over.widget == widget::HOMESTEAD.0)?;
    let at = |first: u32| usize::try_from(over.item.checked_sub(first)?).ok();
    // check-text: not player text, text keys
    let key = match over.item {
        BUILD => match &detail.next {
            Some(next) if next.progress.is_some() => "hint.stop",
            Some(next) if next.button.enabled => "hint.home_build",
            _ => return None,
        },
        AGAIN => "hint.home_again",
        CHOOSE => "hint.home_choose",
        MORE => "hint.home_more",
        // Any log, which is counted, or no fire.
        FUEL => match detail.fire.as_ref().and_then(|fire| fire.fuels.first()) {
            Some(any) if !any.held.is_empty() => "hint.home_fuel",
            _ => "hint.home_no_fire",
        },
        ROOM.. => {
            let rooms = detail.loads.as_ref().map(|l| &l.rooms);
            let room = rooms.and_then(|rooms| rooms.get(at(ROOM)?));
            if room.is_some_and(|room| room.bar.is_some()) {
                "hint.home_unload"
            } else {
                "hint.home_take"
            }
        }
        _ => "hint.home_fuel",
    };
    Some(text.get(key))
}

/// The hint of what is `over` on the combat page: a place's name and what it
/// needs, what stands in the way of its creatures, what a way to fight changes,
/// where the picture leads.
fn combat(over: HoverRef, page: &CombatView, text: &Text<'_>) -> Option<String> {
    use crate::pages::combat::{
        BESIDE, BETTER, CONDITION, FLEE, FOOD, GEAR, HEALING, SHOW, STYLE, THREAT,
    };
    use crate::pages::step_back::LINE;
    use crate::pages::traps::item;
    if over.widget == widget::PLACE.0 {
        let place = page.path.get(usize::try_from(over.item).ok()?)?;
        return Some(place.words.clone());
    }
    if over.widget == widget::CREATURE.0 {
        let (_, slot) = crate::pages::combat::untarget(over.item);
        let foe = slot.checked_sub(1).and_then(|n| page.place.foes.get(n));
        // The great beast's strap leads to its tab.
        if foe.is_some_and(|foe| foe.beast) {
            return Some(text.get("hint.beast_tab"));
        }
        // A fight here costs a round of the one with a great beast.
        let ends = page.elsewhere.as_ref().map(|_| page.idle.clone());
        return page.place.locked.clone().or(ends).or_else(|| {
            let trap = foe?.threat.as_ref()?.trap.as_ref()?;
            Some(format!("{}. {}", trap.without, text.get("hint.fight")))
        });
    }
    if over.widget != widget::BUTTON.0 {
        return None;
    }
    // check-text: not player text, text keys
    Some(text.get(match over.item {
        camps::item::CLEAR => "hint.camp_clear",
        camps::item::SEE => "hint.camp_see",
        BESIDE => return Some(page.you.beside.as_ref()?.words.clone()),
        FLEE => return None,
        HEALING => return Some(page.you.healing.clone()).filter(|words| !words.is_empty()),
        SHOW => "hint.beast_tab",
        BETTER => {
            let foe = page.fight.as_ref()?.foe.as_ref()?;
            return Some(foe.better.as_ref()?.words.clone());
        }
        THREAT => {
            let foe = page.preview.as_ref();
            let foe = foe.or_else(|| page.fight.as_ref()?.foe.as_ref());
            return Some(foe?.threat.as_ref()?.trap.as_ref()?.without.clone());
        }
        CONDITION => {
            let foe = page.preview.as_ref();
            let foe = foe.or_else(|| page.fight.as_ref()?.foe.as_ref());
            return foe?.prefix_about.clone();
        }
        GEAR => "hint.gear",
        FOOD => "hint.fight_food",
        LINE => "hint.step_back",
        item::KIND | item::FROM => return traps(over, page.you.traps.as_ref()?, text),
        STYLE => "hint.style.footwork",
        n if n == STYLE + 1 => "hint.style.onslaught",
        _ => "hint.style.guard",
    }))
}

/// The hint of what is `over` on the Camps tab.
fn camps(over: HoverRef, page: &CampsView, text: &Text<'_>) -> Option<String> {
    use crate::pages::camps::item::{BY_ITSELF, CLEAR, OPEN_ALL, SHOW};
    if over.widget == widget::CREATURE.0 {
        let foes = &page.camp.as_ref()?.defenders;
        let foe = foes.get(usize::try_from(over.item).ok()?)?;
        let threat = foe.threat.as_ref();
        let fallen = || text.get("combat.slain");
        let how = threat.map_or_else(fallen, |t| t.word.clone());
        // check-text: not a data name, the view's words
        let words = [("name", &foe.name as _), ("how", &how as _)];
        let foe_is = text.ctx().text_with("hint.camp_foe", &words);
        return Some(if foe.does.is_empty() || foe.fallen {
            foe_is
        } else {
            format!("{foe_is}. {}", foe.does)
        });
    }
    if over.widget != widget::BUTTON.0 {
        return None;
    }
    // check-text: not player text, text keys
    Some(text.get(match over.item {
        CLEAR => "hint.camp_clear",
        SHOW => "hint.camp_show",
        BY_ITSELF if page.by_itself.lit => "hint.camp_off",
        BY_ITSELF => "hint.camp_on",
        OPEN_ALL => "hint.camp_open_all",
        _ => "hint.open_casket",
    }))
}

/// The hint of what is `over` on a tab of pits or jars.
fn loads(over: HoverRef, page: &LoadsView, text: &Text<'_>) -> Option<String> {
    use crate::pages::loads::RoomState;
    use crate::pages::loads::item::{AGAIN, ROOM};
    if over.widget == widget::RECIPE.0 {
        return Some(text.get("hint.load_row"));
    }
    if over.widget != widget::CLOTH.0 {
        return None;
    }
    if loads::off(page, over.item) {
        return Some(String::new());
    }
    let room = over.item.checked_sub(ROOM);
    let room = room.and_then(|n| page.rooms.get(usize::try_from(n).ok()?));
    // check-text: not player text, text keys
    Some(text.get(match (over.item, room.map(|r| r.state)) {
        (_, Some(RoomState::Done)) => "hint.load_take",
        (_, Some(_)) => "hint.load_empty",
        (AGAIN, _) => "hint.load_again",
        _ => "hint.load_fill",
    }))
}

/// The hint of the grove's `item`.
// check-text: not player text, text keys
fn grove_of(item: u32, view: &GroveView, text: &Text<'_>) -> Option<String> {
    use grove::item::{CLOSE, OLD, ROUND, WOOD};
    if grove::off(view, item) {
        return None;
    }
    let key = match item {
        CLOSE => return None,
        WOOD.. => "hint.wood",
        ROUND if view.running => "hint.stop_work",
        ROUND => "hint.round",
        OLD.. => "hint.old",
        n => {
            let place = view.places.get(usize::try_from(n).ok()?)?;
            if place.locked {
                return None;
            }
            "hint.place"
        }
    };
    Some(text.get(key))
}

/// The hint of what is `over` on an Upgrade tab.
fn upgrade(over: HoverRef, page: &UpgradeView, text: &Text<'_>) -> Option<String> {
    use crate::pages::upgrade::Aim;
    use crate::pages::upgrade::item::AIM;
    if over.widget == widget::RECIPE.0 {
        return Some(text.get("hint.upgrade_thing"));
    }
    if over.widget != widget::BUTTON.0 {
        return None;
    }
    let at = |first: u32| usize::try_from(over.item.checked_sub(first)?).ok();
    let aim = page.detail.as_ref().and_then(|d| d.aims.get(at(AIM)?));
    let (aim, button) = aim?;
    if !button.enabled {
        // The page says why.
        return Some(String::new());
    }
    // check-text: not player text, text keys
    let key = match aim {
        Aim::Five => ["hint.aim_five", "hint.aim_five_now"],
        Aim::Ten => ["hint.aim_ten", "hint.aim_ten_now"],
        Aim::Limit => ["hint.aim_limit", "hint.aim_limit_now"],
        Aim::On => ["hint.aim_on", "hint.aim_on_now"],
        Aim::Best => ["hint.aim_best", "hint.aim_best_now"],
    };
    // A click on the one chosen does nothing.
    Some(text.get(key[usize::from(button.lit)]))
}

/// The hint of what is `over` on the Roads tab.
fn roads(over: HoverRef, page: &RoadsView, text: &Text<'_>) -> Option<String> {
    use crate::pages::roads::item::MAIN;
    if over.widget != widget::ROAD.0 {
        return None;
    }
    let running = page.detail.progress.is_some();
    // check-text: not player text, text keys
    let key = match over.item {
        MAIN if running => "hint.stop",
        MAIN if page.detail.does.is_some() => "hint.lay_road",
        MAIN => return None,
        _ => "hint.road",
    };
    Some(text.get(key))
}

/// The hint of what is `over` on the Discover tab.
// check-text: not a data name, the view's words in the player's language
fn kitchen(over: HoverRef, page: &KitchenView, text: &Text<'_>) -> Option<String> {
    use crate::pages::kitchen::item::{GO, SEARCH, SLOT, VESSEL};
    let of = |key: &str, tray: &IngredientView| {
        let ctx = text.ctx();
        Some(ctx.text_with(key, &[("name", &tray.name), ("count", &tray.count)]))
    };
    let at = |first: u32| usize::try_from(over.item.checked_sub(first)?).ok();
    if over.widget == widget::SLOT.0 {
        let tray = page.trays.get(at(0)?)?;
        return match (tray.used, tray.dead) {
            (true, _) => of("hint.take_out", tray),
            (false, true) => of("hint.add_dead", tray),
            (false, false) => of("hint.add", tray),
        };
    }
    if over.widget != widget::BUTTON.0 {
        return None;
    }
    if let Some(vessel) = at(VESSEL).and_then(|n| page.vessels.get(n)) {
        let why = vessel.why.clone();
        return Some(why.unwrap_or_else(|| text.get("hint.vessel")));
    }
    match (over.item, at(SLOT)) {
        (CLEAR_SEARCH, _) => Some(text.get("hint.clear_search")),
        (GO, _) => Some(text.get("hint.source")),
        (SEARCH, _) => Some(text.get("hint.search_ingredients")),
        (_, Some(n)) if n < page.slots.len() => of("hint.take_out", &page.slots[n]),
        (_, Some(n)) if n == page.slots.len() => Some(text.get("hint.ghost")),
        _ => None,
    }
}

/// What Start does for `detail`: it goes on until something ends it.
fn loops(detail: &workbench::RecipeDetail, text: &Text<'_>) -> Option<String> {
    let next = &detail.plan.next_level;
    // check-text: not player text, text keys
    let key = match (detail.one.is_some(), !next.is_empty()) {
        (true, _) if detail.active && !detail.one_runs => "hint.stop",
        (true, true) => "hint.loop_next",
        (true, false) => "hint.loop",
        (false, true) => "hint.recipe_next",
        (false, false) => return None,
    };
    Some(text.ctx().text_with(key, &[("next", next)]))
}

/// The hint of what is `over` on a list of recipes to find more of, or on a
/// long one and round it.
// check-text: not a data name, the view's words in the player's language
fn long_list(over: HoverRef, bench: &WorkbenchView, text: &Text<'_>) -> Option<String> {
    use workbench::item::{
        AUTO_SELL, BUTCHER, BUTCHER_ALL, CAN_MAKE, CLEAR, LOAD_ONE, MAKE_ONE, METAL, ORDER, SEARCH,
        TO_FIND, USES,
    };
    if over.widget == widget::BUTTON.0 && workbench::off(bench, over.item) && over.item != 0 {
        return Some(String::new());
    }
    if over.widget == widget::FIND.0
        && let Some(n) = over.item.checked_sub(super::finds::hit::PICK)
    {
        let strap = bench.detail.as_ref()?.rare.as_ref()?;
        return Some(strap.trays.get(usize::try_from(n).ok()?)?.says.clone());
    }
    if over.widget == widget::BUTTON.0 && matches!(over.item, BUTCHER | BUTCHER_ALL) {
        // check-text: not player text, text keys
        return Some(text.get(if over.item == BUTCHER {
            "hint.butcher_between"
        } else {
            "hint.butcher_all"
        }));
    }
    if (over.widget, over.item) == (widget::BUTTON.0, LOAD_ONE) {
        return Some(text.get("hint.load_one"));
    }
    if (over.widget, over.item) == (widget::BUTTON.0, AUTO_SELL) {
        let sells = bench.detail.as_ref().and_then(|d| d.auto_sell.as_ref());
        return sells.map(|sells| sells.says.clone());
    }
    if (over.widget, over.item) == (widget::BUTTON.0, MAKE_ONE) {
        let runs = bench.detail.as_ref().is_some_and(|d| d.one_runs);
        // check-text: not player text, text keys
        return Some(text.get(if runs { "hint.stop" } else { "hint.make_one" }));
    }
    if (over.widget, over.item) == (widget::BUTTON.0, TO_FIND) {
        return Some(text.get("hint.to_find"));
    }
    if over.widget == widget::RECIPE.0 {
        // Its rows are too narrow for a long name, and those of a list with
        // filters too low to say why one can't start.
        let row = bench.recipe(usize::try_from(over.item).ok()?)?;
        let words = [("name", &row.name as _), ("why", &row.note as _)];
        let short = row.locked && bench.filters.is_some();
        let key = if short {
            "hint.recipe_short"
        } else {
            "hint.recipe"
        };
        return Some(text.ctx().text_with(key, &words));
    }
    let filters = bench.filters.as_ref()?;
    if over.widget != widget::BUTTON.0 {
        return None;
    }
    // check-text: not player text, text keys
    Some(text.get(match over.item {
        SEARCH => "hint.bench_search",
        CAN_MAKE => match (filters.patients, filters.can_make.lit) {
            (false, false) => "hint.can_make",
            (false, true) => "hint.can_make_off",
            (true, false) => "hint.can_treat",
            (true, true) => "hint.can_treat_off",
        },
        ORDER => "hint.order",
        METAL => "hint.metal",
        USES => "hint.uses",
        CLEAR => "hint.clear",
        _ => return None,
    }))
}
