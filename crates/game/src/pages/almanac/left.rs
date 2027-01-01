//! The page of the game the book was opened from (ticket 0734), as it was
//! shown then: the first step of the book's trail, which leads back to it.

use crate::pages::bank::BankUi;
use crate::pages::bench_list::BenchUi;
use crate::pages::grove::GroveUi;
use crate::pages::homestead::HomesteadUi;
use crate::pages::kitchen::KitchenUi;
use crate::pages::plots::FarmUi;
use crate::pages::ranch::RanchUi;
use crate::pages::shop::ShopUi;
use crate::pages::upgrade::UpgradeUi;
use crate::shell::intent::{ModalOpen, PageRef};
use crate::shell::state::UiState;

/// A page of the game as the player left it for the Almanac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftPage {
    /// The page.
    pub page: PageRef,
    tab: Option<u8>,
    first: Option<u16>,
    selection: Option<u16>,
    /// The window over it, and where it was scrolled.
    window: Option<(ModalOpen, u16)>,
    /// Its bank or pantry.
    room: BankUi,
    bench: BenchUi,
    kitchen: KitchenUi,
    farm: FarmUi,
    grove: GroveUi,
    ranch: RanchUi,
    shop: ShopUi,
    homestead: HomesteadUi,
    upgrade: UpgradeUi,
}

impl LeftPage {
    /// The page `ui` shows; none for the Almanac itself.
    pub fn of(ui: &UiState) -> Option<LeftPage> {
        if ui.page == PageRef::Almanac {
            return None;
        }
        // Those that show things; the others are done with once they close.
        let lists = |window: &&ModalOpen| {
            let shown = &**window;
            matches!(
                shown,
                ModalOpen::Uses(_)
                    | ModalOpen::Allow(..)
                    | ModalOpen::OneOf(_)
                    | ModalOpen::Fuel(_)
                    | ModalOpen::Tool(_)
            )
        };
        let window = ui.modal.as_ref().filter(lists);
        Some(LeftPage {
            page: ui.page.clone(),
            tab: ui.tabs.get(&ui.page).copied(),
            first: ui.scrolls.get(&ui.page).copied(),
            selection: ui.selection.get(&ui.page).copied(),
            window: window.map(|window| (window.clone(), ui.modal_scroll)),
            room: ui.room().clone(),
            bench: ui.bench.clone(),
            kitchen: ui.kitchen.clone(),
            farm: ui.farm.clone(),
            grove: ui.grove,
            ranch: ui.ranch.clone(),
            shop: ui.shop.clone(),
            homestead: ui.homestead.clone(),
            upgrade: ui.upgrade.clone(),
        })
    }

    /// Shows the page in `ui` as it was. What was picked on other pages since
    /// stays.
    pub fn back(mut self, ui: &mut UiState) {
        let page = self.page;
        ui.aim = None;
        ui.notice = None;
        put(&mut ui.tabs, &page, self.tab);
        put(&mut ui.scrolls, &page, self.first);
        put(&mut ui.selection, &page, self.selection);
        let mut picked = std::mem::take(&mut ui.bench.picked);
        picked.retain(|(of, _), _| *of != page);
        let own = std::mem::take(&mut self.bench.picked).into_iter();
        picked.extend(own.filter(|((of, _), _)| *of == page));
        ui.bench = self.bench;
        ui.bench.picked = picked;
        // Scrolled as it was, not to what is picked.
        ui.bench.reveal = false;
        ui.bench.pressed = None;
        ui.bench.menu = None;
        ui.bench.search.typing = None;
        ui.page = page;
        let room = ui.room_mut();
        room.search.query = self.room.search.query;
        (room.picked, room.packed, room.band) =
            (self.room.picked, self.room.packed, self.room.band);
        ui.kitchen = self.kitchen;
        ui.farm = self.farm;
        ui.grove = self.grove;
        ui.ranch = self.ranch;
        ui.shop = self.shop;
        ui.homestead = self.homestead;
        ui.upgrade = self.upgrade;
        if let Some((window, scroll)) = self.window {
            ui.open(window);
            ui.modal_scroll = scroll;
        }
    }
}

/// Keeps `value` for `page`, or nothing.
fn put<T>(of: &mut std::collections::BTreeMap<PageRef, T>, page: &PageRef, value: Option<T>) {
    match value {
        Some(value) => of.insert(page.clone(), value),
        None => of.remove(page),
    };
}
