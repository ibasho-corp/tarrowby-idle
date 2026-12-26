//! The Collection page (`docs/design/pets.md`, ticket 0416): what the
//! player gathers for good, a tab for each kind of thing. **Pets**: a tile
//! for each pet whose skill has work, the ones to come in shadow, and the
//! picked one told of beside them; a click shows it beside the work, puts it
//! away, or goes to where a missing one may still come. **Finds**: every
//! thing that came rare or better, the best first, with how often.
//! **Coats** ([`super::coats`]): each kind of animal with its coats.
//!
//! A tab shows once it has something to say ([`tabs`]). A system that adds
//! one gives [`CollectionTab`] its place, [`CollectionBody`] its view and
//! `skin/glyph/collection.rs` its painter.

use rules::content::kinds::page::PageLayout;
use rules::ids::{PetId, SkillId};
use rules::pets::{self, HOUR, PetCmd};
use rules::state::Rarity;
use rules::units::Chance;
use rules::{Command, ItemId, Sim, Steps};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::coats::{self, CoatsView};
use super::{Place, item_name, rares, tabs as page_tabs};
use crate::fmt::{CHANCE_SCALE, Fmt};
use crate::shell::intent::{Intent, PageRef};
use crate::shell::state::UiState;
use crate::shell::toasts::{rarity_key, tier_of};
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView, sidebar};

/// The time worked in all after which the page opens, with no pet yet.
pub const SHOWS_AFTER: Steps = Steps(HOUR);
/// The stretch of work a missing pet's chance is told for: a night away.
const NIGHT: Steps = Steps(12 * HOUR);
/// Half of the least a chance is told to, a tenth of a percent: it is
/// rounded, as its rule is written.
const HALF: u32 = CHANCE_SCALE / 2_000;
/// How many tiles stand in a row.
pub const ACROSS: usize = 5;

/// The items of the page's `PET` hits.
pub mod item {
    /// The pet beside the work, in a page's head.
    pub const IN_HEAD: u32 = 0;
    /// The first tile; the others follow.
    pub const TILE: u32 = 1;
}

/// A tab of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionTab {
    /// The pets.
    Pets,
    /// The rare things found.
    Finds,
    /// The coats of the animals.
    Coats,
    /// Every thing that came in.
    Things,
    /// Every creature fought.
    Creatures,
    /// How far each part of the game is.
    Progress,
}

impl CollectionTab {
    /// Every tab, in order.
    pub const ALL: [CollectionTab; 6] = [
        CollectionTab::Pets,
        CollectionTab::Finds,
        CollectionTab::Coats,
        CollectionTab::Things,
        CollectionTab::Creatures,
        CollectionTab::Progress,
    ];

    /// Its id: its words are the text `tab.collection.<id>`.
    // check-text: not player text, the tabs' ids
    pub const fn id(self) -> &'static str {
        match self {
            CollectionTab::Pets => "pets",
            CollectionTab::Finds => "finds",
            CollectionTab::Coats => "coats",
            CollectionTab::Things => "things",
            CollectionTab::Creatures => "creatures",
            CollectionTab::Progress => "progress",
        }
    }

    /// Whether it has something to say in `sim`'s world: the last three not
    /// until their system is in.
    fn shows(self, sim: &Sim) -> bool {
        match self {
            CollectionTab::Pets => true,
            CollectionTab::Finds => !sim.world.finds.is_empty(),
            CollectionTab::Coats => !sim.content.species.is_empty(),
            CollectionTab::Things | CollectionTab::Creatures | CollectionTab::Progress => false,
        }
    }
}

/// The tabs that show in `sim`'s world.
pub fn tabs(sim: &Sim) -> Vec<CollectionTab> {
    let all = CollectionTab::ALL.into_iter();
    all.filter(|tab| tab.shows(sim)).collect()
}

/// Whether the page is open: after an hour of work, or with
/// the first pet, find or animal.
pub fn begun(sim: &Sim) -> bool {
    let pets = &sim.world.pets;
    let has = !pets.found.is_empty() || !pets.old.is_empty() || !sim.world.finds.is_empty();
    let has = has || !sim.world.ranch.book.is_empty();
    has || pets.worked_in_all() >= SHOWS_AFTER
}

/// A pet as a tile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PetTile {
    /// Its skill's id, which is its own.
    pub id: String,
    /// Its name; its skill's while it is missing.
    pub name: String,
    /// Its skill; while it is missing, the time worked in it.
    pub note: String,
    /// Whether it came.
    pub found: bool,
    /// Whether it is the one beside the work.
    pub shown: bool,
    /// Whether it is told of beside the tiles.
    pub picked: bool,
}

