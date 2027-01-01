//! Many slots of the bank or of the pantry chosen by clicks, to be sold or turned into
//! bundles together (ticket 0735).
//!
//! While the player selects, a click on a slot chooses it instead of telling of it, and
//! the sheet beside the grid shows what is chosen and what it brings. A filter by
//! quality cuts every slot at a whole point: a tray of many copies then shows, and a
//! click chooses, only those meant. Others keep what is only for selling, what comes from
//! some of the pages ([`super::bank_from`]) and what is of one rarity. What goes and what it pays is the rules' to say
//! (`rules::choice`); nothing goes without the one question.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::choice::{self, Chosen, Kept, Takes};
use rules::in_use::InUse;
use rules::state::{Activity, Rarity, StackKey, Way};
use rules::{Command, Content, Holding, ItemId, Ql, Sim, mods};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::{BankView, Fact, Held, RARITIES, SlotId, SlotMark, rarity_names, see};
use super::bank_from::{Source, Sources};
use super::workbench::MenuView;
use super::{alike, bundles};
use crate::fmt::Fmt;
use crate::shell::amount::{self, Of};
use crate::shell::intent::Intent;
use crate::shell::modal::ConfirmOpen;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, NumberView};

/// The `BUTTON` hit that begins to select, or ends it.
pub const SELECT: u32 = 70;
/// That which chooses all that is shown.
pub const ALL: u32 = 71;
/// That which lets go of everything.
pub const CLEAR: u32 = 72;
/// The button of the menu of the three ways to cut by quality ([`Cut::EACH`]).
pub const QUALITY: u32 = 73;
/// That of the menu of what a thing is good for.
pub const USE: u32 = 74;
/// That of the menu of where it comes from.
pub const FROM: u32 = 75;
/// The first of those that move the mark ([`STEPS`]).
pub const STEP: u32 = 76;
/// The last of those.
const LAST_STEP: u32 = 79;
/// The button of the rarity's menu.
pub const RARITY: u32 = 80;
/// That which sells the choice.
pub const SELL: u32 = 81;
/// That which turns it into bundles.
pub const BUNDLE: u32 = 82;

/// The mark itself, which can be typed.
pub const NUMBER: u32 = 83;

/// How far each button moves the mark.
const STEPS: [i32; 4] = [-10, -1, 1, 10];
/// Where the mark is at first.
const MARK: i32 = 30;
/// The highest it can be.
const MOST_MARK: i32 = 100;

/// Which qualities are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cut {
    /// All of them.
    #[default]
    All,
    /// Those below the mark.
    Below,
    /// Those at the mark and better.
    From,
}

impl Cut {
    /// Each, as their buttons lie.
    const EACH: [Cut; 3] = [Cut::All, Cut::Below, Cut::From];
}

/// What things are good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// For nothing but selling (`Content::only_sold`).
    Selling,
    /// For something else, though it may not be yet.
    Useful,
}

/// What a row of a filter's menu shows: all where it is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Only {
    /// What is good for this.
    Use(Option<Use>),
    /// What comes from here.
    From(Option<Source>),
    /// What is of this rarity.
    Rarity(Option<Rarity>),
    /// What is of these qualities.
    Quality(Cut),
}

/// The qualities meant of a slot: from one up to another.
type Span = (Ql, Ql);

/// All qualities.
const EVERY: Span = (Ql::ZERO, Ql(u32::MAX));

/// What the player has chosen so far, and what the grid shows meanwhile. It isn't saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choosing {
    /// Each slot chosen, with the qualities meant.
    picked: BTreeMap<SlotId, Span>,
    /// What was chosen but can't be, and why.
    left: BTreeMap<SlotId, Kept>,
    cut: Cut,
    /// The quality the slots are cut at.
    mark: i32,
    /// Only what is of this rarity is shown.
    rarity: Option<Rarity>,
    /// Only what is good for this.
    good: Option<Use>,
    /// Only what comes from any of these; everything while there is none.
    from: BTreeSet<Source>,
    /// Where each item comes from, once the page is settled.
    sources: Option<Arc<Sources>>,
    /// The button of the filter whose menu is open.
    pub menu: Option<u32>,
}

