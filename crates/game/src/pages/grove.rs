//! The Grove tab of Woodcutting (ticket 0326, design `actions-and-time.md`):
//! twelve places for trees, what stands on each and how far it is, and the one
//! button that sees to all that is due. A click on a place opens the list of
//! woods to plant there, with the cuttings held; the words under its name say
//! when its tree is felled, and a click there goes on to the next: grown, old, and from
//! Forestry 92 ancient, which has a padlock on the place until then.
//!
//! Everything is read from [`rules::grove`]: what a place shows is what the
//! round will do.

use rules::content::kinds::action::{ActionKind, Req};
use rules::grove::{self, Fell, GroveCmd, Job, Stage, Tree};
use rules::ids::{ActionId, ItemId};
use rules::state::Until;
use rules::{Command, Sim};
use serde::Serialize;
use shuyi::assets::message::ToArg;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::need::{self, NeedView, Want};
use super::{action_name, refusal_text};
use crate::fmt::Fmt;
use crate::pages::almanac::{Entry, links};
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The `GROVE` items: a place is its number, and its words at `OLD` and up.
pub mod item {
    /// When the tree of place `n` is felled: `OLD + n`.
    pub const OLD: u32 = 100;
    /// Tend the grove, or stop.
    pub const ROUND: u32 = 200;
    /// Close the list of woods.
    pub const CLOSE: u32 = 201;
    /// The rows of the list of woods.
    pub const WOOD: u32 = 300;
}

/// What the grove tab remembers: the place whose woods are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroveUi {
    /// The place, from 0.
    pub picking: Option<u8>,
}

/// A place in the grove.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PlaceView {
    /// The page of the Almanac of what it shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<Entry>,
    /// The name of the wood that stands there, else of the one to come, else
    /// what to do.
    pub name: String,
    /// The picture of what stands there: the wood's id and its stage, 0 to 4
    /// (`birch.2`), or nothing for bare ground.
    pub picture: Option<String>,
    /// How far it is, or what it waits for.
    pub note: String,
    /// The cutting it waits for, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// How many times its tree was tended; none without a tree.
    pub care: Option<u8>,
    /// Of how many.
    pub care_of: u8,
    /// Whether something is to be done there now.
    pub due: bool,
    /// How far its tree is to being felled, in thousandths; none without one.
    pub progress: Option<u32>,
    /// When its trees are felled, in words; none where none is wanted.
    pub fell: Option<String>,
    /// Whether they are felled old, or ancient.
    pub old: bool,
    /// When they are felled after a click on those words.
    #[serde(skip)]
    pub next: Fell,
    /// What its tree gives besides logs when it is felled old or ancient (tickets 0783 and
    /// 0791), or what that takes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hearts: Vec<HeartLine>,
    /// The level from which its trees can become ancient, behind a padlock until then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancient: Option<HeartLine>,
    /// Whether it isn't open yet: its name says what opens it.
    pub locked: bool,
}

/// A line about heartwood on a place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HeartLine {
    /// What it says.
    pub text: String,
    /// The page of the Almanac of the material.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<Entry>,
}

impl PlaceView {
    /// Whether its tree can be felled now.
    pub fn ready(&self) -> bool {
        self.progress == Some(1_000)
    }
}

/// A wood in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WoodRow {
    /// Its `Grow` action's dense id; none for nothing more there.
    #[serde(skip)]
    pub wood: Option<u16>,
    /// Its name.
    pub name: String,
    /// Its cutting's icon.
    pub icon: IconRef,
    /// The cuttings held, or the level it waits for.
    pub note: String,
    /// Its cutting, and where it is had; none while it waits for a level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub need: Option<NeedView>,
    /// How long it takes to be grown.
    pub time: String,
    /// Whether it can be chosen.
    pub enabled: bool,
    /// Whether it is the one wanted there now.
    pub lit: bool,
}

/// The list of woods to plant at a place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WoodsView {
    /// The place, from 0.
    pub place: u8,
    /// Its heading.
    pub title: String,
    /// What a change does while a tree stands there.
    pub note: String,
    /// The woods.
    pub rows: Vec<WoodRow>,
    /// The mark that closes it.
    pub close: String,
}

