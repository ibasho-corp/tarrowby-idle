//! The shop page (architecture §13.6, ticket 0406): each shop of the
//! content as a tab (one shop is no choice: its name stands alone), its
//! offers as cards with their price, how much it
//! grows with each purchase and how many are left; a click on an offer
//! opens its quantity picker (1, 10, 100, the most that can be bought),
//! which shows the whole price and buys. What is free is taken at once.
//!
//! The picker is drawn by the page itself, as the bank's item menu is (the
//! shell's modal layer, ticket 0405, wasn't on its base); its close mark,
//! its Cancel or a click outside it closes it.

use rules::content::Content;
use rules::content::kinds::action::{ActionDef, ActionKind, Req};
use rules::content::kinds::shop::{Give, Offer};
use rules::ids::{ItemId, ToolKind};
use rules::refusal::Refusal;
use rules::shop::{ShopCmd, fits, left, price_at, total_price};
use rules::state::ImproveStep;
use rules::units::Mult;
use rules::{Command, ShopId, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::need::{self, NeedView};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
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
    /// The open picker: its offer and the count picked.
    pub pick: Option<(u16, u32)>,
}

/// A tab: one shop.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ShopTab {
    /// The shop's id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What opens it, in words, while nothing in it can be bought for want of
    /// a level: it has a padlock.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
}

/// One offer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct OfferView {
    /// Its place among the shop's offers, for the command: what the player
    /// has no use for yet is left out of the view.
    pub place: u16,
    /// What it gives, in words.
    pub name: String,
    /// Its words about it.
    pub about: String,
    /// Its icon.
    pub icon: IconRef,
    /// An item's quality and its band.
    pub ql: Option<(String, u8)>,
    /// The next purchase's price, or that it is free.
    pub price: String,
    /// The same, in copper coins.
    pub copper: u64,
    /// How much each purchase multiplies the price by, when it grows.
    pub growth: Option<String>,
    /// Bought of its limit, when it has one.
    pub stock: Option<String>,
    /// Whether one can be bought now.
    pub enabled: bool,
    /// Why not, if not.
    pub why: Option<String>,
    /// The level it waits for, and where that is raised.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// Whether it waits for a level: it has a padlock.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// The thing's id, for what leads to it; empty for no item.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
    /// The words of its button.
    pub buy: String,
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
    /// The whole price, what is in the purse, and what stays in it.
    pub facts: Vec<Fact>,
    /// Its close mark.
    pub close: String,
    /// 1, 10, 100, Max, Buy, Cancel: the count picked and Buy lit.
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
    /// Its dense id, for its command (not shown).
    #[serde(skip)]
    pub shop: u16,
    /// The words of the shop shown.
    pub about: String,
    /// What an item's quality is called.
    pub quality: String,
    /// Its offers, the free ones first.
    pub offers: Vec<OfferView>,
    /// The purse, as text.
    pub coins: String,
    /// The open picker.
    pub pick: Option<QuantityPick>,
    /// What the road to the trader gives, once a stretch is laid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road: Option<super::roads::RoadTag>,
}

/// The shops, in the order of their tabs.
fn order(sim: &Sim) -> Vec<ShopId> {
    let mut all: Vec<ShopId> = sim.content.shops.names.ids().collect();
    all.sort_by_key(|&shop| (sim.content.shops.get(shop).sort, shop));
    all
}