impl Default for Choosing {
    fn default() -> Choosing {
        Choosing {
            picked: BTreeMap::new(),
            left: BTreeMap::new(),
            cut: Cut::All,
            mark: MARK,
            rarity: None,
            good: None,
            from: BTreeSet::new(),
            sources: None,
            menu: None,
        }
    }
}

/// The worst first of those in `span`.
const fn way((from, to): Span) -> Way {
    Way {
        best_first: false,
        from,
        to,
    }
}

impl Choosing {
    /// The qualities shown now.
    fn span(&self) -> Span {
        let mark = Ql(self.mark.unsigned_abs() * Ql::SCALE);
        match self.cut {
            Cut::All => EVERY,
            Cut::Below => (Ql::ZERO, mark),
            Cut::From => (mark, Ql(u32::MAX)),
        }
    }

    /// How many of the slots meant are locked, in use and never sold.
    fn left(&self) -> [u64; 3] {
        [Kept::Locked, Kept::InUse, Kept::NeverSold].map(|why| {
            let those = self.left.values().filter(|own| **own == why);
            u64::try_from(those.count()).unwrap_or(u64::MAX)
        })
    }

    /// Whether choosing all that is `shown` would choose any more.
    fn more(&self, shown: &[Held]) -> bool {
        let span = self.span();
        let mut new = shown.iter().map(Held::id);
        new.any(|id| self.picked.get(&id) != Some(&span) && !self.left.contains_key(&id))
    }

    /// Whether some of the bank isn't shown for a filter.
    pub fn filters(&self) -> bool {
        self.cut != Cut::All || self.sorts()
    }

    /// Whether some items or rarities aren't shown at all.
    fn sorts(&self) -> bool {
        self.rarity.is_some() || self.good.is_some() || !self.from.is_empty()
    }

    /// Whether the filters show any of `item` in this `rarity`.
    fn shows(&self, content: &Content, item: ItemId, rarity: Rarity) -> bool {
        let sold = |good| (good == Use::Selling) == content.only_sold.contains(&item);
        let from = |sources: &Arc<Sources>| {
            let mut any = self.from.iter();
            any.any(|&source| sources.gives(source, item))
        };
        self.rarity.is_none_or(|only| only == rarity)
            && self.good.is_none_or(sold)
            && (self.from.is_empty() || self.sources.as_ref().is_some_and(from))
    }

    /// Shows only this from now on; of where things come from, this too or no longer.
    fn show(&mut self, only: Only) {
        match only {
            Only::Use(good) => self.good = good,
            Only::From(None) => self.from.clear(),
            Only::From(Some(source)) => {
                if !self.from.remove(&source) {
                    self.from.insert(source);
                }
            }
            Only::Rarity(rarity) => self.rarity = rarity,
            Only::Quality(cut) => self.cut = cut,
        }
    }

    /// Whether what `only` shows is what is shown now.
    fn is(&self, only: Only) -> bool {
        match only {
            Only::Use(good) => self.good == good,
            Only::From(None) => self.from.is_empty(),
            Only::From(Some(source)) => self.from.contains(&source),
            Only::Rarity(rarity) => self.rarity == rarity,
            Only::Quality(cut) => self.cut == cut,
        }
    }

    /// What of each of `all` is shown.
    pub(super) fn parts(&self, sim: &Sim, all: &[Held]) -> Vec<Option<Held>> {
        all.iter().map(|h| self.part(sim, h)).collect()
    }

    /// What of `h` is shown.
    fn part(&self, sim: &Sim, h: &Held) -> Option<Held> {
        if !self.shows(&sim.content, h.item, h.rarity) {
            return None;
        }
        match self.cut {
            Cut::All => Some(*h),
            _ => h.cut(sim, way(self.span())),
        }
    }