/// What the button of the picked pet does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum PetDoes {
    /// Nothing: its skill has no page in the menu.
    #[default]
    Nothing,
    /// Shows it beside the work.
    Show(SkillId),
    /// Shows this one of a skill that is no more.
    ShowOld(PetId),
    /// Shows none.
    PutAway,
    /// Goes to its skill's work.
    Go(Place),
}

/// The picked pet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PetDetail {
    /// Its skill's id.
    pub id: String,
    /// Whether it came.
    pub found: bool,
    /// Its name, or whose pet is missing.
    pub title: String,
    /// What animal it is; nothing while it is missing.
    pub kind: String,
    /// Its sentence, or how it comes.
    pub about: String,
    /// Its facts, a line each.
    pub facts: Vec<Fact>,
    /// Its button.
    pub button: ButtonView,
    /// What the button does.
    pub does: PetDoes,
}

/// The pets' tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PetsView {
    /// How many came, of how many.
    pub count: String,
    /// What they do.
    pub about: String,
    /// A tile for each, in the sidebar's order.
    pub tiles: Vec<PetTile>,
    /// The picked one.
    pub detail: Option<PetDetail>,
}

/// The rare tiers, from Rare up.
const TIERS: [Rarity; 3] = [Rarity::Rare, Rarity::Supreme, Rarity::Fantastic];

/// A thing found, as a tile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FindTile {
    /// Its item's id.
    pub id: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// Its best tier, in words.
    pub note: String,
    /// Its best tier: 1 rare to 3 fabled.
    pub rarity: u8,
    /// Whether it is told of beside the tiles.
    pub picked: bool,
}

/// The thing picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FindDetail {
    /// Its tile.
    pub tile: FindTile,
    /// What it does at its best tier.
    pub about: String,
    /// How often it came in each tier.
    pub facts: Vec<Fact>,
}

/// The finds' tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FindsView {
    /// How many came in each tier.
    pub count: String,
    /// Where they come from.
    pub about: String,
    /// A tile for each thing, the best first.
    pub tiles: Vec<FindTile>,
    /// The one picked.
    pub detail: Option<FindDetail>,
}

/// What the tab shown holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum CollectionBody {
    /// The pets.
    Pets(PetsView),
    /// The rare things found.
    Finds(FindsView),
    /// The coats of the animals.
    Coats(CoatsView),
}

impl CollectionBody {
    /// How many tiles it has; of the coats, how many rows.
    pub fn tiles(&self) -> usize {
        match self {
            CollectionBody::Pets(view) => view.tiles.len(),
            CollectionBody::Finds(view) => view.tiles.len(),
            CollectionBody::Coats(view) => view.kinds.len(),
        }
    }
}

impl Default for CollectionBody {
    fn default() -> Self {
        CollectionBody::Pets(PetsView::default())
    }
}

/// The Collection page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CollectionView {
    /// Its tabs; one alone isn't drawn.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub body: CollectionBody,
}

/// The page of `sim`'s world, looked at as `ui` says.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> CollectionView {
    let tabs = tabs(sim);
    let shown = super::shown_tab(ui, tabs.len());
    let views = tabs.iter().enumerate().map(|(n, tab)| TabView {
        id: tab.id().to_owned(),
        label: text.get(&format!("tab.collection.{}", tab.id())),
        current: n == shown,
        ..TabView::default()
    });
    CollectionView {
        tabs: views.collect(),
        body: match tabs.get(shown) {
            Some(CollectionTab::Coats) => CollectionBody::Coats(coats::build(sim, text, fmt)),
            Some(CollectionTab::Finds) => CollectionBody::Finds(finds_view(sim, ui, text, fmt)),
            _ => CollectionBody::Pets(pets_view(sim, ui, text, fmt)),
        },
    }
}

/// The skills whose pets the page tells of, in the sidebar's order.
pub fn skills(sim: &Sim) -> Vec<SkillId> {
    let content = &sim.content;
    let mut all: Vec<SkillId> = content.pets.keys().copied().collect();
    all.retain(|&skill| pets::open(content, &sim.world, skill));
    all.sort_by_key(|&skill| {
        let page = content.skills.get(skill).page.map(|p| content.pages.get(p));
        page.map_or((u16::MAX, u16::MAX, 0, skill), |page| {
            let host = page.hosts.iter().position(|&s| s == skill);
            let group = content.groups.get(page.group).sort;
            (group, page.sort, host.unwrap_or(usize::MAX), skill)
        })
    });
    all
}