/// The Grove tab's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct GroveView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The action that sees to the grove: its dense id.
    #[serde(skip)]
    pub round: u16,
    /// Tend the grove, or stop.
    pub button: ButtonView,
    /// Whether it is being seen to.
    pub running: bool,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// What there is to do, or when there will be.
    pub line: String,
    /// What comes of it: how long it takes.
    pub more: String,
    /// What goes on after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// The places.
    pub places: Vec<PlaceView>,
    /// The list of woods open over them.
    pub woods: Option<WoodsView>,
}

/// The wood of `grow`: its material's id, for its pictures.
fn wood_id(sim: &Sim, grow: ActionId) -> String {
    let content = &sim.content;
    let tree = content.actions.get(grow).tree.as_ref();
    let material = tree.and_then(|t| content.items.get(t.log).material);
    material.map_or_default(|m| content.materials.get(m).id.clone())
}

/// The unlocked cuttings of `item` held.
fn held(sim: &Sim, item: ItemId) -> u64 {
    let stacks = sim.world.bank.stacks_of(item).filter(|(_, s)| !s.locked);
    stacks.map(|(_, s)| s.count).sum()
}

/// What `tree` gives besides logs if it is felled at `stage`, old or ancient: its heartwood
/// and the chance of a clear one, or how often it must be tended for them.
fn hearts(sim: &Sim, tree: &Tree, stage: Stage, text: &Text<'_>) -> Vec<HeartLine> {
    let (content, ctx) = (&sim.content, text.ctx());
    let heart = content.actions.get(tree.wood).tree.as_ref();
    let Some(heart) = heart.and_then(|t| t.heart) else {
        return Vec::new();
    };
    let line = |item: ItemId, text: String| HeartLine {
        text,
        book: links::item(sim, item),
    };
    let clear = grove::clear_odds(content, tree.wood).filter(|_| stage == Stage::Ancient);
    if let Some((clear, _)) = clear.filter(|_| tree.tended < grove::CARE_ANCIENT) {
        let need = ctx.text_with("grove.clear_care", &[("n", &grove::CARE_ANCIENT)]);
        return vec![line(clear, need)];
    }
    if tree.tended < grove::CARE {
        let need = ctx.text_with("grove.heart_care", &[("n", &grove::CARE)]);
        return vec![line(heart, need)];
    }
    let level = grove::round(content).map(|r| sim.world.skill(content.actions.get(r).skill));
    let level = level.unwrap_or_default();
    let gives = grove::gives(content, tree, stage, (level, level));
    let name = |item: ItemId| text.get(&format!("item.{}", content.items.get(item).id));
    let (item, n) = (name(heart), gives.heart);
    let own = ctx.text_with("grove.heart", &[("item", &item), ("n", &n)]);
    let clear = gives.clear.map(|(clear, chance)| {
        let (item, percent) = (name(clear), chance.0.div_ceil(5_000_000) / 2);
        let args: [(&str, &dyn ToArg); 2] = [("item", &item), ("percent", &percent)];
        line(clear, ctx.text_with("grove.clear", &args))
    });
    [line(heart, own)].into_iter().chain(clear).collect()
}

/// From which level the trees of `wood` can become ancient, while they can't.
fn ancient(sim: &Sim, wood: ActionId, text: &Text<'_>) -> Option<HeartLine> {
    let content = &sim.content;
    if grove::ancients(content, &sim.world, wood) {
        return None;
    }
    let (clear, _) = grove::clear_odds(content, wood)?;
    // The banner over the tab says whose level.
    let args = [("level", &grove::ANCIENT_FROM as _)];
    Some(HeartLine {
        text: text.ctx().text_with("grove.ancient_from", &args),
        book: links::item(sim, clear),
    })
}

/// Place `n`, whose level isn't reached.
fn shut(sim: &Sim, n: usize, text: &Text<'_>) -> PlaceView {
    let (content, ctx) = (&sim.content, text.ctx());
    let skill = grove::round(content).map(|r| content.actions.get(r).skill);
    let skill = skill.map_or_default(|s| {
        let id = &content.skills.get(s).id;
        text.get(&format!("skill.{id}"))
    });
    let level = grove::opens(n).unwrap_or_default();
    PlaceView {
        name: ctx.text_with("grove.opens", &[("skill", &skill), ("level", &level)]),
        locked: true,
        ..PlaceView::default()
    }
}

/// The words that say a tree is felled at `fell`.
// check-text: not player text, text keys
const fn fell_key(fell: Fell) -> &'static str {
    match fell {
        Fell::Grown => "grove.fell_grown",
        Fell::Old => "grove.fell_old",
        Fell::Ancient => "grove.fell_ancient",
    }
}