    /// Whether `h`, as it is shown, can be chosen or is.
    pub(super) fn mark(&self, sim: &Sim, used: &InUse<'_>, h: &Held) -> Option<SlotMark> {
        let SlotId { holding, packed } = h.id();
        if choice::kept(sim, used, holding, packed).is_some() {
            return None;
        }
        let Some(&(from, to)) = self.picked.get(&h.id()) else {
            return Some(SlotMark::Open);
        };
        let shown = self.span();
        if from <= shown.0 && shown.1 <= to {
            return Some(SlotMark::Ticked);
        }
        let both = (from.max(shown.0), to.min(shown.1));
        let chosen = h.cut(sim, way(both)).map_or(0, |some| some.count);
        Some(match chosen {
            0 => SlotMark::Open,
            some if some >= h.count => SlotMark::Ticked,
            _ => SlotMark::Partly,
        })
    }

    /// Chooses the bundles made since there were `had`, so that they can be sold next.
    pub fn take_new(&mut self, sim: &Sim, had: &BTreeMap<StackKey, u64>) {
        let new = bundles_of(sim).into_iter();
        let new = new.filter(|(key, n)| had.get(key).is_none_or(|had| n > had));
        let slot = |key| SlotId {
            holding: Holding::Stack(key),
            packed: true,
        };
        self.picked.extend(new.map(|(key, _)| (slot(key), EVERY)));
    }

    /// Lets go of what is gone, and of what is locked or in use by now: that stays let
    /// go of when it is free again. `sources` says where things come from, asked once.
    pub(super) fn settle(
        &mut self,
        sim: &Sim,
        used: &InUse<'_>,
        sources: impl FnOnce() -> Sources,
    ) {
        self.sources.get_or_insert_with(|| Arc::new(sources()));
        let bank = &sim.world.bank;
        let there = |slot: &SlotId| match slot.holding {
            Holding::Stack(key) if slot.packed => bank.bundles.contains_key(&key),
            Holding::Stack(key) => {
                bank.stack(key).is_some()
                    || bank.instances.copies_of(key.item, key.rarity).is_some()
            }
            Holding::Instance(id) => bank.instances.contains_key(&id),
        };
        let why = |slot: &SlotId| choice::kept(sim, used, slot.holding, slot.packed);
        self.left
            .retain(|slot, kept| there(slot) && why(slot) == Some(*kept));
        let Choosing { picked, left, .. } = self;
        picked.retain(|slot, _| {
            let kept = why(slot);
            left.extend(kept.map(|kept| (*slot, kept)));
            kept.is_none() && there(slot)
        });
    }
}

/// The button that begins to select, or while the player is `selecting` ends it.
pub(super) fn button(selecting: bool, text: &Text<'_>) -> ButtonView {
    ButtonView {
        label: text.get(["bank.select", "bank.select.done"][usize::from(selecting)]),
        enabled: true,
        lit: selecting,
    }
}

/// A filter on the sheet: a menu, and what it is of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FilterView {
    /// Its name.
    pub name: String,
    /// What it shows, lit unless that is all.
    pub shows: ButtonView,
    /// The icons of what it shows, before its words: as many as there is room for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<IconRef>,
    /// The `BUTTON` item that opens its menu.
    pub opens: u32,
}

/// The sheet of what is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SelectView {
    /// Its title.
    pub title: String,
    /// Chooses all that is shown.
    pub all: ButtonView,
    /// Lets go of everything.
    pub clear: ButtonView,
    /// What cuts down the grid.
    pub filters: Vec<FilterView>,
    /// What moves the mark, while the quality is cut at it.
    pub steps: Vec<ButtonView>,
    /// The mark, while the quality is cut at it: it can be typed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<NumberView>,
    /// What the filter whose menu is open can show.
    pub menu: Option<MenuView>,
    /// The same, for a click.
    #[serde(skip)]
    pub rows: Vec<Only>,
    /// How much is chosen and what it brings.
    pub facts: Vec<Fact>,
    /// What the last lines are of.
    pub left_name: String,
    /// What stays, by why.
    pub left: Vec<Fact>,
    /// Why Sell is dimmed, while something is chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Sells it, and turns it into bundles.
    pub does: Vec<ButtonView>,
    /// What is chosen, for the command.
    #[serde(skip)]
    pub chosen: Vec<Chosen>,
    /// Every slot shown, also those out of sight.
    #[serde(skip)]
    pub shown: Vec<SlotId>,
}

