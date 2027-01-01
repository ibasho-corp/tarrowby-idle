//! Traps on the fight page (ticket 0737): which kind is set and for which foes, a menu
//! each, and what one does, said by one place ([`does`]) for the menu, a recipe's
//! sheet, the bank's, the Almanac and the foe that is in one.

use rules::combat::FightCmd;
use rules::combat::threat::Threat;
use rules::combat::trap::{self, Caught};
use rules::content::Content;
use rules::content::kinds::item::TrapDef;
use rules::ids::{CreatureId, ItemId, PrefixId};
use rules::units::Ql;
use rules::{Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::almanac::Entry;
use super::bench_list::BenchMenu;
use super::need::{self, NeedView, Want};
use super::workbench::MenuView;
use super::{gear_facts, item_name};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// The `BUTTON` items of the two, beside the fight's own (`pages::combat`).
pub mod item {
    /// Opens the menu of kinds.
    pub const KIND: u32 = 24;
    /// Opens the menu of foes.
    pub const FROM: u32 = 25;
}

/// The foes a trap may be set for, as the menu lists them.
const FROM: [Threat; 4] = [Threat::Easy, Threat::Fair, Threat::Hard, Threat::Deadly];

/// A row of the menu of kinds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KindRow {
    /// What it sets; none: no trap.
    #[serde(skip)]
    pub item: Option<ItemId>,
    /// Its icon.
    pub icon: Option<IconRef>,
    /// Its name.
    pub name: String,
    /// What it does at its quality.
    pub does: String,
    /// Its quality and band.
    pub ql: Option<(String, u8)>,
    /// How many are left.
    pub count: String,
    /// Whether it is the one set.
    pub lit: bool,
}

/// The menu of kinds, open.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KindMenu {
    /// No trap, then each kind held.
    pub rows: Vec<KindRow>,
    /// The way to where they are made: the row after them.
    pub make: String,
    /// Where that goes.
    #[serde(skip)]
    pub way: Option<Intent>,
}

/// The trap slot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TrapsView {
    /// The icon of the kind set.
    pub icon: Option<IconRef>,
    /// Its name, or that there is none.
    pub name: String,
    /// How many are left of it.
    pub left: Option<String>,
    /// Whether it is set and all are used up.
    pub out: bool,
    /// Its name and what it does, for the hint.
    pub does: String,
    /// Where traps are made, while there are none at all.
    pub lack: Option<NeedView>,
    /// For which foes, in words.
    pub from: String,
    /// The menu of kinds, while it is open.
    pub kinds: Option<KindMenu>,
    /// The menu of foes, while it is open.
    pub foes: Option<MenuView>,
}

/// The trap a foe is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CaughtView {
    /// What it does to the foe now (`Snared: 14% slower`).
    pub words: String,
    /// Its page of the Almanac.
    #[serde(skip)]
    pub leads: Entry,
}

/// A trap's wounds, its share or its swings, as text: the `n` of each text of it.
fn number(def: TrapDef, fmt: &Fmt) -> String {
    match def {
        TrapDef::Wounds(ql) => fmt.ql(ql.0),
        // Whole ones: a tenth of a percent is seen by nobody.
        TrapDef::Takes(share) | TrapDef::Slows(share) => {
            gear_facts::share(i64::from(share.0.div_ceil(100) * 100), fmt)
        }
        TrapDef::Misses(n) => fmt.count(i64::from(n)),
    }
}

/// `def` in the text of its wounds, its slowing, its misses or a single one, with the name
/// of the trap for those that say it.
fn say(def: TrapDef, keys: [&str; 4], name: &str, text: &Text<'_>, fmt: &Fmt) -> String {
    let key = match def {
        // What it does to one foe is always wounds.
        TrapDef::Takes(_) => "trap.takes",
        TrapDef::Wounds(_) => keys[0],
        TrapDef::Slows(_) => keys[1],
        TrapDef::Misses(1) => keys[3],
        TrapDef::Misses(_) => keys[2],
    };
    let n = number(def, fmt);
    let words = [("n", &n as _), ("item", &name as _)];
    text.ctx().text_with(key, &words)
}

/// What a trap that does `def` does at quality `ql`, in a few words.
pub fn does(def: TrapDef, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> String {
    said(trap::does(def, ql), text, fmt)
}

/// `does` in a few words.
// check-text: not a data name, text keys
fn said(does: TrapDef, text: &Text<'_>, fmt: &Fmt) -> String {
    let keys = [
        "trap.wounds",
        "trap.slows",
        "trap.misses",
        "trap.misses.one",
    ];
    say(does, keys, "", text, fmt)
}

/// The trap `caught` a foe is in; none for a net that is torn.
// check-text: not a data name, text keys
pub fn caught(caught: Caught, text: &Text<'_>, fmt: &Fmt) -> Option<CaughtView> {
    let keys = [
        "trap.on.wounds",
        "trap.on.slows",
        "trap.on.misses",
        "trap.on.misses.one",
    ];
    (caught.does != TrapDef::Misses(0)).then(|| CaughtView {
        words: say(caught.does, keys, "", text, fmt),
        leads: Entry::Item(caught.item),
    })
}

/// The combat log's line of a foe that walked into a trap of kind `item`.
// check-text: not a data name, text keys
pub fn logged(
    content: &Content,
    (item, does): (ItemId, TrapDef),
    text: &Text<'_>,
    fmt: &Fmt,
) -> String {
    let keys = [
        "trap.log.wounds",
        "trap.log.slows",
        "trap.log.misses",
        "trap.log.misses.one",
    ];
    let name = item_name(content, item, text);
    say(does, keys, &name, text, fmt)
}

/// The text key of what a trap is set for.
// check-text: not player text, text keys
const fn from_key(from: Threat) -> &'static str {
    match from {
        Threat::Easy => "trap.from.easy",
        Threat::Fair => "trap.from.fair",
        Threat::Hard => "trap.from.hard",
        Threat::Deadly => "trap.from.deadly",
    }
}