/// The tab of `shop`.
pub fn tab_of(sim: &Sim, shop: ShopId) -> Option<u8> {
    let at = order(sim).iter().position(|&own| own == shop)?;
    u8::try_from(at).ok()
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

/// The most of `offer` the world can buy now, at most [`MOST`]; one of what
/// is free.
pub fn most(sim: &Sim, shop: ShopId, place: u16, offer: &Offer) -> u32 {
    let world = &sim.world;
    let bought = world.shops.count(shop, place);
    let mut hi = left(world, offer, bought).unwrap_or(MOST).min(MOST);
    if let Give::Item { item, .. } = offer.give
        && !sim.content.items.get(item).stack
    {
        let free = world.bank.free(&sim.content);
        hi = hi.min(u32::from(free));
    }
    if is_free(offer) {
        hi = hi.min(1);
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

/// What an offer gives: its name, its words, its icon, and an item's
/// quality with its band.
struct Given {
    name: String,
    about: String,
    icon: IconRef,
    ql: Option<(String, u8)>,
}

/// What `offer` gives, in words.
fn given(sim: &Sim, offer: &Offer, text: &Text<'_>, fmt: &Fmt) -> Given {
    let ctx = text.ctx();
    match &offer.give {
        Give::Item { item, ql } => {
            let def = sim.content.items.get(*item);
            Given {
                name: text.get(&format!("item.{}", def.id)),
                about: text.get(&format!("item.{}.about", def.id)),
                icon: IconRef::new(def.icon.clone()),
                ql: Some((fmt.ql(ql.0), ql_band(ql.0))),
            }
        }
        Give::BankSlots(n) => Given {
            name: ctx.text_with("shop.bank_slots", &[("count", n)]),
            about: text.get("shop.bank_slots.about"),
            icon: IconRef::new(format!("page.{}", crate::shell::intent::PageRef::Bank.id())),
            ql: None,
        },
        Give::Upgrade(id) => Given {
            name: text.get(&format!("upgrade.{id}")),
            about: String::new(),
            icon: IconRef::new(format!("upgrade.{id}")),
            ql: None,
        },
    }
}

/// Whether the shop shows `offer`: not a tool nothing works with yet, nor a
/// free tool, weapon or shield to a player who has one of its kind.
pub fn shown(sim: &Sim, offer: &Offer) -> bool {
    let Give::Item { item, .. } = offer.give else {
        return true;
    };
    let kind = |item| rules::gear::kind(&sim.content, item);
    let spare = is_free(offer)
        && kind(item).is_some()
        && (sim.world.bank.instances.values()).any(|i| kind(i.item) == kind(item));
    super::has_use(&sim.content, item) && !spare
}

/// What opens the first work for the free tool that `offer` gives, in words,
/// while the player has none: a new world starts with no tool of its kind, and
/// no work that is open uses one. Until then it is not given.
fn waits(sim: &Sim, offer: &Offer, text: &Text<'_>) -> Option<String> {
    let content = &sim.content;
    let Give::Item { item, .. } = offer.give else {
        return None;
    };
    let kind = |item: ItemId| content.items.get(item).tool.as_ref().map(|t| t.kind);
    let own = kind(item).filter(|_| is_free(offer))?;
    let mut given = content.tuning.start.tools.iter();
    if given.any(|&(tool, _)| kind(tool) == Some(own)) {
        return None;
    }
    let works = content.actions.iter().map(|(_, def)| def);
    let asked = works.filter(|def| uses(content, def, own));
    let asked: Vec<&[Req]> = asked.map(|def| &def.requires[..]).collect();
    super::closed::opens_first(sim, asked.into_iter(), text)
}

/// Whether `def` works with a tool of kind `own`, itself or in a step of what
/// it upgrades.
fn uses(content: &Content, def: &ActionDef, own: ToolKind) -> bool {
    let steps = |(profile, skill)| {
        let mut steps = content.improve.get(profile).steps.iter();
        skill == def.skill && steps.any(|s| s.uses == ImproveStep::Tool(own))
    };
    let mut things = content.items.iter().filter_map(|(_, d)| d.improve);
    def.tool.as_ref().is_some_and(|t| t.kind == own)
        || (def.kind == ActionKind::Improve && things.any(steps))
}

/// Whether `offer` costs nothing.
pub fn is_free(offer: &Offer) -> bool {
    price_at(offer, 0).0 == 0
}

/// Why `offer` can't be bought once now, if it can't.
fn why_not(sim: &Sim, shop: ShopId, place: u16, text: &Text<'_>) -> Option<String> {
    let cmd = Command::Shop(ShopCmd::Buy {
        shop,
        offer: place,
        count: 1,
    });
    let refusal = shuyi::core::TurnRules::check(sim, &cmd).err()?;
    Some(match refusal {
        Refusal::NotEnoughCoins { .. } => text.get("shop.need"),
        Refusal::BankFull => text.get("shop.bank_full"),
        Refusal::Locked(_) => super::refusal_text(sim, &refusal, text),
        Refusal::Rule(key) => text.get(key),
        _ => text.get("shop.unavailable"),
    })
}

/// The open quantity picker on the offers `defs` of `shop`.
// check-text: not a data name, the view's words in the player's language
fn picker(
    sim: &Sim,
    ui: &UiState,
    (shop, defs): (ShopId, &[Offer]),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<QuantityPick> {
    let ctx = text.ctx();
    let (place, count) = ui.shop.pick?;
    let offer = defs.get(usize::from(place))?;
    let max = most(sim, shop, place, offer);
    let bought = sim.world.shops.count(shop, place);
    let total = total_price(offer, bought, count);
    let purse = sim.world.coins.0;
    let mut buttons: Vec<ButtonView> = COUNTS
        .iter()
        .map(|n| ButtonView {
            label: ctx.text_with("shop.times", &[("count", n)]),
            enabled: *n <= max,
            lit: *n == count,
        })
        .collect();
    buttons.push(ButtonView {
        label: ctx.text_with("shop.max", &[("count", &max)]),
        enabled: max > 0,
        lit: max > 0 && max == count && !COUNTS.contains(&max),
    });
    buttons.push(ButtonView {
        label: text.get("shop.buy"),
        enabled: count >= 1 && count <= max,
        lit: count >= 1 && count <= max,
    });
    buttons.push(ButtonView {
        label: text.get("shop.cancel"),
        enabled: true,
        lit: false,
    });
    Some(QuantityPick {
        offer: place,
        name: given(sim, offer, text, fmt).name,
        count,
        max,
        facts: vec![
            Fact::price(
                ctx.text_with("shop.total", &[("count", &count)]),
                fmt.coins(total.0),
                total.0,
            ),
            Fact::price(text.get("shop.purse"), fmt.coins(purse), purse),
            Fact::price(
                text.get("shop.after"),
                fmt.coins(purse.saturating_sub(total.0)),
                purse.saturating_sub(total.0),
            ),
        ],
        close: text.get("modal.close"),
        buttons,
    })
}

/// The shop of `sim`'s world as the player looks at it.
// check-text: not a data name, the view's words in the player's language
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> ShopView {
    let content = &sim.content;
    let shops = order(sim);
    let last = shops.len().saturating_sub(1);
    let tab = ui.tab().min(u8::try_from(last).unwrap_or(0));
    let shop = shops.get(usize::from(tab)).copied().unwrap_or(ShopId(0));
    let tabs = shops
        .iter()
        .map(|&s| content.shops.get(s))
        .map(|s| ShopTab {
            id: s.id.clone(),
            label: text.get(&format!("shop.{}", s.id)),
            closed: {
                let asked = s.offers.iter().map(|offer| &offer.requires[..]);
                super::closed::opens_first(sim, asked, text)
            },
        })
        .collect();
    let ctx = text.ctx();
    let defs: &[Offer] = if shops.is_empty() {
        &[]
    } else {
        &content.shops.get(shop).offers
    };
    let mut offers: Vec<OfferView> = (0u16..)
        .zip(defs)
        .filter(|(_, offer)| shown(sim, offer))
        .map(|(place, offer)| {
            let bought = sim.world.shops.count(shop, place);
            let given = given(sim, offer, text, fmt);
            let waits = waits(sim, offer, text);
            let locked = waits.is_some() || sim.first_unmet(&offer.requires).is_some();
            let why = waits.or_else(|| why_not(sim, shop, place, text));
            OfferView {
                place,
                name: given.name,
                about: given.about,
                icon: given.icon,
                ql: given.ql,
                price: if is_free(offer) {
                    text.get("shop.free")
                } else {
                    fmt.coins(price_at(offer, bought).0)
                },
                copper: price_at(offer, bought).0,
                growth: (offer.growth != Mult::ONE).then(|| {
                    ctx.text_with("shop.growth", &[("mult", &mult_text(offer.growth, fmt))])
                }),
                stock: offer.limit.map(|limit| {
                    ctx.text_with("shop.stock", &[("bought", &bought), ("limit", &limit)])
                }),
                enabled: why.is_none(),
                lack: sim
                    .first_unmet(&offer.requires)
                    .and_then(|req| need::lack(sim, &Refusal::Locked(req.clone()), text)),
                why,
                locked,
                item: match offer.give {
                    Give::Item { item, .. } => content.items.get(item).id.clone(),
                    _ => String::new(),
                },
                // check-text: not player text, text keys
                buy: text.get(if is_free(offer) {
                    "shop.take"
                } else {
                    "shop.buy"
                }),
            }
        })
        .collect();
    // The words are the shop's that sells bank slots.
    let mut gives = defs.iter().map(|offer| &offer.give);
    let slots = gives.any(|give| matches!(give, Give::BankSlots(_)));
    // The free things together, before what costs something; those that wait
    // for their work after all.
    offers.sort_by_key(|o| {
        if o.copper > 0 {
            1
        } else {
            2 * u8::from(o.locked)
        }
    });
    let pick = picker(sim, ui, (shop, defs), text, fmt);
    ShopView {
        tabs,
        tab,
        shop: shop.0,
        about: if slots {
            text.get("shop.about")
        } else {
            String::new()
        },
        quality: text.get("shop.quality"),
        offers,
        coins: fmt.coins(sim.world.coins.0),
        pick,
        road: super::roads::tag(sim, &[], text),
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
            let shop = ShopId(view.shop);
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
    ui.shop.pick = Some((pick.offer, count));
    Vec::new()
}

/// Whether the click `p` ends is on the picker's box, off its buttons.
fn on_box(p: &PointerInput) -> bool {
    p.clicked
        .is_some_and(|h| h.widget == widget::MODAL && h.item == crate::shell::modal::hit::BOX)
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
        if p.released && !on_box(p) {
            ui.shop.pick = None;
        }
        return Vec::new();
    }
    if let Some(row) = hit(p.clicked, widget::OFFER)
        && let Some(offer) = view.offers.get(usize::from(row)).filter(|o| !o.locked)
    {
        // What is free costs and loses nothing: it is taken, not asked about.
        if offer.copper == 0 {
            return vec![Intent::Run(Command::Shop(ShopCmd::Buy {
                shop: ShopId(view.shop),
                offer: offer.place,
                count: 1,
            }))];
        }
        ui.shop.pick = Some((offer.place, 1));
    }
    if let Some(road) = super::roads::tag_input(view.road.as_ref(), p) {
        return vec![road];
    }
    match hit(p.clicked, widget::TAB) {
        Some(tab) => vec![Intent::Tab(u8::try_from(tab).unwrap_or(0))],
        None => Vec::new(),
    }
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