/// What comes after `fell` by a click, where trees `can` become ancient; and the age at which
/// a tree is felled at `fell`.
const fn turns(fell: Fell, can: bool) -> (Fell, Stage) {
    match fell {
        Fell::Grown => (Fell::Old, Stage::Grown),
        Fell::Old if can => (Fell::Ancient, Stage::Old),
        Fell::Old => (Fell::Grown, Stage::Old),
        Fell::Ancient => (Fell::Grown, Stage::Ancient),
    }
}

/// The view of place `n`; `due` says what is to be done in the grove.
fn place(sim: &Sim, n: usize, due: &[grove::Due], text: &Text<'_>, fmt: &Fmt) -> PlaceView {
    let (content, ctx) = (&sim.content, text.ctx());
    let open = grove::open(content, &sim.world);
    if n >= open {
        return shut(sim, n, text);
    }
    let here = sim.world.grove.places.get(n).copied().unwrap_or_default();
    let mine = due.iter().find(|d| d.place == n);
    let fell = here.wood.is_some() || here.tree.is_some();
    let fell = fell.then(|| text.get(fell_key(here.fell)));
    let old = here.fell != Fell::Grown;
    let wood = here.tree.map(|t| t.wood).or(here.wood);
    let waits = wood.and_then(|wood| ancient(sim, wood, text));
    let (next, wished) = turns(here.fell, waits.is_none());
    let Some(tree) = &here.tree else {
        let Some(wood) = here.wood else {
            return PlaceView {
                name: text.get("grove.empty"),
                note: text.get("grove.empty_how"),
                ..PlaceView::default()
            };
        };
        let note = if mine.is_some() {
            "grove.to_plant"
        } else {
            "grove.no_cutting"
        };
        return PlaceView {
            name: action_name(content.actions.get(wood), text),
            book: links::work(sim, wood),
            note: text.get(note),
            lack: mine.is_none().then(|| cutting(sim, wood, text)).flatten(),
            due: mine.is_some(),
            fell,
            old,
            next,
            ancient: waits,
            // Of a tree to come, what it gives with all its care.
            hearts: if old && mine.is_some() {
                let tree = Tree {
                    wood,
                    planted: sim.world.now,
                    tended: grove::CARE_ANCIENT,
                };
                hearts(sim, &tree, wished, text)
            } else {
                Vec::new()
            },
            ..PlaceView::default()
        };
    };
    let (stage, _) = grove::stage(content, &sim.world, tree);
    let left = grove::ready_in(content, sim.world.now, &here).unwrap_or(0);
    let whole = grove::stands(content, tree.wood, here.fell);
    let note = if left == 0 {
        text.get("grove.ready")
    } else {
        // check-text: not player text, text keys
        let key = match here.fell {
            Fell::Grown => "grove.grown_in",
            Fell::Old => "grove.old_in",
            Fell::Ancient => "grove.ancient_in",
        };
        ctx.text_with(key, &[("time", &fmt.duration_steps(left))])
    };
    let picture = match stage {
        Stage::Sapling => 0,
        Stage::Young => 1,
        Stage::Grown => 2,
        Stage::Old => 3,
        Stage::Ancient => 4,
    };
    let at = wished.max(stage);
    let done = whole.saturating_sub(left) * 1_000 / whole.max(1);
    PlaceView {
        lack: None,
        name: action_name(content.actions.get(tree.wood), text),
        book: links::work(sim, tree.wood),
        picture: Some(format!("{}.{picture}", wood_id(sim, tree.wood))),
        note,
        care: Some(tree.tended),
        care_of: if at == Stage::Ancient {
            grove::CARE_ANCIENT
        } else {
            grove::CARE
        },
        due: mine.is_some(),
        progress: Some(u32::try_from(done).unwrap_or(1_000)),
        fell,
        old,
        next,
        ancient: waits,
        hearts: if at >= Stage::Old {
            hearts(sim, tree, at, text)
        } else {
            Vec::new()
        },
        locked: false,
    }
}

