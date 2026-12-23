//! Which quality a craft uses (ticket 0380): a small button that says it
//! (`Best first`, `Worst first`, `Only 40-59`) and its menu, one for every
//! page a craft's materials are shown on. Each craft remembers its own
//! (`PlaySettings::picks`).

use rules::content::Content;
use rules::content::kinds::action::{ActionKind, Input};
use rules::improve;
use rules::settings::{SettingCmd, picks};
use rules::state::Pick;
use rules::units::Band;
use rules::{ActionId, Command, ItemId, Sim, TagId};
use serde::Serialize;

use super::bench_list::BenchMenu;
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use shuyi::ui::input::PointerInput;

/// The button's `BUTTON` item, on every page.
pub const ITEM: u32 = 90;

/// The button, and its menu while it is open.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PickView {
    /// The craft.
    #[serde(skip)]
    pub action: u16,
    /// What it uses now.
    pub label: String,
    /// Whether the player chose it.
    pub chosen: bool,
    /// The menu's rows; none while it is shut.
    pub menu: Vec<PickRow>,
}

/// A row of the menu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PickRow {
    /// What it picks.
    #[serde(skip)]
    pub pick: Pick,
    /// The same in words.
    pub label: String,
    /// The quality band, for one band only.
    pub band: Option<u8>,
    /// How many units there are of it.
    pub held: String,
    /// Whether it is the one chosen.
    pub lit: bool,
}

/// `band` as its points (`40-59`).
pub fn band_name(band: Band) -> String {
    let (from, to) = band.points();
    format!("{from}-{to}")
}

/// `pick` in words.
// check-text: not a data name, text keys
pub fn words(pick: Pick, text: &Text<'_>) -> String {
    match pick {
        Pick::Best => text.get("pick.best"),
        Pick::Worst => text.get("pick.worst"),
        Pick::Only(band) => {
            let words = [("band", &band_name(band) as _)];
            text.ctx().text_with("pick.only", &words)
        }
    }
}

/// The items `action` can take: of an upgrade, what its steps use.
fn materials(sim: &Sim, action: ActionId) -> Vec<ItemId> {
    let content: &Content = &sim.content;
    let def = content.actions.get(action);
    let of = |tag: TagId| {
        content
            .items_with_tag
            .get(&tag)
            .cloned()
            .unwrap_or_default()
    };
    let mut all: Vec<ItemId> = if def.kind == ActionKind::Improve {
        improve::materials(content, action)
            .into_iter()
            .flat_map(of)
            .collect()
    } else {
        let inputs = rules::projects::inputs(content, &sim.world, def).iter();
        inputs
            .flat_map(|input| match input {
                Input::Item { item, .. } => vec![*item],
                Input::Tag { tag, .. } => of(*tag),
            })
            .collect()
    };
    all.sort_unstable();
    all.dedup();
    all
}

/// How many units of `item` there are for `pick`.
pub fn held(sim: &Sim, item: ItemId, pick: Pick) -> u64 {
    let bank = &sim.world.bank;
    let stacks = bank.stacks_of(item).filter(|(_, stack)| !stack.locked);
    let stacks = stacks.map(|(_, stack)| stack.count_of(pick));
    let fits = |ql: rules::Ql| !matches!(pick, Pick::Only(only) if only != ql.band());
    let single = bank.instances.values();
    let single = single
        .filter(|i| i.item == item && !i.locked && fits(i.ql))
        .count();
    stacks.sum::<u64>() + u64::try_from(single).unwrap_or(0)
}

/// The button of `action`, if the player chooses what it uses.
pub fn build(
    sim: &Sim,
    ui: &UiState,
    action: ActionId,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<PickView> {
    if !picks(&sim.content, action) {
        return None;
    }
    let now = sim.world.settings.pick(action);
    let row = |pick: Pick, band, held| PickRow {
        pick,
        label: words(pick, text),
        band,
        held,
        lit: pick == now,
    };
    let menu = if ui.bench.menu == Some(BenchMenu::Quality) {
        let items = materials(sim, action);
        let bands = Band::ALL.into_iter().filter_map(|band| {
            let pick = Pick::Only(band);
            let units: u64 = items.iter().map(|&i| held(sim, i, pick)).sum();
            // The one chosen stays when there is none left of it.
            let many = fmt.count(i64::try_from(units).unwrap_or(i64::MAX));
            (units > 0 || pick == now).then(|| row(pick, Some(band.0), many))
        });
        let first = [Pick::Best, Pick::Worst].map(|pick| row(pick, None, String::new()));
        first.into_iter().chain(bands).collect()
    } else {
        Vec::new()
    };
    Some(PickView {
        action: action.0,
        label: words(now, text),
        chosen: now != Pick::Best,
        menu,
    })
}

/// What the pointer asks of the button and its menu; `None` when it isn't
/// theirs. An open menu takes the page's click that closes it.
pub fn input(
    view: Option<&PickView>,
    ui: &mut UiState,
    pointer: &PointerInput,
) -> Option<Vec<Intent>> {
    let view = view?;
    let on = |w| pointer.clicked.filter(|hit| hit.widget == w);
    if ui.bench.menu == Some(BenchMenu::Quality) {
        let n = on(widget::MODAL).and_then(|hit| usize::try_from(hit.item).ok());
        let row = n.and_then(|n| view.menu.get(n));
        if pointer.clicked.is_some() || pointer.released {
            ui.bench.menu = None;
        }
        let set = row.map(|row| {
            let action = ActionId(view.action);
            let pick = row.pick;
            Intent::Run(Command::Setting(SettingCmd::Pick { action, pick }))
        });
        return Some(set.into_iter().collect());
    }
    on(widget::BUTTON).filter(|hit| hit.item == ITEM)?;
    ui.bench.menu = Some(BenchMenu::Quality);
    Some(Vec::new())
}