/// The place of `skill`'s pet among the tiles.
pub fn place(sim: &Sim, skill: SkillId) -> Option<u16> {
    let at = skills(sim).iter().position(|&s| s == skill)?;
    u16::try_from(at).ok()
}

/// The whole hours of `time`, in words; less than one says so.
pub fn hours(time: Steps, text: &Text<'_>) -> String {
    let whole = time.0 / HOUR;
    if whole == 0 && time.0 > 0 {
        return text.get("pets.under_hour");
    }
    text.ctx().text_with("pets.hours", &[("hours", &whole)])
}

/// How much faster a pet makes its work, as a number of percent (`3`).
pub fn faster(sim: &Sim) -> String {
    let share = sim.content.tuning.pets.faster.0;
    let (whole, part) = (share / 100, share % 100);
    if part == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{part:02}")
    }
}

/// The name of `skill`.
pub fn skill_name(sim: &Sim, skill: SkillId, text: &Text<'_>) -> String {
    text.get(&format!("skill.{}", sim.content.skills.get(skill).id))
}

/// The words of `skill`'s pet: its name, what it is, its sentence.
pub fn words(sim: &Sim, skill: SkillId, text: &Text<'_>) -> [String; 3] {
    let id = &sim.content.skills.get(skill).id;
    ["", ".kind", ".about"].map(|part| text.get(&format!("pet.{id}{part}")))
}

/// The pets that stayed though their skill is no more. Their tiles come after
/// the others'.
pub fn stayed(sim: &Sim) -> Vec<PetId> {
    sim.world.pets.old.keys().copied().collect()
}

/// The words of the old pet `id`, as [`words`], and the name of its skill then.
pub fn old_words(sim: &Sim, id: PetId, text: &Text<'_>) -> Option<([String; 3], String)> {
    let id = &pets::old(&sim.content, id)?.def.id;
    let words = ["", ".kind", ".about"].map(|part| text.get(&format!("pet.{id}{part}")));
    Some((words, text.get(&format!("was.{id}"))))
}

/// The skill the old pet `id` makes faster, by name; `None` when it helps none.
pub fn old_helps(sim: &Sim, id: PetId, text: &Text<'_>) -> Option<String> {
    let skill = pets::old(&sim.content, id)?.skill?;
    let helps = pets::old_helps(&sim.content, &sim.world, id);
    helps.then(|| skill_name(sim, skill, text))
}

