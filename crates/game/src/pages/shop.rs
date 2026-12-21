//! The shop page (architecture §13.6, ticket 0406): each shop of the
//! content as a tab, its offers as rows with their price, how much it
//! grows with each purchase and how many are left; a click on an offer
//! opens its quantity picker (1, 10, 100, the most that can be bought),
//! which shows the whole price and buys.
//!
//! The keys: Up and Down over the offers, `Confirm` opens the picker;
//! in it Left and Right over its buttons, `Confirm` presses one, `Cancel`
//! closes it. The picker is drawn by the page itself, as the bank's item
//! menu is (the shell's modal layer, ticket 0405, wasn't on its base).

use rules::content::kinds::shop::{Give, Offer};
use rules::refusal::Refusal;
use rules::shop::{ShopCmd, fits, left, price_at, total_price};
use rules::units::Mult;
use rules::{Command, ShopId, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use crate::fmt::Fmt;
use crate::shell::focus::Focus;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::stages::Action;
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// The picker's count buttons, then Buy and Cancel.
pub const COUNTS: [u32; 3] = [1, 10, 100];
/// The picker's Max button's place.
pub const MAX: u8 = 3;
/// The picker's Buy button's place.
pub const BUY: u8 = 4;
/// The picker's Cancel button's place.
pub const CANCEL: u8 = 5;
/// The most the Max button picks.
const MOST: u32 = 9_999;

/// The shop page's own state in the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShopUi {
    /// The open picker: its offer, the count picked and its focused
    /// button.
    pub pick: Option<(u16, u32, u8)>,
}

/// A tab: one shop.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ShopTab {
    /// The shop's id.
    pub id: String,
    /// Its name.
    pub label: String,
}

/// One offer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct OfferView {
    /// What it gives, in words.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// The next purchase's price.
    pub price: String,
    /// How much each purchase multiplies the price by, when it grows.
    pub growth: Option<String>,
    /// Bought of its limit, when it has one.
    pub stock: Option<String>,
    /// Whether one can be bought now.
    pub enabled: bool,
    /// Why not, if not.
    pub why: Option<String>,
    /// The keys are on it.
    pub focused: bool,
}

/// The open quantity picker.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct QuantityPick {
    /// The offer's place.
    pub offer: u16,
    /// What it gives, in words.
    pub name: String,
    /// The count picked.
    pub count: u32,
    /// The most that can be bought now.
    pub max: u32,
    /// The count and its whole price, in words.
    pub total: String,
    /// 1, 10, 100, Max, Buy, Cancel.
    pub buttons: Vec<ButtonView>,
}

/// The shop's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ShopView {
    /// The shops.
    pub tabs: Vec<ShopTab>,
    /// The shop shown.
    pub tab: u8,
    /// Its offers, in order.
    pub offers: Vec<OfferView>,
    /// The purse, as text.
    pub coins: String,
    /// The open picker.
    pub pick: Option<QuantityPick>,
}

/// A multiplier in words: its whole part and up to four decimals,
/// trailing zeros cut (`1.5`, `2`).
fn mult_text(m: Mult, fmt: &Fmt) -> String {
    let whole = m.0 / Mult::SCALE;
    let frac = format!("{:04}", m.0 % Mult::SCALE);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}{}{frac}", fmt.decimal())
    }
}

