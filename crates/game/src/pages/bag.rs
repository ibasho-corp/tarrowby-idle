//! The medicine bag's body (ticket 0342): what is used by itself of each
//! kind of cure, a list to pick from, and the wounds a dressing is used at.
//!
//! Each kind has a column: the one used now, how many are left and what it
//! does, what is at work, and under it the choices (the best, none, or one
//! alone). A click picks; the button uses one now.

use rules::content::kinds::item::CureKind;
use rules::ids::ItemId;
use rules::medicine::{self, KINDS, LINES, MedicineCmd, Pick};
use rules::units::Ql;
use rules::{Command, Sim};
use serde::Serialize;
use shuyi::core::TurnRules;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::need::{self, NeedView, Want};
use super::wear_facts::does;
use super::{BarView, item_name};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The bag's `CLOTH` items.
pub mod item {
    /// The first of the wounds to use a dressing at.
    pub const LINE: u32 = 1;
    /// The first kind's button that uses one now.
    pub const USE: u32 = 5;
    /// The first kind's first choice; each kind has [`EACH`].
    pub const PICK: u32 = 100;
    /// The choices a kind may have.
    pub const EACH: u32 = 100;
}

/// One choice of a kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ChoiceView {
    /// What it picks (not shown).
    #[serde(skip)]
    pub pick: Pick,
    /// Its words.
    pub name: String,
    /// The cure's icon, for one alone.
    pub icon: Option<IconRef>,
    /// How many there are.
    pub count: String,
    /// Whether it is the one picked.
    pub lit: bool,
}

/// A kind of cure.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KindView {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// When it is used.
    pub about: String,
    /// The next one used (not shown).
    #[serde(skip)]
    pub next: Option<ItemId>,
    /// Its icon.
    pub icon: Option<IconRef>,
    /// What it is, or that there is none.
    pub title: String,
    /// Its quality and band.
    pub ql: Option<(String, u8)>,
    /// What it does.
    pub does: String,
    /// How many are left.
    pub left: String,
    /// What is at work, and how long it has.
    pub on: Option<(String, BarView)>,
    /// Uses one now.
    pub button: ButtonView,
    /// What can be picked.
    pub choices: Vec<ChoiceView>,
    /// The kind, and where one is had.
    pub need: NeedView,
}

/// The medicine bag's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BagView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The kinds: dressings, salves, tonics.
    pub kinds: Vec<KindView>,
    /// What the wounds to use a dressing at are headed.
    pub line_title: String,
    /// Those wounds, the one chosen lit.
    pub lines: Vec<ButtonView>,
    /// The wounds now, in words.
    pub wounds: String,
}

impl BagView {
    /// The choice the `CLOTH` item `on` picks, if it is one's.
    pub fn choice(&self, on: u32) -> Option<&ChoiceView> {
        let at = on.checked_sub(item::PICK)?;
        let kind = self.kinds.get(usize::try_from(at / item::EACH).ok()?)?;
        kind.choices.get(usize::try_from(at % item::EACH).ok()?)
    }
}

/// The bag's tab `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> BagView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return BagView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let line = sim.world.medicine.line().0 / Ql::SCALE;
    let wounds = sim.world.body.wounds.0 / Ql::SCALE;
    let ctx = text.ctx();
    BagView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        kinds: KINDS.map(|k| kind_view(sim, k, text, &fmt)).to_vec(),
        line_title: text.get("bag.line"),
        lines: LINES
            .iter()
            .map(|&at| ButtonView {
                label: ctx.text_with("bag.wounds", &[("n", &at)]),
                enabled: true,
                lit: u32::from(at) == line,
            })
            .collect(),
        wounds: ctx.text_with("bag.wounds_now", &[("n", &wounds)]),
    }
}