/// The pets' tab of `sim`'s world: the one picked, else the one shown, else
/// the first is told of.
fn pets_view(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> PetsView {
    let (all, pets) = (skills(sim), &sim.world.pets);
    let picked = ui.selection.get(&PageRef::Collection);
    let stayed = stayed(sim);
    let place = picked.map(|&n| usize::from(n));
    let place = place.filter(|&n| n < all.len() + stayed.len());
    let shown_old = stayed.iter().position(|&id| pets.shown_old == Some(id));
    let shown_old = shown_old.map(|n| all.len() + n);
    let shown = all.iter().position(|&s| pets.shown == Some(s));
    let place = place.or(shown).or(shown_old).unwrap_or(0);
    let picked = all.get(place).copied();
    let picked_old = place.checked_sub(all.len()).and_then(|n| stayed.get(n));
    let tiles = all.iter().map(|&skill| {
        let found = pets.found.contains_key(&skill);
        let skill_name = skill_name(sim, skill, text);
        let (name, note) = if found {
            let [name, ..] = words(sim, skill, text);
            (name, skill_name)
        } else {
            let worked = hours(pets.worked(skill), text);
            let note = text
                .ctx()
                .text_with("pets.tile_hours", &[("hours", &worked)]);
            (skill_name, note)
        };
        PetTile {
            id: sim.content.skills.get(skill).id.clone(),
            name,
            note,
            found,
            shown: pets.shown == Some(skill),
            picked: picked == Some(skill),
        }
    });
    let old_ones = stayed.iter().filter_map(|&id| {
        let ([name, ..], was) = old_words(sim, id, text)?;
        Some(PetTile {
            id: pets::old(&sim.content, id)?.def.id.clone(),
            name,
            note: was,
            found: true,
            shown: pets.shown_old == Some(id),
            picked: picked_old == Some(&id),
        })
    });
    let tiles: Vec<PetTile> = tiles.chain(old_ones).collect();
    let found = tiles.iter().filter(|t| t.found).count();
    let ctx = text.ctx();
    PetsView {
        count: ctx.text_with("pets.found", &[("found", &found), ("all", &tiles.len())]),
        about: ctx.text_with("pets.about", &[("faster", &faster(sim))]),
        detail: picked
            .map(|skill| detail(sim, skill, text, fmt))
            .or_else(|| old_detail(sim, *picked_old?, text)),
        tiles,
    }
}

/// The finds' tab of `sim`'s world.
fn finds_view(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> FindsView {
    let ctx = text.ctx();
    let best = |n: &[u32; 3]| n.iter().rposition(|&n| n > 0).unwrap_or(0);
    let finds = sim.world.finds.iter();
    let mut all: Vec<(usize, String, ItemId, [u32; 3])> = finds
        .filter(|(_, n)| n.iter().any(|&n| n > 0))
        .map(|(&item, n)| (best(n), item_name(&sim.content, item, text), item, *n))
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let picked = ui.selection.get(&PageRef::Collection);
    let picked = picked.map_or(0, |&n| usize::from(n));
    let picked = if picked < all.len() { picked } else { 0 };
    let tiles = all.iter().enumerate().map(|(n, (best, name, item, _))| {
        let def = sim.content.items.get(*item);
        let rarity = tier_of(TIERS[*best]);
        FindTile {
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: name.clone(),
            note: text.get(rarity_key(rarity)),
            rarity,
            picked: n == picked,
        }
    });
    let tiles: Vec<FindTile> = tiles.collect();
    let detail = all.get(picked).zip(tiles.get(picked));
    let detail = detail.map(|((best, _, item, counts), tile)| {
        let tiers = TIERS.iter().zip(counts).filter(|(_, n)| **n > 0);
        let facts = tiers.map(|(&tier, &n)| {
            Fact::new(text.get(rarity_key(tier_of(tier))), fmt.count(i64::from(n)))
        });
        FindDetail {
            tile: tile.clone(),
            about: rares::does(&sim.content, *item, TIERS[*best], text, fmt).unwrap_or_default(),
            facts: facts.collect(),
        }
    });
    let sum = |tier: usize| {
        let of = all.iter().map(|(.., n)| i64::from(n[tier]));
        fmt.count(of.sum())
    };
    FindsView {
        count: ctx.text_with(
            "finds.count",
            &[
                ("rare", &sum(0)),
                ("masterwork", &sum(1)),
                ("fabled", &sum(2)),
            ],
        ),
        about: text.get("finds.about"),
        tiles,
        detail,
    }
}

/// What the page tells of `skill`'s pet.
fn detail(sim: &Sim, skill: SkillId, text: &Text<'_>, fmt: &Fmt) -> PetDetail {
    let (ctx, pets) = (text.ctx(), &sim.world.pets);
    let id = sim.content.skills.get(skill).id.clone();
    let name = skill_name(sim, skill, text);
    let fact = |key: &str, value: String| Fact::new(text.get(key), value);
    let button = |label: String, enabled: bool, lit: bool| ButtonView {
        label,
        enabled,
        lit,
    };
    if let Some(found) = pets.found.get(&skill) {
        let [title, kind, about] = words(sim, skill, text);
        let gives = ctx.text_with(
            "pets.gives_value",
            &[("skill", &name), ("faster", &faster(sim))],
        );
        let shown = pets.shown == Some(skill);
        return PetDetail {
            id,
            found: true,
            title,
            kind,
            about,
            facts: vec![
                fact("pets.gives", gives),
                fact("pets.came", hours(found.after, text)),
            ],
            button: if shown {
                button(text.get("pets.away"), true, false)
            } else {
                button(text.get("pets.show"), true, true)
            },
            does: if shown {
                PetDoes::PutAway
            } else {
                PetDoes::Show(skill)
            },
        };
    }
    let (tuning, worked) = (&sim.content.tuning.pets, pets.worked(skill));
    let Chance(chance) = tuning.chance(worked, NIGHT);
    let place = work_of(sim, skill);
    let page = place.as_ref().map_or_else(
        || name.clone(),
        |place| text.get(&format!("page.{}", place.page)),
    );
    PetDetail {
        id,
        found: false,
        title: ctx.text_with("pets.missing", &[("skill", &name)]),
        kind: String::new(),
        about: ctx.text_with("pets.how", &[("skill", &name)]),
        facts: vec![
            fact("pets.worked", hours(worked, text)),
            fact("pets.chance", fmt.chance(chance.saturating_add(HALF))),
            fact("pets.certain", hours(tuning.certain(), text)),
        ],
        button: button(
            ctx.text_with("pets.go", &[("page", &page)]),
            place.is_some(),
            false,
        ),
        does: place.map_or(PetDoes::Nothing, PetDoes::Go),
    }
}

/// What the page tells of the old pet `id`.
fn old_detail(sim: &Sim, id: PetId, text: &Text<'_>) -> Option<PetDetail> {
    let pets = &sim.world.pets;
    let ([title, kind, about], was) = old_words(sim, id, text)?;
    let gives = old_helps(sim, id, text).map_or_else(
        || text.get("pets.gives_nothing"),
        |skill| {
            let words = [("skill", &skill as _), ("faster", &faster(sim) as _)];
            text.ctx().text_with("pets.gives_value", &words)
        },
    );
    let shown = pets.shown_old == Some(id);
    let fact = |key: &str, value: String| Fact::new(text.get(key), value);
    Some(PetDetail {
        id: pets::old(&sim.content, id)?.def.id.clone(),
        found: true,
        title,
        kind,
        about,
        facts: vec![
            fact("pets.gives", gives),
            fact("pets.from", was),
            fact("pets.came", hours(pets.old.get(&id)?.after, text)),
        ],
        button: ButtonView {
            label: text.get(if shown { "pets.away" } else { "pets.show" }),
            enabled: true,
            lit: !shown,
        },
        does: if shown {
            PetDoes::PutAway
        } else {
            PetDoes::ShowOld(id)
        },
    })
}

/// Where `skill` is worked, if the menu has its page: the first work of it
/// there, or the fights.
pub fn work_of(sim: &Sim, skill: SkillId) -> Option<Place> {
    let content = &sim.content;
    let mut pages = content.pages.iter().map(|(_, page)| page);
    if content.tuning.combat.fighting == Some(skill) {
        let page = pages.find(|p| p.layout == PageLayout::Combat && sidebar::listed(sim, p))?;
        return Some(Place {
            page: page.id.clone(),
            ..Place::default()
        });
    }
    let page = content.pages.get(content.skills.get(skill).page?);
    if !sidebar::listed(sim, page) {
        return None;
    }
    let mut tabs = (0u8..).zip(page_tabs(sim, page));
    tabs.find_map(|(tab, (_, actions))| {
        let of = |&a: &rules::ActionId| content.actions.get(a).skill == skill;
        let action = actions.into_iter().find(of)?;
        Some(Place {
            page: page.id.clone(),
            tab,
            action: content.actions.get(action).id.clone(),
        })
    })
}

/// What a click on the page asks for.
pub fn input(view: &CollectionView, pointer: &PointerInput) -> Vec<Intent> {
    let Some(hit) = pointer.clicked else {
        return Vec::new();
    };
    if hit.widget == widget::TAB {
        let tab = u8::try_from(hit.item).ok();
        let tab = tab.filter(|&n| usize::from(n) < view.tabs.len());
        return tab.map(Intent::Tab).into_iter().collect();
    }
    if hit.widget == widget::PET {
        let tile = hit.item.checked_sub(item::TILE);
        let tile = tile.and_then(|n| u16::try_from(n).ok());
        let tile = tile.filter(|&n| usize::from(n) < view.body.tiles());
        if let CollectionBody::Coats(view) = &view.body {
            let kind = tile.and_then(|n| view.kinds.get(usize::from(n)));
            let go = |kind: &coats::KindView| {
                // Its tab too, whatever the page was left on.
                vec![Intent::Go(kind.place.clone()), Intent::Tab(kind.place.tab)]
            };
            return kind.map_or_default(go);
        }
        let pick = |n| Intent::Select(crate::shell::intent::SelectRef::Body(n));
        return tile.map(pick).into_iter().collect();
    }
    let CollectionBody::Pets(pets) = &view.body else {
        return Vec::new();
    };
    let detail = pets.detail.as_ref();
    let detail = detail.filter(|_| hit.widget == widget::BUTTON);
    match detail.map(|d| &d.does) {
        Some(PetDoes::Show(skill)) => vec![Intent::Run(Command::Pet(PetCmd::Show(Some(*skill))))],
        Some(PetDoes::ShowOld(id)) => vec![Intent::Run(Command::Pet(PetCmd::ShowOld(*id)))],
        Some(PetDoes::PutAway) => vec![Intent::Run(Command::Pet(PetCmd::Show(None)))],
        Some(PetDoes::Go(place)) => vec![Intent::Go(place.clone())],
        Some(PetDoes::Nothing) | None => Vec::new(),
    }
}
