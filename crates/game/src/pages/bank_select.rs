//! Many slots of the bank or of the pantry chosen by clicks, to be sold or turned into
//! bundles together (ticket 0735).
//!
//! While the player selects, a click on a slot chooses it instead of telling of it, and
//! the sheet beside the grid shows what is chosen and what it brings. A filter by
//! quality cuts every slot at a whole point: a tray of many copies then shows, and a
//! click chooses, only those meant. What goes and what it pays is the rules' to say
//! (`rules::choice`); nothing goes without the one question.

use std::collections::{BTreeMap, BTreeSet};

use rules::bank_cmd::BankCmd;
use rules::choice::{self, Chosen, Kept, Takes};
use rules::in_use::InUse;
use rules::state::{Activity, Rarity, Way};
use rules::{Command, Holding, ItemId, Ql, Sim, mods};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::{BankView, Fact, Held, RARITIES, SlotId, SlotMark, rarity_names, see};
use super::workbench::MenuView;
use super::{alike, bundles};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::modal::ConfirmOpen;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::ButtonView;

/// The `BUTTON` hit that begins to select, or ends it.
pub const SELECT: u32 = 70;
/// That which chooses all that is shown.
pub const ALL: u32 = 71;
/// That which lets go of everything.
pub const CLEAR: u32 = 72;
/// The first of the three ways to cut by quality ([`Cut::EACH`]).
pub const CUT: u32 = 73;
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

/// How far each button moves the mark.
const STEPS: [i32; 4] = [-10, -1, 1, 10];
/// Where the mark is at first.
const MARK: i32 = 30;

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
    /// Whether the menu of rarities is open.
    pub menu: bool,
}