/// The column of `kind`.
fn kind_view(sim: &Sim, kind: CureKind, text: &Text<'_>, fmt: &Fmt) -> KindView {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    let id = medicine::name(kind);
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let next = medicine::next(content, world, kind);
    let icon = |item: ItemId| IconRef::new(content.items.get(item).icon.clone());
    let pick = world.medicine.pick(kind);
    let left = medicine::left(content, world, kind);
    let title = match (next, pick) {
        (Some((key, _)), _) => item_name(content, key.item, text),
        (None, Pick::None) => text.get("bag.none_used"),
        (None, _) => text.get("bag.none_left"),
    };
    // The hands, for a dressing; else what is at work.
    let on = match kind {
        CureKind::Dressing => world
            .medicine
            .hands
            .map(|left| (text.get("bag.busy"), left)),
        _ => world
            .medicine
            .on
            .get(&kind)
            .map(|dose| (item_name(content, dose.item, text), dose.left)),
    };
    let usable = next.is_some_and(|(key, _)| {
        let cmd = Command::Medicine(MedicineCmd::Use(key.item));
        sim.check(&cmd).is_ok()
    });
    KindView {
        id: id.to_owned(),
        name: text.get(&format!("bag.{id}")),
        about: text.get(&format!("bag.{id}.about")),
        next: next.map(|(key, _)| key.item),
        icon: next.map(|(key, _)| icon(key.item)),
        title,
        ql: next.map(|(_, ql)| (fmt.ql(ql.0), ql_band(ql.0))),
        does: next.map_or_default(|(key, ql)| {
            let cure = content.items.get(key.item).cure.as_ref();
            cure.map_or_default(|c| does(sim, c, ql, text, fmt))
        }),
        left: next.map_or_default(|_| ctx.text_with("bag.left", &[("n", &count(left))])),
        on: on.map(|(what, left)| (what, BarView::of(left, fmt))),
        button: ButtonView {
            label: text.get("bag.use"),
            enabled: usable,
            lit: false,
        },
        choices: choices(sim, kind, pick, text, fmt),
        need: {
            let want = Want::Cure(kind);
            let none = want.held(sim, rules::state::Pick::Best) == 0;
            need::plain(sim, want, none, text)
        },
    }
}

/// What can be picked of `kind`: the best (but for tonics), none, then each
/// there is, the hardest to make first, and the one picked with none left.
fn choices(sim: &Sim, kind: CureKind, pick: Pick, text: &Text<'_>, fmt: &Fmt) -> Vec<ChoiceView> {
    let content = &sim.content;
    let mut own: Vec<(rules::Pts, ItemId, u64)> = content
        .items
        .iter()
        .filter_map(|(id, def)| {
            let cure = def.cure.as_ref().filter(|c| c.kind == kind)?;
            let (n, _) = medicine::held(&sim.world, id);
            (n > 0 || pick == Pick::Item(id)).then_some((cure.level, id, n))
        })
        .collect();
    own.sort_unstable_by(|a, b| b.cmp(a));
    let plain = |pick_it: Pick, key: &str| ChoiceView {
        pick: pick_it,
        name: text.get(key),
        lit: pick == pick_it,
        ..ChoiceView::default()
    };
    let best = (kind != CureKind::Tonic).then(|| plain(Pick::Best, "bag.best"));
    let own = own.into_iter().map(|(_, id, n)| ChoiceView {
        pick: Pick::Item(id),
        name: item_name(content, id, text),
        icon: Some(IconRef::new(content.items.get(id).icon.clone())),
        count: fmt.count(i64::try_from(n).unwrap_or(i64::MAX)),
        lit: pick == Pick::Item(id),
    });
    let none = plain(Pick::None, "bag.none");
    best.into_iter().chain([none]).chain(own).collect()
}

/// Whether `on` is the button of a cure that there is no use for now.
pub fn off(view: &BagView, on: u32) -> bool {
    let kind = on.checked_sub(item::USE).filter(|_| on < item::PICK);
    let kind = kind.and_then(|n| view.kinds.get(usize::try_from(n).ok()?));
    kind.is_some_and(|kind| !kind.button.enabled)
}

/// What the pointer asks of the bag.
pub fn input(view: &BagView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let on = item_of(pointer.clicked, widget::CLOTH).and_then(|n| u32::try_from(n).ok());
    let Some(on) = on else {
        return Vec::new();
    };
    let run = |cmd| vec![Intent::Run(Command::Medicine(cmd))];
    if let Some(at) = on.checked_sub(item::PICK) {
        let kind = usize::try_from(at / item::EACH).ok();
        let kind = kind.and_then(|n| KINDS.get(n));
        return kind
            .zip(view.choice(on))
            .map_or_else(Vec::new, |(&kind, c)| {
                run(MedicineCmd::Pick { kind, pick: c.pick })
            });
    }
    let at = |first: u32| usize::try_from(on.checked_sub(first)?).ok();
    if let Some(kind) = at(item::USE).and_then(|n| view.kinds.get(n)) {
        let next = kind.next.filter(|_| kind.button.enabled);
        return next.map_or_else(Vec::new, |item| run(MedicineCmd::Use(item)));
    }
    let line = at(item::LINE).and_then(|n| LINES.get(n));
    line.map_or_else(Vec::new, |&at| run(MedicineCmd::Line(at)))
}