impl SelectView {
    /// Whether a click on the page's button `item` does nothing now.
    pub fn off(&self, item: u32) -> bool {
        let nth = |all: &[ButtonView], from: u32| {
            let at = usize::try_from(item - from).ok();
            at.and_then(|at| all.get(at)).cloned()
        };
        match item {
            ALL => !self.all.enabled,
            CLEAR => !self.clear.enabled,
            STEP..=LAST_STEP => nth(&self.steps, STEP).is_some_and(|step| !step.enabled),
            SELL..=BUNDLE => nth(&self.does, SELL).is_some_and(|does| !does.enabled),
            _ => false,
        }
    }

    /// The sheet of `own` in the bank or the pantry that holds `all`, of each of
    /// which `parts` are shown; `shown` is what the tab and the search keep of those, and
    /// `in_tab` whether the tab keeps an item.
    pub(super) fn build(
        (sim, ui, used): (&Sim, &UiState, &InUse<'_>),
        own: &Choosing,
        (all, parts, shown): (&[Held], &[Option<Held>], &[Held]),
        (in_tab, pantry): (impl Fn(ItemId) -> bool, bool),
        text: &Text<'_>,
    ) -> SelectView {
        let fmt = Fmt::of(text.ctx());
        let button = |label, enabled, lit| ButtonView {
            label,
            enabled,
            lit,
        };
        let step = |by: i32| button(format!("{by:+}"), stepped(own.mark, by) != own.mark, false);
        let row = |only| button(own.word(&sim.content, only, text), true, own.is(only));
        let filters = own.each(pantry);
        let filters = filters.into_iter().map(|(name, opens, only)| FilterView {
            name: text.get(name),
            icons: match only {
                Only::From(_) => own.icons(&sim.content),
                _ => Vec::new(),
            },
            shows: ButtonView {
                lit: !matches!(
                    only,
                    Only::Use(None)
                        | Only::From(None)
                        | Only::Rarity(None)
                        | Only::Quality(Cut::All)
                ),
                // Beside so many icons their number says enough.
                label: match only {
                    Only::From(_) if own.from.len() > 1 => own.from.len().to_string(),
                    _ => own.word(&sim.content, only, text),
                },
                enabled: true,
            },
            opens,
        });
        let rows = own.menu.map_or_default(|menu| {
            let there = all.iter().map(|h| h.item).filter(|item| in_tab(*item));
            own.rows(menu, &there.collect())
        });
        // A sure material is chosen by a click on its own tray alone.
        let sure = |h: &&Held| rules::rarity::sure::is_sure(&sim.content, h.item);
        let many: Vec<Held> = shown.iter().filter(|h| !sure(h)).copied().collect();
        let chosen = own.chosen(sim, all, parts);
        let better = mods::prices(&sim.content, &sim.world);
        let mut takes = Takes::default();
        for share in choice::shares(sim, used, &chosen) {
            takes.add(alike::takes(sim, used, &share, better));
        }
        let count = |key: &str, n: u64| Fact::new(text.get(key), bundles::many(&fmt, n));
        let pays = |key: &str, copper: rules::Coins| {
            Fact::price(text.get(key), fmt.coins(copper.0), copper.0)
        };
        let slots = u64::try_from(chosen.len()).unwrap_or(u64::MAX);
        let mut facts = vec![
            count("bank.select.stacks", slots),
            count("bank.select.items", takes.units),
            pays("bank.select.sells", takes.sale.pays),
        ];
        if takes.bundles > 0 {
            facts.push(count("bank.select.bundles", takes.bundles));
            facts.push(pays("bank.select.bundles_sell", takes.bundles_pay));
        }
        let left = stays(own, &takes).into_iter();
        let left = left.map(|(key, n)| count(key, n)).collect();
        SelectView {
            title: text.get("bank.select"),
            all: button(text.get("bank.select.all"), own.more(&many), false),
            clear: button(
                text.get("bank.select.clear"),
                !(own.picked.is_empty() && own.left.is_empty()),
                false,
            ),
            filters: filters.collect(),
            steps: match own.cut {
                Cut::All => Vec::new(),
                Cut::Below | Cut::From => STEPS.map(step).to_vec(),
            },
            mark: own.number(ui),
            menu: own.menu.map(|under| MenuView {
                under,
                rows: rows.iter().map(|only| row(*only)).collect(),
                locks: Vec::new(),
                ticks: Choosing::ticks(under, &rows, &sim.content),
            }),
            rows,
            facts,
            left_name: text.get("bank.select.left"),
            left,
            why: why(&takes).map(|key| text.get(key)),
            does: vec![
                button(text.get("bank.select.sell"), takes.sale.count > 0, false),
                button(text.get("bank.select.bundle"), takes.bundles > 0, false),
            ],
            chosen,
            shown: many.iter().map(Held::id).collect(),
        }
    }
}

impl Choosing {
    /// The mark as a number to type, while the quality is cut at it.
    fn number(&self, ui: &UiState) -> Option<NumberView> {
        let mark = || NumberView::new(self.mark.unsigned_abs(), MOST_MARK.unsigned_abs());
        let mark = (self.cut != Cut::All).then(mark)?;
        Some(amount::shown(ui, Of::Cut, mark))
    }