impl Default for Choosing {
    fn default() -> Choosing {
        Choosing {
            picked: BTreeMap::new(),
            left: BTreeMap::new(),
            cut: Cut::All,
            mark: MARK,
            rarity: None,
            menu: false,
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

    /// Whether some of the bank isn't shown for its quality or its rarity.
    pub fn filters(&self) -> bool {
        self.cut != Cut::All || self.rarity.is_some()
    }

    /// What of each of `all` is shown.
    pub(super) fn parts(&self, sim: &Sim, all: &[Held]) -> Vec<Option<Held>> {
        all.iter().map(|h| self.part(sim, h)).collect()
    }

    /// What of `h` is shown.
    fn part(&self, sim: &Sim, h: &Held) -> Option<Held> {
        if self.rarity.is_some_and(|only| only != h.rarity) {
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

    /// Lets go of what is gone, and of what is locked or in use by now: that stays let
    /// go of when it is free again.
    pub(super) fn settle(&mut self, sim: &Sim, used: &InUse<'_>) {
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
    /// What the next buttons are of.
    pub quality: String,
    /// All qualities, those below the mark, and those from it on; the one shown lit.
    pub cuts: Vec<ButtonView>,
    /// What moves the mark.
    pub steps: Vec<ButtonView>,
    /// The mark.
    pub mark: String,
    /// What the menu's button is of.
    pub rarity: String,
    /// The rarity shown.
    pub only: ButtonView,
    /// The rarities there are, while their menu is open.
    pub menu: Option<MenuView>,
    /// How much is chosen and what it brings.
    pub facts: Vec<Fact>,
    /// What the last lines are of.
    pub left_name: String,
    /// What stays, by why.
    pub left: Vec<Fact>,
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
            // The one that is on already.
            CUT..STEP => nth(&self.cuts, CUT).is_some_and(|cut| cut.lit),
            STEP..=LAST_STEP => nth(&self.steps, STEP).is_some_and(|step| !step.enabled),
            SELL..=BUNDLE => nth(&self.does, SELL).is_some_and(|does| !does.enabled),
            _ => false,
        }
    }

    /// The sheet of `own` in the bank or the pantry that holds `all`, of each of
    /// which `parts` are shown; `shown` is what the tab and the search keep of those.
    pub(super) fn build(
        (sim, used): (&Sim, &InUse<'_>),
        own: &Choosing,
        (all, parts, shown): (&[Held], &[Option<Held>], &[Held]),
        text: &Text<'_>,
    ) -> SelectView {
        let fmt = Fmt::of(text.ctx());
        let button = |label, enabled, lit| ButtonView {
            label,
            enabled,
            lit,
        };
        let mark = own.mark.to_string();
        let cut = |cut: Cut| {
            // check-text: not player text, text keys
            let key = match cut {
                Cut::All => "bank.select.every",
                Cut::Below => "bank.select.below",
                Cut::From => "bank.select.from",
            };
            let label = text.ctx().text_with(key, &[("ql", &mark)]);
            button(label, true, own.cut == cut)
        };
        let step = |by: i32| button(format!("{by:+}"), stepped(own.mark, by) != own.mark, false);
        let every = text.get("bank.select.every");
        let names = rarity_names(text);
        let mut rarities = vec![button(every.clone(), true, own.rarity.is_none())];
        for (rarity, name) in RARITIES.iter().zip(&names) {
            rarities.push(button(name.clone(), true, own.rarity == Some(*rarity)));
        }
        let only = rarities.iter().find(|row| row.lit).cloned();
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
        let mut left = Vec::new();
        // check-text: not player text, text keys
        let keys = [
            "bank.select.locked",
            "bank.select.in_use",
            "bank.select.never",
        ];
        for (n, key) in own.left().into_iter().zip(keys) {
            left.extend((n > 0).then(|| count(key, n)));
        }
        let loose = takes.units - takes.sale.count;
        left.extend((loose > 0).then(|| count("bank.select.loose", loose)));
        SelectView {
            title: text.get("bank.select"),
            all: button(text.get("bank.select.all"), own.more(shown), false),
            clear: button(
                text.get("bank.select.clear"),
                !(own.picked.is_empty() && own.left.is_empty()),
                false,
            ),
            quality: text.get("bank.fact.quality"),
            cuts: Cut::EACH.map(cut).to_vec(),
            steps: STEPS.map(step).to_vec(),
            mark,
            rarity: text.get("bank.select.rarity"),
            only: ButtonView {
                lit: own.rarity.is_some(),
                ..only.unwrap_or_default()
            },
            menu: own.menu.then(|| MenuView {
                under: RARITY,
                rows: rarities,
                locks: Vec::new(),
            }),
            facts,
            left_name: text.get("bank.select.left"),
            left,
            does: vec![
                button(text.get("bank.select.sell"), takes.sale.count > 0, false),
                button(text.get("bank.select.bundle"), takes.bundles > 0, false),
            ],
            chosen,
            shown: shown.iter().map(Held::id).collect(),
        }
    }
}

impl Choosing {
    /// What is chosen of `all`, with how many there are now.
    fn chosen(&self, sim: &Sim, all: &[Held], parts: &[Option<Held>]) -> Vec<Chosen> {
        let mut chosen = Vec::new();
        for (h, part) in all.iter().zip(parts) {
            let id = h.id();
            let Some(&(from, to)) = self.picked.get(&id) else {
                continue;
            };
            // What is shown of it is known already.
            let some = if (from, to) == self.span() && self.rarity.is_none() {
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

/// The mark moved `by` so much.
fn stepped(mark: i32, by: i32) -> i32 {
    (mark + by).clamp(1, 100)
}

/// The question before `chosen` of `own` is sold, or bundled if it isn't `sells`; none when
/// nothing of it would go.
pub fn ask(
    (sim, own): (&Sim, Option<&Choosing>),
    chosen: Vec<Chosen>,
    sells: bool,
    text: &Text<'_>,
) -> Option<ConfirmOpen> {
    let fmt = Fmt::of(text.ctx());
    let (used, better) = (InUse::of(sim), mods::prices(&sim.content, &sim.world));
    let (mut all, mut rare, mut stacks) = (Takes::default(), 0, 0_u64);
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
            stacks += 1;
            going.insert(share.key.item);
        }
        all.add(takes);
    }
    drop(used);
    // check-text: not player text, text keys
    let (goes, title, named, copper) = if sells {
        let sale = all.sale;
        (sale.count, "bank.select.sell_title", sale.count, sale.pays)
    } else {
        let title = "bank.select.bundle_title";
        (all.bundled, title, all.bundles, all.bundles_pay)
    };
    if goes == 0 {
        return None;
    }
    let say = |key: &str, n: u64| {
        let n = bundles::many(&fmt, n);
        text.ctx().text_with(key, &[("count", &n)])
    };
    let left = all.units - goes;
    let mut said = vec![say("bank.select.ask_stacks", stacks)];
    if !sells {
        said.push(say("bank.select.ask_items", goes));
    }
    // check-text: not player text, text keys
    let stays = if sells {
        "bank.select.ask_loose"
    } else {
        "bank.select.ask_left"
    };
    said.extend((rare > 0).then(|| say("bank.select.ask_rare", rare)));
    said.extend((left > 0).then(|| say(stays, left)));
    // check-text: not player text, text keys
    let keys = [
        "bank.select.ask_locked",
        "bank.select.ask_in_use",
        "bank.select.ask_never",
    ];
    let slots = own.map_or([0; 3], Choosing::left).into_iter().zip(keys);
    said.extend(slots.filter(|(n, _)| *n > 0).map(|(n, key)| say(key, n)));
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
        title: say(title, named),
        question: said.join(" "),
        copper: Some(copper.0),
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
            && row <= RARITIES.len()
        {
            choosing.rarity = row.checked_sub(1).map(|row| RARITIES[row]);
            ui.scrolls.remove(&shown);
        }
        if (clicked.is_some() || p.released)
            && let Some(choosing) = ui.room_mut().choosing.as_mut()
        {
            choosing.menu = false;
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
        n @ CUT..STEP => {
            choosing.cut = Cut::EACH[usize::try_from(n - CUT).unwrap_or(0).min(2)];
            ui.scrolls.remove(&shown);
        }
        n @ STEP..RARITY => {
            let by = STEPS[usize::try_from(n - STEP).unwrap_or(0).min(3)];
            choosing.mark = stepped(choosing.mark, by);
            ui.scrolls.remove(&shown);
        }
        RARITY => choosing.menu = true,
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