/// What is to be done in words (`1 to fell, 2 to plant`), or when there is
/// something; and what doing it comes to.
fn lines(sim: &Sim, due: &[grove::Due], text: &Text<'_>, fmt: &Fmt) -> (String, String) {
    let (content, ctx) = (&sim.content, text.ctx());
    if due.is_empty() {
        if grove::no_room(sim) {
            return (text.get("pages.bank_full"), text.get("grove.no_room"));
        }
        let now = sim.world.now;
        let places = sim.world.grove.places.iter();
        // When a tree is ready, or can be tended again.
        let next = places.filter_map(|p| {
            let ready = grove::ready_in(content, now, p).filter(|&left| left > 0);
            let (stage, older) = grove::stage(content, &sim.world, p.tree.as_ref()?);
            let last = if p.fell == Fell::Ancient {
                Stage::Old
            } else {
                Stage::Grown
            };
            let older = older.filter(|_| stage < last);
            ready.into_iter().chain(older).min()
        });
        return match next.min() {
            Some(left) => {
                let time = fmt.duration_steps(left);
                let line = ctx.text_with("grove.next", &[("time", &time)]);
                (line, text.get("grove.grows"))
            }
            None => (text.get("grove.nothing"), text.get("grove.nothing_how")),
        };
    }
    // check-text: not player text, text keys
    let parts = [
        (Job::Fell, "grove.count_fell"),
        (Job::Plant, "grove.count_plant"),
        (Job::Tend, "grove.count_tend"),
    ];
    let parts = parts.into_iter().filter_map(|(job, key)| {
        let n = due.iter().filter(|d| d.job == job).count();
        (n > 0).then(|| ctx.text_with(key, &[("n", &n)]))
    });
    let line = parts.collect::<Vec<_>>().join(&text.get("combat.drop_sep"));
    let steps = grove::round(content)
        .and_then(|r| sim.plan(r, None).ok())
        .map_or(0, |plan| {
            // Each attempt over its chance.
            let tries = u64::from(grove::attempts(sim)) * u64::from(rules::Chance::ONE.0);
            u64::from(plan.steps) * tries / u64::from(plan.chance.0.max(1))
        });
    let time = fmt.duration_secs(steps / crate::fmt::STEPS_PER_SECOND);
    (line, ctx.text_with("grove.about", &[("time", &time)]))
}

/// The cutting `wood` grows from, and where it is had.
fn cutting(sim: &Sim, wood: ActionId, text: &Text<'_>) -> Option<NeedView> {
    let item = grove::cutting(&sim.content, wood)?;
    let want = Want::Item(item);
    Some(need::plain(sim, want, held(sim, item) == 0, text))
}

/// The list of woods for place `n`.
fn woods(sim: &Sim, n: u8, text: &Text<'_>, fmt: &Fmt) -> WoodsView {
    let (content, ctx) = (&sim.content, text.ctx());
    let here = sim.world.grove.places.get(usize::from(n));
    let here = here.copied().unwrap_or_default();
    let mut grown: Vec<ActionId> = content
        .actions
        .iter()
        .filter(|(_, def)| def.kind == ActionKind::Grow)
        .map(|(id, _)| id)
        .collect();
    grown.sort_by_key(|&id| (content.actions.get(id).difficulty, id));
    let row = |id: ActionId| {
        let def = content.actions.get(id);
        let locked = sim.first_unmet(&def.requires);
        let count = grove::cutting(content, id).map_or(0, |i| held(sim, i));
        let note = match locked {
            Some(Req::Skill(skill, level)) => {
                let skill = text.get(&format!("skill.{}", content.skills.get(*skill).id));
                let level = level.whole();
                ctx.text_with("grove.level", &[("skill", &skill), ("level", &level)])
            }
            Some(req) => refusal_text(sim, &rules::Refusal::Locked(req.clone()), text),
            None => ctx.text_with("grove.cuttings", &[("n", &count)]),
        };
        WoodRow {
            wood: Some(id.0),
            name: action_name(def, text),
            icon: links::work_icon(sim, id),
            note,
            need: locked.is_none().then(|| cutting(sim, id, text)).flatten(),
            time: fmt.duration_steps(grove::grows(content, id)),
            enabled: locked.is_none(),
            lit: here.wood == Some(id),
        }
    };
    let none = WoodRow {
        name: text.get("grove.none"),
        enabled: true,
        lit: here.wood.is_none(),
        ..WoodRow::default()
    };
    // check-text: not player text, text keys
    let when = text.get(if here.tree.is_some() {
        "grove.pick_later"
    } else {
        "grove.pick_now"
    });
    WoodsView {
        place: n,
        title: ctx.text_with("grove.pick", &[("n", &(n + 1))]),
        note: when,
        rows: grown.into_iter().map(row).chain([none]).collect(),
        close: text.get("modal.close"),
    }
}