    /// Each filter: its name's key, its button and what it shows now. In the `pantry` all
    /// is of use.
    // check-text: not player text, text keys
    fn each(&self, pantry: bool) -> Vec<(&'static str, u32, Only)> {
        let good = ("bank.select.use", USE, Only::Use(self.good));
        let others = [
            (
                "bank.select.source",
                FROM,
                Only::From(self.from.first().copied()),
            ),
            ("bank.select.rarity", RARITY, Only::Rarity(self.rarity)),
            ("bank.fact.quality", QUALITY, Only::Quality(self.cut)),
        ];
        let good = (!pantry).then_some(good);
        good.into_iter().chain(others).collect()
    }

    /// What the filter of the button `menu` can show of `there`, all that lies in the tab;
    /// what it shows now is always of it.
    fn rows(&self, menu: u32, there: &BTreeSet<ItemId>) -> Vec<Only> {
        match menu {
            USE => [None, Some(Use::Selling), Some(Use::Useful)]
                .map(Only::Use)
                .to_vec(),
            FROM => {
                let sources = self.sources.as_ref();
                let all = sources.map_or_default(|all| all.some(there, &self.from));
                let all = std::iter::once(None).chain(all.into_iter().map(Some));
                all.map(Only::From).collect()
            }
            RARITY => {
                let all = std::iter::once(None).chain(RARITIES.map(Some));
                all.map(Only::Rarity).collect()
            }
            _ => Cut::EACH.map(Only::Quality).to_vec(),
        }
    }

    /// The icons of where the things shown come from, in the sidebar's order.
    fn icons(&self, content: &Content) -> Vec<IconRef> {
        let sources = self.sources.as_ref();
        let own = sources.map_or_default(|all| all.some(&BTreeSet::new(), &self.from));
        own.into_iter().map(|own| own.icon(content)).collect()
    }

    /// The icons of `rows` of the filter `menu`, if each is ticked by itself.
    fn ticks(menu: u32, rows: &[Only], content: &Content) -> Vec<Option<IconRef>> {
        let icon = |only: &Only| match only {
            Only::From(source) => source.map(|source| source.icon(content)),
            _ => None,
        };
        let rows = rows.iter().filter(|_| menu == FROM);
        rows.map(icon).collect()
    }

