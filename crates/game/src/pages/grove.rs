//! The Grove tab of Woodcutting (ticket 0326, design `actions-and-time.md`):
//! twelve places for trees, what stands on each and how far it is, and the one
//! button that sees to all that is due. A click on a place opens the list of
//! woods to plant there, with the cuttings held; the words under its name say
//! when its tree is felled, and a click there turns them over.
//!
//! Everything is read from [`rules::grove`]: what a place shows is what the
//! round will do.

use rules::content::kinds::action::{ActionKind, Req};
use rules::grove::{self, GroveCmd, Job, Stage};
use rules::ids::{ActionId, ItemId};
use rules::state::{Activity, Until};
use rules::{Command, Sim};
use serde::Serialize;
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
    /// See to the grove, or stop.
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
    /// The picture of what stands there: the wood's id and its stage, 0 to 3
    /// (`birch.2`), or nothing for bare ground.
    pub picture: Option<String>,
    /// How far it is, or what it waits for.
    pub note: String,
    /// The cutting it waits for, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// How many times its tree was tended, of three; none without a tree.
    pub care: Option<u8>,
    /// Whether something is to be done there now.
    pub due: bool,
    /// How far its tree is to being felled, in thousandths; none without one.
    pub progress: Option<u32>,
    /// When its trees are felled, in words; none where none is wanted.
    pub fell: Option<String>,
    /// Whether they are felled old.
    pub old: bool,
    /// Whether it isn't open yet: its name says what opens it.
    pub locked: bool,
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
    /// See to the grove, or stop.
    pub button: ButtonView,
    /// Whether it is being seen to.
    pub running: bool,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// What there is to do, or when there will be.
    pub line: String,
    /// What comes of it: how long it takes and what it goes back to.
    pub more: String,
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

/// The view of place `n`; `due` says what is to be done in the grove.
fn place(sim: &Sim, n: usize, due: &[grove::Due], text: &Text<'_>, fmt: &Fmt) -> PlaceView {
    let (content, ctx) = (&sim.content, text.ctx());
    let open = grove::open(content, &sim.world);
    if n >= open {
        let skill = grove::round(content).map(|r| content.actions.get(r).skill);
        let skill = skill.map_or_default(|s| {
            let id = &content.skills.get(s).id;
            text.get(&format!("skill.{id}"))
        });
        let level = grove::opens(n).unwrap_or_default();
        return PlaceView {
            name: ctx.text_with("grove.opens", &[("skill", &skill), ("level", &level)]),
            locked: true,
            ..PlaceView::default()
        };
    }
    let here = sim.world.grove.places.get(n).copied().unwrap_or_default();
    let mine = due.iter().find(|d| d.place == n);
    let fell = here.wood.is_some() || here.tree.is_some();
    let fell = fell.then(|| {
        // check-text: not player text, text keys
        text.get(if here.old {
            "grove.fell_old"
        } else {
            "grove.fell_grown"
        })
    });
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
            old: here.old,
            ..PlaceView::default()
        };
    };
    let (stage, _) = grove::stage(content, sim.world.now, tree);
    let left = grove::ready_in(content, sim.world.now, &here).unwrap_or(0);
    let whole = grove::grows(content, tree.wood) * if here.old { 3 } else { 1 };
    let note = if left == 0 {
        text.get("grove.ready")
    } else {
        // check-text: not player text, text keys
        let key = if here.old {
            "grove.old_in"
        } else {
            "grove.grown_in"
        };
        ctx.text_with(key, &[("time", &fmt.duration_steps(left))])
    };
    let picture = match stage {
        Stage::Sapling => 0,
        Stage::Young => 1,
        Stage::Grown => 2,
        Stage::Old => 3,
    };
    let done = whole.saturating_sub(left) * 1_000 / whole.max(1);
    PlaceView {
        lack: None,
        name: action_name(content.actions.get(tree.wood), text),
        book: links::work(sim, tree.wood),
        picture: Some(format!("{}.{picture}", wood_id(sim, tree.wood))),
        note,
        care: Some(tree.tended),
        due: mine.is_some(),
        progress: Some(u32::try_from(done).unwrap_or(1_000)),
        fell,
        old: here.old,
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
            let (stage, older) = grove::stage(content, now, p.tree.as_ref()?);
            let older = older.filter(|_| stage < Stage::Grown);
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
    let back = match (&sim.world.activity, &sim.world.back) {
        (now, Activity::Working(work)) if rules::work::is_errand(&sim.world, now) => {
            Some(work.action)
        }
        (Activity::Working(work), _) => Some(work.action),
        _ => None,
    };
    let back = back.filter(|&a| Some(a) != grove::round(content));
    let more = match back {
        Some(action) => {
            let name = action_name(content.actions.get(action), text);
            ctx.text_with("grove.about_back", &[("time", &time), ("work", &name)])
        }
        None => ctx.text_with("grove.about", &[("time", &time)]),
    };
    (line, more)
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
        let old = !here.old;
        return run(Command::Grove(GroveCmd::Old { place, old }));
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