/// The Grove tab of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> GroveView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return GroveView::default();
    };
    let Some(round) = grove::round(&sim.content) else {
        return GroveView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let due = grove::due(sim);
    let run = super::running(sim).filter(|(a, _)| *a == round);
    let (line, more) = lines(sim, &due, text, &fmt);
    let running = run.is_some();
    let open = grove::open(&sim.content, &sim.world);
    GroveView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        round: round.0,
        button: ButtonView {
            label: if running {
                text.get("pages.stop")
            } else {
                action_name(sim.content.actions.get(round), text)
            },
            enabled: running || !due.is_empty(),
            lit: !running && !due.is_empty(),
        },
        running,
        progress: run.map(|(_, p)| p),
        then: None,
        line,
        more,
        places: (0..grove::PLACES_MOST)
            .map(|n| place(sim, n, &due, text, &fmt))
            .collect(),
        woods: ui
            .grove
            .picking
            .filter(|&n| usize::from(n) < open)
            .map(|n| woods(sim, n, text, &fmt)),
    }
}

/// How many trees of `sim`'s grove are ready to be felled.
pub fn ready(sim: &Sim) -> usize {
    let places = sim.world.grove.places.iter();
    places
        .filter(|p| grove::ready_in(&sim.content, sim.world.now, p) == Some(0))
        .count()
}

/// Whether the grove's item `n` does nothing now, though it is drawn: nothing is
/// due, or a level is short.
pub fn off(view: &GroveView, n: u32) -> bool {
    let nth = |first: u32| usize::try_from(n.checked_sub(first)?).ok();
    if let Some(woods) = &view.woods {
        let row = nth(item::WOOD).and_then(|i| woods.rows.get(i));
        return row.is_some_and(|r| !r.enabled);
    }
    if n == item::ROUND {
        return !view.running && !view.button.enabled;
    }
    let place = nth(item::OLD).or_else(|| nth(0));
    place.is_some_and(|i| view.places.get(i).is_some_and(|place| place.locked))
}

/// What a click on `n` of the grove's items asks for.
fn click(view: &GroveView, ui: &mut UiState, n: u32) -> Vec<Intent> {
    let run = |c| vec![Intent::Run(c)];
    if let Some(woods) = &view.woods {
        // The list takes the click: a wood, or it closes.
        let row = n.checked_sub(item::WOOD);
        let row = row.and_then(|i| woods.rows.get(usize::try_from(i).ok()?));
        if row.is_some_and(|r| !r.enabled) {
            return Vec::new();
        }
        ui.grove.picking = None;
        return row.map_or_default(|r| {
            let wood = r.wood.map(ActionId);
            let place = woods.place;
            run(Command::Grove(GroveCmd::Wish { place, wood }))
        });
    }
    if n == item::ROUND {
        return match (view.running, view.button.enabled) {
            (true, _) => run(Command::Stop),
            (false, true) => run(Command::Start {
                action: ActionId(view.round),
                target: None,
                until: Until::Due,
            }),
            (false, false) => Vec::new(),
        };
    }
    let place_at = |n: u32| {
        let place = view.places.get(usize::try_from(n).ok()?)?;
        (!place.locked).then_some((u8::try_from(n).ok()?, place))
    };
    if let Some((place, here)) = n.checked_sub(item::OLD).and_then(place_at) {
        let when = here.next;
        return run(Command::Grove(GroveCmd::Fell { place, when }));
    }
    if let Some((place, _)) = place_at(n) {
        ui.grove.picking = Some(place);
    }
    Vec::new()
}