    /// What `only` is called.
    fn word(&self, content: &Content, only: Only, text: &Text<'_>) -> String {
        // check-text: not player text, text keys
        let key = match only {
            Only::Use(Some(Use::Selling)) => "bank.select.only_sold",
            Only::Use(Some(Use::Useful)) => "bank.select.useful",
            Only::From(Some(Source::Page(page))) => {
                return text.get(&format!("page.{}", content.pages.get(page).id));
            }
            Only::From(Some(Source::Other)) => "bank.select.other",
            Only::Rarity(Some(rarity)) => {
                let mut names = RARITIES.iter().zip(rarity_names(text));
                let own = names.find(|(own, _)| **own == rarity);
                return own.map_or_default(|(_, name)| name);
            }
            Only::Quality(Cut::Below) => "bank.select.below",
            Only::Quality(Cut::From) => "bank.select.from",
            _ => "bank.select.every",
        };
        let mark = self.mark.to_string();
        text.ctx().text_with(key, &[("ql", &mark)])
    }

    /// What is chosen of `all`, with how many there are now.
    fn chosen(&self, sim: &Sim, all: &[Held], parts: &[Option<Held>]) -> Vec<Chosen> {
        let mut chosen = Vec::new();
        for (h, part) in all.iter().zip(parts) {
            let id = h.id();
            let Some(&(from, to)) = self.picked.get(&id) else {
                continue;
            };
            // What is shown of it is known already.
            let some = if (from, to) == self.span() && !self.sorts() {
                *part
            } else if (from, to) == EVERY {
                Some(*h)
            } else {
                h.cut(sim, way((from, to)))
            };
            chosen.extend(some.map(|some| Chosen {
                what: id.holding,
                packed: id.packed,
                from,
                to,
                count: some.bundles.unwrap_or(some.count),
            }));
        }
        chosen
    }
}

/// The mark moved `by` so much, kept over 0, which only typing gives.
fn stepped(mark: i32, by: i32) -> i32 {
    (mark + by).clamp(mark.min(1), MOST_MARK)
}

/// Cuts the slots at `mark`.
pub fn cut_at(ui: &mut UiState, mark: u32) {
    let mark = i32::try_from(mark).unwrap_or(MOST_MARK).min(MOST_MARK);
    if let Some(own) = &mut ui.room_mut().choosing
        && own.mark != mark
    {
        own.mark = mark;
        ui.scrolls.remove(&ui.page);
    }
}

/// What a sale leaves out of what `takes` tells of: what fills bundles, what is too little for
/// one, and what is worth nothing.
fn unsold(takes: &Takes) -> [u64; 3] {
    let loose = takes.loose();
    let fills = takes.bundled.min(loose);
    [fills, loose - fills, takes.worthless]
}

/// All that `own` leaves out, `takes` being what it comes to: the text key of why, and how
/// many.
// check-text: not player text, text keys
fn stays(own: &Choosing, takes: &Takes) -> Vec<(&'static str, u64)> {
    let keys = [
        "bank.select.locked",
        "bank.select.in_use",
        "bank.select.never",
        "bank.select.loose",
        "bank.select.few",
        "bank.select.worthless",
    ];
    let all = own.left().into_iter().chain(unsold(takes));
    keys.into_iter().zip(all).filter(|(_, n)| *n > 0).collect()
}

/// The text key of why nothing of what `takes` tells of can be sold.
// check-text: not player text, text keys
fn why(takes: &Takes) -> Option<&'static str> {
    if takes.sale.count > 0 {
        return None;
    }
    let keys = [
        "bank.select.why_loose",
        "bank.select.why_few",
        "bank.select.why_worthless",
    ];
    let mut stays = unsold(takes).into_iter().zip(keys);
    stays.find(|(n, _)| *n > 0).map(|(_, key)| key)
}

/// How many bundles `sim` has of each thing.
pub fn bundles_of(sim: &Sim) -> BTreeMap<StackKey, u64> {
    let bank = &sim.world.bank;
    let all = bank.bundles.keys();
    all.map(|&key| (key, bank.bundled(key).0)).collect()
}