/// The trap slot of `sim`'s fighter, and what each trap does to `foe`, the creature in
/// view; none in a game without traps.
pub fn build(
    sim: &Sim,
    ui: &UiState,
    foe: Option<(CreatureId, Option<PrefixId>)>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<TrapsView> {
    let (content, world) = (&sim.content, &sim.world);
    let want = Want::traps(content)?;
    let set = world.hunt.traps;
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let kinds = content.items.iter().filter_map(|(id, def)| {
        let (def, held) = (def.trap?, trap::of(world, id));
        (held.is_some() || set.item == Some(id)).then_some((id, def, held.map(|(_, ql)| ql)))
    });
    // A kind after the other, the best metal last.
    let mut kinds: Vec<_> = kinds.collect();
    kinds.sort_by_key(|(_, def, _)| match *def {
        TrapDef::Takes(share) => (0, share.0),
        TrapDef::Wounds(ql) => (0, ql.0),
        TrapDef::Slows(share) => (1, share.0),
        TrapDef::Misses(n) => (2, n),
    });
    let row = |(id, def, ql): (ItemId, TrapDef, Option<Ql>)| KindRow {
        item: Some(id),
        icon: Some(IconRef::new(content.items.get(id).icon.clone())),
        name: item_name(content, id, text),
        does: ql.map_or_default(|ql| {
            let does = trap::does(def, ql);
            said(
                foe.map_or(does, |foe| trap::to(content, does, foe)),
                text,
                fmt,
            )
        }),
        ql: ql.map(|ql| (fmt.ql(ql.0), ql_band(ql.0))),
        count: count(trap::many(world, id)),
        lit: set.item == Some(id),
    };
    let own: Vec<KindRow> = kinds.into_iter().map(row).collect();
    let make = need::plain(sim, want, true, text);
    let now = own.iter().find(|row| row.lit);
    let mut view = TrapsView {
        icon: now.and_then(|row| row.icon.clone()),
        name: match now {
            // check-text: not a data name, the row's own words
            Some(row) => row.name.clone(),
            None if own.is_empty() => text.get("trap.no_traps"),
            None => text.get("trap.none"),
        },
        left: now.map(|row| row.count.clone()),
        out: now.is_some_and(|row| row.ql.is_none()),
        does: now.map_or_default(|KindRow { name, does, .. }| match does.as_str() {
            "" => name.clone(),
            does => format!("{name}: {does}"),
        }),
        lack: own.is_empty().then(|| make.clone()),
        from: text.get(from_key(set.from)),
        ..TrapsView::default()
    };
    match ui.bench.menu {
        Some(BenchMenu::Trap) => {
            let none = KindRow {
                name: text.get("trap.none"),
                lit: set.item.is_none(),
                ..KindRow::default()
            };
            view.kinds = Some(KindMenu {
                rows: std::iter::once(none).chain(own).collect(),
                make: text.get("trap.make"),
                way: need::way(sim, want.to_get(sim)),
            });
        }
        Some(BenchMenu::TrapFrom) => {
            let rows = FROM.map(|from| ButtonView {
                label: text.get(from_key(from)),
                enabled: true,
                lit: from == set.from,
            });
            view.foes = Some(MenuView {
                under: item::FROM,
                rows: rows.into(),
                ..MenuView::default()
            });
        }
        _ => {}
    }
    Some(view)
}

/// What the pointer asks of the slot and its menus; `None` when it isn't theirs. An open
/// menu takes the page's click that closes it, and is shut once its slot is gone.
pub fn input(
    view: Option<&TrapsView>,
    ui: &mut UiState,
    pointer: &PointerInput,
) -> Option<Vec<Intent>> {
    let Some(view) = view else {
        if let Some(BenchMenu::Trap | BenchMenu::TrapFrom) = ui.bench.menu {
            ui.bench.menu = None;
        }
        return None;
    };
    let on = |w| pointer.clicked.filter(|hit| hit.widget == w);
    let row = on(widget::MODAL).and_then(|hit| usize::try_from(hit.item).ok());
    let run = |command| Intent::Run(Command::Fight(command));
    let asked = match ui.bench.menu {
        Some(BenchMenu::Trap) => view.kinds.as_ref().zip(row).and_then(|(menu, n)| {
            let kind = menu.rows.get(n);
            let make = || menu.way.clone().filter(|_| n == menu.rows.len());
            kind.map(|row| run(FightCmd::Trap(row.item))).or_else(make)
        }),
        Some(BenchMenu::TrapFrom) => {
            let from = row.and_then(|n| FROM.get(n));
            from.map(|from| run(FightCmd::TrapFrom(*from)))
        }
        _ => {
            ui.bench.menu = Some(match on(widget::BUTTON)?.item {
                item::KIND => BenchMenu::Trap,
                item::FROM => BenchMenu::TrapFrom,
                _ => return None,
            });
            return Some(Vec::new());
        }
    };
    if pointer.clicked.is_some() || pointer.released {
        ui.bench.menu = None;
    }
    Some(asked.into_iter().collect())
}