/// The most of `offer` the world can buy now, at most [`MOST`].
pub fn most(sim: &Sim, shop: ShopId, place: u16, offer: &Offer) -> u32 {
    let world = &sim.world;
    let bought = world.shops.count(shop, place);
    let mut hi = left(world, offer, bought).unwrap_or(MOST).min(MOST);
    if let Give::Item { item, .. } = offer.give
        && !sim.content.items.get(item).stack
    {
        let free = world.bank.slots.saturating_sub(world.bank.used());
        hi = hi.min(u32::from(free));
    }
    if !fits(&sim.content, world, offer, 1) {
        return 0;
    }
    // The price only grows with the count: the most it can pay for.
    let mut lo = 0;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if total_price(offer, bought, mid) <= world.coins {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// What `offer` gives, in words.
fn give_name(sim: &Sim, offer: &Offer, text: &Text<'_>, fmt: &Fmt) -> (String, IconRef) {
    let ctx = text.ctx();
    match &offer.give {
        Give::Item { item, ql } => {
            let def = sim.content.items.get(*item);
            let name = text.get(&format!("item.{}", def.id));
            (
                ctx.text_with("shop.item", &[("item", &name), ("ql", &fmt.ql(ql.0))]),
                IconRef::new(def.icon.clone()),
            )
        }
        Give::BankSlots(n) => (
            ctx.text_with("shop.bank_slots", &[("count", n)]),
            IconRef::new(format!("page.{}", crate::shell::intent::PageRef::Bank.id())),
        ),
        Give::Upgrade(id) => (
            text.get(&format!("upgrade.{id}")),
            IconRef::new(format!("upgrade.{id}")),
        ),
    }
}

/// Why `offer` can't be bought once now, if it can't.
fn why_not(sim: &Sim, shop: ShopId, place: u16, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let cmd = Command::Shop(ShopCmd::Buy {
        shop,
        offer: place,
        count: 1,
    });
    let refusal = shuyi::core::TurnRules::check(sim, &cmd).err()?;
    let ctx = text.ctx();
    Some(match refusal {
        Refusal::NotEnoughCoins { need } => {
            ctx.text_with("shop.need", &[("coins", &fmt.coins(need.0))])
        }
        Refusal::BankFull => text.get("shop.bank_full"),
        Refusal::Locked(_) => text.get("shop.locked"),
        Refusal::Rule(key) => text.get(key),
        _ => text.get("shop.unavailable"),
    })
}

/// The shop of `sim`'s world as the player looks at it.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> ShopView {
    let content = &sim.content;
    let shops = content.shops.len();
    let tab = ui
        .tab()
        .min(u8::try_from(shops.saturating_sub(1)).unwrap_or(0));
    let shop = ShopId(u16::from(tab));
    let tabs = content
        .shops
        .iter()
        .map(|(_, s)| ShopTab {
            id: s.id.clone(),
            label: text.get(&format!("shop.{}", s.id)),
        })
        .collect();
    let ctx = text.ctx();
    let focus = match ui.focus {
        Focus::Body(i) => Some(i),
        _ => None,
    };
    let defs: &[Offer] = if shops == 0 {
        &[]
    } else {
        &content.shops.get(shop).offers
    };
    let offers = (0u16..)
        .zip(defs)
        .map(|(place, offer)| {
            let bought = sim.world.shops.count(shop, place);
            let (name, icon) = give_name(sim, offer, text, fmt);
            let why = why_not(sim, shop, place, text, fmt);
            OfferView {
                name,
                icon,
                price: fmt.coins(price_at(offer, bought).0),
                growth: (offer.growth != Mult::ONE).then(|| {
                    ctx.text_with("shop.growth", &[("mult", &mult_text(offer.growth, fmt))])
                }),
                stock: offer.limit.map(|limit| {
                    ctx.text_with("shop.stock", &[("bought", &bought), ("limit", &limit)])
                }),
                enabled: why.is_none(),
                why,
                focused: focus == Some(place),
            }
        })
        .collect();
    let pick = ui.shop.pick.and_then(|(place, count, at)| {
        let offer = defs.get(usize::from(place))?;
        let max = most(sim, shop, place, offer);
        let bought = sim.world.shops.count(shop, place);
        let total = total_price(offer, bought, count);
        let mut buttons: Vec<ButtonView> = COUNTS
            .iter()
            .map(|n| ButtonView {
                label: ctx.text_with("shop.times", &[("count", n)]),
                enabled: *n <= max,
                focused: false,
            })
            .collect();
        buttons.push(ButtonView {
            label: ctx.text_with("shop.max", &[("count", &max)]),
            enabled: max > 0,
            focused: false,
        });
        buttons.push(ButtonView {
            label: text.get("shop.buy"),
            enabled: count >= 1 && count <= max,
            focused: false,
        });
        buttons.push(ButtonView {
            label: text.get("shop.cancel"),
            enabled: true,
            focused: false,
        });
        if let Some(b) = buttons.get_mut(usize::from(at)) {
            b.focused = true;
        }
        Some(QuantityPick {
            offer: place,
            name: give_name(sim, offer, text, fmt).0,
            count,
            max,
            total: ctx.text_with(
                "shop.total",
                &[("count", &count), ("coins", &fmt.coins(total.0))],
            ),
            buttons,
        })
    });
    ShopView {
        tabs,
        tab,
        offers,
        coins: fmt.coins(sim.world.coins.0),
        pick,
    }
}

/// Presses picker button `at` of `view`'s open picker.
fn press(view: &ShopView, ui: &mut UiState, at: u8) -> Vec<Intent> {
    let Some(pick) = &view.pick else {
        return Vec::new();
    };
    let enabled = pick.buttons.get(usize::from(at)).is_some_and(|b| b.enabled);
    if !enabled {
        return Vec::new();
    }
    let count = match at {
        BUY => {
            ui.shop.pick = None;
            let shop = ShopId(u16::from(view.tab));
            return vec![Intent::Run(Command::Shop(ShopCmd::Buy {
                shop,
                offer: pick.offer,
                count: pick.count,
            }))];
        }
        CANCEL => {
            ui.shop.pick = None;
            return Vec::new();
        }
        MAX => pick.max,
        n => COUNTS.get(usize::from(n)).copied().unwrap_or(1),
    };
    ui.shop.pick = Some((pick.offer, count, at));
    Vec::new()
}

/// Opens the picker of offer `place`, one picked, on Buy.
fn open(ui: &mut UiState, place: u16) {
    ui.focus = Focus::Body(place);
    ui.shop.pick = Some((place, 1, BUY));
}

/// What the pointer asks of the shop this frame.
pub fn pointer(view: &ShopView, ui: &mut UiState, p: &PointerInput) -> Vec<Intent> {
    let hit = |h: Option<shuyi::ui::frame::Hit>, w| {
        h.filter(|h| h.widget == w)
            .and_then(|h| u16::try_from(h.item).ok())
    };
    if view.pick.is_some() {
        if let Some(at) = hit(p.clicked, widget::MODAL) {
            return press(view, ui, u8::try_from(at).unwrap_or(CANCEL));
        }
        if p.clicked.is_some() {
            ui.shop.pick = None;
        }
        return Vec::new();
    }
    if p.moved
        && let Some(place) = hit(p.over, widget::OFFER)
    {
        ui.focus = Focus::Body(place);
    }
    if let Some(place) = hit(p.clicked, widget::OFFER) {
        open(ui, place);
    }
    match hit(p.clicked, widget::TAB) {
        Some(tab) => vec![Intent::Tab(u8::try_from(tab).unwrap_or(0))],
        None => Vec::new(),
    }
}

/// What `action` asks of the shop while the keys' focus is on it.
pub fn action(view: &ShopView, ui: &mut UiState, action: Action) -> Option<Vec<Intent>> {
    if let Some((place, count, at)) = ui.shop.pick {
        match action {
            Action::LEFT => ui.shop.pick = Some((place, count, at.saturating_sub(1))),
            Action::RIGHT => ui.shop.pick = Some((place, count, (at + 1).min(CANCEL))),
            Action::CONFIRM => return Some(press(view, ui, at)),
            _ => {}
        }
        return Some(Vec::new());
    }
    let len = u16::try_from(view.offers.len()).unwrap_or(0);
    let tabs = u8::try_from(view.tabs.len().max(1)).unwrap_or(1);
    let at = match ui.focus {
        Focus::Body(i) => i,
        _ => 0,
    };
    match action {
        Action::UP => ui.focus = Focus::Body(at.saturating_sub(1)),
        Action::DOWN => ui.focus = Focus::Body((at + 1).min(len.saturating_sub(1))),
        Action::CONFIRM if at < len => open(ui, at),
        Action::NextTab => return Some(vec![Intent::Tab((view.tab + 1) % tabs)]),
        Action::PrevTab => return Some(vec![Intent::Tab((view.tab + tabs - 1) % tabs)]),
        _ => return None,
    }
    Some(Vec::new())
}

/// Closes the picker, if it is open: what `Cancel` does first on the
/// shop. Says whether it did.
pub fn close(ui: &mut UiState) -> bool {
    ui.shop.pick.take().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_multiplier_reads_without_trailing_zeros() {
        let fmt = Fmt::from_text(|key| match key {
            "fmt.decimal" => ".".to_owned(),
            _ => String::new(),
        });
        assert_eq!(mult_text(Mult(15_000), &fmt), "1.5");
        assert_eq!(mult_text(Mult(20_000), &fmt), "2");
        assert_eq!(mult_text(Mult(10_125), &fmt), "1.0125");
    }
}