/// The question before `chosen` is sold, or bundled if it isn't `sells`; none when
/// nothing of it would go.
pub fn ask(sim: &Sim, chosen: Vec<Chosen>, sells: bool, text: &Text<'_>) -> Option<ConfirmOpen> {
    let fmt = Fmt::of(text.ctx());
    let (used, better) = (InUse::of(sim), mods::prices(&sim.content, &sim.world));
    let (mut all, mut rare) = (Takes::default(), 0);
    let mut going = BTreeSet::new();
    for share in choice::shares(sim, &used, &chosen) {
        let takes = alike::takes(sim, &used, &share, better);
        let goes = if sells {
            takes.sale.count
        } else {
            takes.bundled
        };
        if share.key.rarity != Rarity::Common {
            rare += goes;
        }
        if goes > 0 {
            going.insert(share.key.item);
        }
        all.add(takes);
    }
    drop(used);
    let goes = if sells { all.sale.count } else { all.bundled };
    if goes == 0 {
        return None;
    }
    let line = |key: &str, n: u64| Fact::new(text.get(key), bundles::many(&fmt, n));
    let pays = |key: &str, copper: u64| Fact::price(text.get(key), fmt.coins(copper), copper);
    let [fills, ..] = unsold(&all);
    // What stays is last: the words under the lines are about it.
    let mut facts = Vec::new();
    if sells {
        facts.push(line("bank.select.items", goes));
        facts.extend((rare > 0).then(|| line("bank.select.rare", rare)));
        facts.push(pays("bank.select.sells", all.sale.pays.0));
        facts.extend((fills > 0).then(|| line("bank.select.loose", fills)));
    } else {
        let stays = all.units - goes;
        facts.push(line("bank.select.bundles", all.bundles));
        facts.push(line("bank.select.items", goes));
        facts.extend((rare > 0).then(|| line("bank.select.rare", rare)));
        facts.push(pays("bank.select.bundles_sell", all.bundles_pay.0));
        facts.extend((stays > 0).then(|| line("bank.select.not_bundled", stays)));
    }
    let mut said = Vec::new();
    said.extend((sells && fills > 0).then(|| text.get("bank.select.ask_loose")));
    let command = |chosen| {
        if sells {
            BankCmd::SellMany(chosen)
        } else {
            BankCmd::BundleMany(chosen)
        }
    };
    if let Activity::Working(work) = &sim.world.activity
        && choice::stops_work(sim, &command(chosen.clone()))
    {
        let id = &sim.content.actions.get(work.action).id;
        let name = text.get(&format!("action.{id}"));
        said.push(
            text.ctx()
                .text_with("bank.select.ask_stops", &[("work", &name)]),
        );
    }
    Some(ConfirmOpen {
        title: text.get(if sells {
            "bank.select.sell_title"
        } else {
            "bank.select.bundle_title"
        }),
        facts,
        question: said.join("\n"),
        copper: None,
        yes: text.get(if sells {
            "bank.sell_yes"
        } else {
            "bundle.make_yes"
        }),
        no: text.get(if sells {
            "bank.select.keep"
        } else {
            "bank.select.cancel"
        }),
        then: Intent::RunAll(
            portions(sim, chosen, &going)
                .into_iter()
                .map(|some| Command::Bank(command(some)))
                .collect(),
        ),
    })
}

/// The most qualities of things that go in one frame: what is chosen may have a hundred
/// thousand, and no frame may be missed on the display.
const AT_ONCE: usize = 3_000;
/// How many of those a stack or a thing by itself counts as.
const ONE: usize = 20;