/// What the pointer asks of the Grove tab this frame.
pub fn input(view: &GroveView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        ui.grove.picking = None;
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let on = pointer.clicked.filter(|hit| hit.widget == widget::GROVE);
    if let Some(hit) = on {
        return click(view, ui, hit.item);
    }
    if pointer.clicked.is_some() || pointer.released {
        ui.grove.picking = None;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use rules::units::{Pts, Ql};

    use super::*;

    /// The place of a `wood` at a `level` of Forestry, its tree felled at `fell`, tended
    /// `tended` times and `hours` old, or a cutting of it to plant.
    fn place_of(wood: &str, level: u32, fell: Fell, tree: Option<(u8, u64)>) -> PlaceView {
        let game = crate::game();
        let content = game.data().unwrap_or_else(|e| panic!("{e:?}")).own;
        let mut sim = Sim::new(content.clone(), 1);
        let (skill, _) = content.skills.find("forestry").unwrap();
        sim.world.skills[usize::from(skill.0)] = Pts::points(level);
        let (wood, _) = content.actions.find(wood).unwrap();
        let cutting = grove::cutting(&content, wood).unwrap();
        sim.world.grant(&content, cutting, 1, Ql(50 * Ql::SCALE));
        sim.world.now = rules::Steps::secs(tree.map_or(0, |(_, hours)| hours * 3_600));
        let tree = tree.map(|(tended, _)| Tree {
            wood,
            planted: rules::Steps(0),
            tended,
        });
        sim.world.grove.places = vec![grove::Place {
            wood: Some(wood),
            fell,
            tree,
        }];
        let ctx = game.ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &content.text);
        let due = grove::due(&sim);
        place(&sim, 0, &due, &text, &Fmt::of(text.ctx()))
    }

    fn lines(place: &PlaceView) -> Vec<&str> {
        place.hearts.iter().map(|h| h.text.as_str()).collect()
    }

    #[test]
    fn a_place_says_what_heartwood_its_tree_gives() {
        // This needs the private files' things.
        if !crate::has_private_files() {
            return;
        }
        // Old at 18 hours, ancient at 36.
        for (fell, tree) in [
            (Fell::Old, Some((3, 7))),
            (Fell::Old, Some((3, 18))),
            (Fell::Old, None),
            // Left standing till it was old, whatever was wished.
            (Fell::Grown, Some((3, 18))),
        ] {
            for level in [60, 92] {
                let here = place_of("grow_linden", level, fell, tree);
                assert_eq!(lines(&here), ["Heartwood: 2"], "{fell:?} {tree:?}");
                assert!(here.hearts.iter().all(|h| h.book.is_some()));
                assert_eq!(here.care_of, if tree.is_some() { 3 } else { 0 });
            }
        }
        let few = place_of("grow_linden", 60, Fell::Old, Some((2, 7)));
        assert_eq!(lines(&few), ["Tend 3× for heartwood"]);
        assert!(few.hearts[0].book.is_some());
        // Felled as soon as it is grown.
        for tree in [Some((3, 7)), Some((1, 3)), None] {
            let here = place_of("grow_linden", 60, Fell::Grown, tree);
            assert!(here.hearts.is_empty(), "{tree:?}");
        }
    }

    #[test]
    fn a_place_says_what_an_ancient_tree_needs_and_gives() {
        if !crate::has_private_files() {
            return;
        }
        // 36 hours of 288.
        let both = ["Heartwood: 2", "Clear heartwood 12%"];
        for (fell, tree) in [
            (Fell::Ancient, Some((4, 20))),
            (Fell::Ancient, Some((4, 36))),
            (Fell::Ancient, None),
            (Fell::Old, Some((4, 36))),
        ] {
            let here = place_of("grow_linden", 92, fell, tree);
            assert_eq!(lines(&here), both, "{fell:?} {tree:?}");
            assert!(here.hearts.iter().all(|h| h.book.is_some()));
            assert_eq!(here.care_of, if tree.is_some() { 4 } else { 0 });
        }
        let old = place_of("grow_linden", 92, Fell::Ancient, Some((3, 18)));
        assert_eq!(lines(&old), ["Tend 4× for clear heartwood"]);
        assert_eq!(old.note, "Ancient in 18h 00m");
        assert!(old.due && !old.ready() && old.picture.as_deref() == Some("linden.3"));
        let whole = place_of("grow_linden", 92, Fell::Ancient, Some((4, 36)));
        assert!(whole.ready() && whole.picture.as_deref() == Some("linden.4"));
    }

    #[test]
    fn ancient_trees_have_a_padlock_until_92_and_then_a_turn_of_their_own() {
        if !crate::has_private_files() {
            return;
        }
        for tree in [None, Some((1, 3)), Some((3, 99))] {
            for (fell, low, high) in [
                (Fell::Grown, Fell::Old, Fell::Old),
                (Fell::Old, Fell::Grown, Fell::Ancient),
                (Fell::Ancient, Fell::Grown, Fell::Grown),
            ] {
                let here = place_of("grow_linden", 91, fell, tree);
                assert_eq!(here.next, low);
                let lock = here.ancient.unwrap_or_else(|| panic!("no padlock"));
                assert_eq!(lock.text, "Ancient: level 92");
                assert!(lock.book.is_some());
                let here = place_of("grow_linden", 92, fell, tree);
                assert_eq!((here.next, here.ancient), (high, None));
            }
        }
    }
}