/// `chosen` of the items `going`, in portions that each go in one frame. All of an item
/// goes together, as it is sold and bundled together.
fn portions(sim: &Sim, chosen: Vec<Chosen>, going: &BTreeSet<ItemId>) -> Vec<Vec<Chosen>> {
    let things = &sim.world.bank.instances;
    let mut of: BTreeMap<ItemId, (usize, Vec<Chosen>)> = BTreeMap::new();
    for one in chosen {
        let (item, large) = match one.what {
            Holding::Stack(key) => {
                let copies = things.copies_of(key.item, key.rarity);
                (Some(key.item), copies.map_or(0, BTreeMap::len))
            }
            Holding::Instance(id) => (things.get(&id).map(|own| own.item), 0),
        };
        if let Some(item) = item.filter(|item| going.contains(item)) {
            let own = of.entry(item).or_default();
            own.0 += large + ONE;
            own.1.push(one);
        }
    }
    let (mut all, mut room): (Vec<Vec<Chosen>>, usize) = (Vec::new(), 0);
    for (large, some) in of.into_values() {
        if large > room || all.is_empty() {
            all.push(Vec::new());
            room = AT_ONCE.max(large);
        }
        if let Some(last) = all.last_mut() {
            last.extend(some);
        }
        room -= large;
    }
    all
}

/// What the pointer asks of the choice this frame; none when the click is the page's to
/// take, as on a tab, the search or the order.
pub(super) fn pointer(view: &BankView, ui: &mut UiState, p: &PointerInput) -> Option<Vec<Intent>> {
    let nothing = Some(Vec::new());
    let clicked = p.clicked;
    let on = |w| clicked.filter(|hit| hit.widget == w).map(|hit| hit.item);
    let button = on(widget::BUTTON);
    let Some(select) = &view.select else {
        if button != Some(SELECT) {
            return None;
        }
        let room = ui.room_mut();
        room.choosing = Some(Choosing::default());
        (room.picked, room.packed, room.band) = (None, false, None);
        room.follow.let_go();
        return nothing;
    };
    let shown = ui.page.clone();
    let room = ui.room_mut();
    let choosing = room.choosing.as_mut()?;
    if select.menu.is_some() {
        if let Some(row) = on(widget::MODAL).and_then(|row| usize::try_from(row).ok())
            && let Some(&only) = select.rows.get(row)
        {
            choosing.show(only);
            ui.scrolls.remove(&shown);
        }
        // Where several are ticked it stays until a click elsewhere.
        let inside = clicked
            .or(p.over)
            .is_some_and(|hit| hit.widget == widget::MODAL);
        let stays = select.menu.as_ref().is_some_and(|menu| menu.under == FROM) && inside;
        if (clicked.is_some() || p.released)
            && !stays
            && let Some(choosing) = ui.room_mut().choosing.as_mut()
        {
            choosing.menu = None;
        }
        return nothing;
    }
    let span = choosing.span();
    if let Some(slot) = on(widget::SLOT).and_then(|n| u16::try_from(n).ok()) {
        let slot = view.slot(slot)?;
        if slot.has(SlotMark::Ticked) {
            choosing.picked.remove(&slot.id());
        } else if slot.has(SlotMark::Open) || slot.has(SlotMark::Partly) {
            choosing.picked.insert(slot.id(), span);
        }
        see(ui, slot.seen());
        return nothing;
    }
    match button? {
        SELECT => room.choosing = None,
        ALL => {
            choosing.left.clear();
            let all = select.shown.iter().map(|slot| (*slot, span));
            choosing.picked.extend(all);
        }
        CLEAR => {
            choosing.picked.clear();
            choosing.left.clear();
        }
        n @ STEP..RARITY => {
            let by = STEPS[usize::try_from(n - STEP).unwrap_or(0).min(3)];
            choosing.mark = stepped(choosing.mark, by);
            ui.scrolls.remove(&shown);
        }
        n @ (QUALITY | USE | FROM | RARITY) => choosing.menu = Some(n),
        n @ (SELL | BUNDLE) => {
            let does = select.does.get(usize::from(n == BUNDLE));
            if does.is_some_and(|button| button.enabled) {
                return Some(vec![Intent::AskMany(select.chosen.clone(), n == SELL)]);
            }
        }
        _ => return None,
    }
    nothing
}
