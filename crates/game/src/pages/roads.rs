//! The Roads tab (ticket 0227): the player's land as a map, home in its
//! middle and a road to each place where work is done. On the left the map,
//! each place a click to pick; on the right the road picked: what it gives,
//! its three grades, the stretch being laid and what that still takes, and
//! the button that lays it. The rules work it out (`rules::roads`); this says
//! it in words.
//!
//! The pages of the places show how much faster their road makes them
//! ([`tag`]), a click there back to the map.

use rules::content::kinds::action::{ActionDef, Input, Req};
use rules::content::kinds::page::PageLayout;
use rules::mods::{Op, Sel, Target};
use rules::roads::{self, Forecast};
use rules::state::Until;
use rules::work::plan::Plan;
use rules::{ActionId, Command, ItemId, Refusal, RoadId, Sim, SkillId};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::cards::item_of;
use super::picks::{self, PickView};
use super::{Place, PlanView, item_name, plan_view, refusal_text, running, source};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, PageRef, SelectRef};
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The items of the tab's `ROAD` hits; the places on the map are theirs from
/// 0 on, by [`roads::in_order`].
pub mod item {
    /// Lay, or stop.
    pub const MAIN: u32 = 100;
    /// The first thing the stretch takes: where it is had.
    pub const NEED: u32 = 110;
    /// The tag of a road on its place's page.
    pub const TAG: u32 = 200;
}

/// A place on the map.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SpotView {
    /// Its road's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Where it is on the map, in the map's own pixels.
    pub at: (i32, i32),
    /// The stretches done of each grade, and how many it has.
    pub grades: Vec<(u8, u8)>,
    /// What its road gives now (`4%`), or the level its first stretch waits
    /// for.
    pub note: String,
    /// Whether nothing of it can be laid yet and nothing is.
    pub locked: bool,
    /// Whether it is the one picked.
    pub picked: bool,
    /// Whether it is being laid.
    pub running: bool,
}

/// A grade of the road picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct GradeView {
    /// Its name.
    pub name: String,
    /// The stretches done of it.
    pub done: u8,
    /// How many it has.
    pub of: u8,
    /// The level it waits for (`Roadbuilding 36`), until it is had.
    pub needs: Option<String>,
}

/// A thing the stretch being laid still takes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct NeedView {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many are held of how many it takes (`56 of 171`).
    pub count: String,
    /// Whether there are too few for one load.
    pub missing: bool,
    /// Whether there are enough for the stretch.
    pub enough: bool,
    /// Where it is had: a click goes there.
    pub source: Option<Place>,
}

/// The stretch being laid.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StretchView {
    /// Its label (`Next stretch`).
    pub label: String,
    /// How far it is (`41 of 100 yards`).
    pub yards: String,
    /// The same, in hundredths of a yard.
    pub part: (u32, u32),
    /// What it still takes, as a heading.
    pub takes: String,
    /// Each thing it takes.
    pub needs: Vec<NeedView>,
}

/// The road picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RoadDetail {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// What it gives now, or what a stretch of it would.
    pub gives: String,
    /// Whether it gives it already.
    pub begun: bool,
    /// Its grades.
    pub grades: Vec<GradeView>,
    /// The stretch being laid; none on a road laid to its end.
    pub stretch: Option<StretchView>,
    /// The chance, the skill an hour, how long the stretch takes and how long
    /// what is held lasts.
    pub facts: Vec<Fact>,
    /// Why it can't be laid now, or that it is finished.
    pub why: Option<String>,
    /// Lay, or Stop while it runs; none on a finished road.
    pub button: Option<ButtonView>,
    /// What it asks for.
    #[serde(skip)]
    pub does: Option<Intent>,
    /// Which quality of its material is laid.
    pub pick: Option<PickView>,
    /// One load's numbers, for its motion.
    pub plan: Option<Box<PlanView>>,
    /// The action that lays it now.
    pub action: String,
    /// The running load: steps done of its length.
    pub progress: Option<(u32, u32)>,
}

/// The Roads tab's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RoadsView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// What home is called on the map.
    pub home: String,
    /// The places, in the order their roads are laid.
    pub spots: Vec<SpotView>,
    /// The road picked.
    pub detail: RoadDetail,
}

/// A road's tag on the page of the place it goes to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RoadTag {
    /// Its words (`Road: 6% faster`).
    pub label: String,
    /// The road, by its place among them.
    pub road: u16,
}

/// The name of `road`.
fn name(sim: &Sim, road: RoadId, text: &Text<'_>) -> String {
    text.get(&format!("road.{}", sim.content.roads.get(road).id))
}

/// What `road` itself is called, away from its map: `Forest road`.
pub fn road_name(sim: &Sim, road: RoadId, text: &Text<'_>) -> String {
    let place = name(sim, road, text);
    text.ctx().text_with("roads.road", &[("place", &place)])
}

/// How much one stretch of `road` gives, in ten-thousandths, and the skills
/// it does it to that have work; none for prices.
fn bonus(sim: &Sim, road: RoadId) -> (i64, Vec<SkillId>) {
    let content = &sim.content;
    let gives = &content.roads.get(road).gives;
    let each = gives.first().map_or(0, |m| match m.op {
        Op::Pct(p) => i64::from(p).abs(),
        Op::Add(n) => n.abs(),
        Op::Block => 0,
    });
    let skills = gives.iter().filter_map(|m| match m.target {
        Target::Speed(Sel::Skill(skill)) => Some(skill),
        _ => None,
    });
    let works = |s: &SkillId| content.actions_of_skill.contains_key(s);
    (each, skills.filter(works).collect())
}

/// `n` ten-thousandths as a percent.
fn percent(n: i64) -> String {
    format!("{}%", n / 100)
}

/// What each stretch of `road` gives, in words, the number before the names.
fn each(sim: &Sim, road: RoadId, text: &Text<'_>) -> String {
    let (each, skills) = bonus(sim, road);
    let pct = percent(each);
    let ctx = text.ctx();
    let word = |s: SkillId| text.get(&format!("skill.{}", sim.content.skills.get(s).id));
    match *skills.as_slice() {
        [] => ctx.text_with("roads.each_price", &[("pct", &pct)]),
        [_] => ctx.text_with("roads.each", &[("gives", &gives(sim, road, 1, text))]),
        [one, two, ..] => {
            let words = [
                ("pct", &pct as _),
                ("one", &word(one) as _),
                ("two", &word(two) as _),
            ];
            ctx.text_with("roads.each_two", &words)
        }
    }
}

/// What `stretches` of `road` give, in words: `Woodcutting is 4% faster`.
pub fn gives(sim: &Sim, road: RoadId, stretches: u8, text: &Text<'_>) -> String {
    let (each, skills) = bonus(sim, road);
    let pct = percent(each * i64::from(stretches));
    let ctx = text.ctx();
    let word = |&s: &SkillId| text.get(&format!("skill.{}", sim.content.skills.get(s).id));
    let names: Vec<String> = skills.iter().map(word).collect();
    match names.as_slice() {
        [] => ctx.text_with("roads.prices", &[("pct", &pct)]),
        [one] => ctx.text_with("roads.faster", &[("what", one), ("pct", &pct)]),
        [one, two, ..] => ctx.text_with(
            "roads.faster_two",
            &[("one", one), ("two", two), ("pct", &pct)],
        ),
    }
}

/// The name of grade `n` of a road.
pub fn grade_name(n: usize, text: &Text<'_>) -> String {
    text.get(&format!("roads.grade.{n}"))
}

/// Where the roads are laid: the content page with a tab of their own.
fn home_page(sim: &Sim) -> Option<PageRef> {
    let mut pages = sim.content.pages.iter();
    let of = |layout: Option<PageLayout>| layout == Some(PageLayout::Roads);
    let found = pages.find(|(_, p)| p.tabs.iter().any(|t| of(t.layout)))?;
    Some(PageRef::Page(found.1.id.clone()))
}

/// Shows road `n` on the map.
pub fn go(ui: &mut UiState, sim: &Sim, n: u16) {
    let Some(page) = home_page(sim) else {
        return;
    };
    ui.page = page.clone();
    ui.tabs.insert(page.clone(), 0);
    ui.selection.insert(page, n);
    ui.bench.leave();
}

/// The tag of the road that makes the work of one of `skills` faster (or, of
/// none of them, prices better), once a stretch of it is done.
pub fn tag(sim: &Sim, skills: &[SkillId], text: &Text<'_>) -> Option<RoadTag> {
    let roads = roads::in_order(&sim.content);
    let mut roads = (0u16..).zip(roads);
    let (n, (road, _)) = roads.find(|&(_, (road, _))| {
        let (_, own) = bonus(sim, road);
        if skills.is_empty() {
            own.is_empty()
        } else {
            own.iter().any(|s| skills.contains(s))
        }
    })?;
    let done = roads::stretches(&sim.world, road);
    let pct = percent(bonus(sim, road).0 * i64::from(done));
    let key = if skills.is_empty() {
        "roads.tag_prices"
    } else {
        "roads.tag"
    };
    (done > 0).then(|| RoadTag {
        label: text.ctx().text_with(key, &[("pct", &pct)]),
        road: n,
    })
}

/// The first requirement of `def` not met, as the skill and the level.
fn waits(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> Option<String> {
    let req = sim.first_unmet(&def.requires)?;
    let Req::Skill(skill, level) = req else {
        return Some(refusal_text(sim, &Refusal::Locked(req.clone()), text));
    };
    let skill = text.get(&format!("skill.{}", sim.content.skills.get(*skill).id));
    let words = [("skill", &skill as _), ("level", &level.whole() as _)];
    Some(text.ctx().text_with("roads.waits", &words))
}

/// The same for the map, where the page's own skill needs no name.
fn waits_short(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> Option<String> {
    match sim.first_unmet(&def.requires) {
        Some(Req::Skill(skill, level)) if *skill == def.skill => {
            let level = level.whole();
            Some(text.ctx().text_with("roads.level", &[("level", &level)]))
        }
        _ => waits(sim, def, text),
    }
}

/// The place of the road shown when none is picked: the one being laid, else
/// the first that can be now, else the first that is open, else the first.
fn shown(sim: &Sim, roads: &[RoadId]) -> usize {
    let now = running(sim).and_then(|(a, _)| sim.content.road_of(a));
    let being = now.and_then(|(road, _)| roads.iter().position(|&r| r == road));
    let lay = |&r: &RoadId| roads::lay_now(&sim.content, &sim.world, r);
    let ready = |r: &RoadId| {
        let plan = lay(r).and_then(|a| sim.plan(a, None).ok());
        plan.is_some_and(|p| p.missing.is_empty())
    };
    let open = |r: &RoadId| lay(r).is_some_and(|a| sim.unlocked(a));
    being
        .or_else(|| roads.iter().position(ready))
        .or_else(|| roads.iter().position(open))
        .unwrap_or(0)
}

/// The Roads body of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> RoadsView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return RoadsView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let tabs = super::tabs(sim, page);
    let tab = super::shown_tab(ui, tabs.len());
    let all = roads::in_order(&sim.content);
    let ids: Vec<RoadId> = all.iter().map(|(id, _)| *id).collect();
    let picked = ui.selection.get(&ui.page).map(|&n| usize::from(n));
    let picked = picked.filter(|&n| n < ids.len());
    let picked = picked.unwrap_or_else(|| shown(sim, &ids));
    let now = running(sim).and_then(|(a, _)| sim.content.road_of(a));
    let spots = all.iter().enumerate().map(|(n, &(road, def))| {
        let done = roads::stretches(&sim.world, road);
        let lay = roads::lay_now(&sim.content, &sim.world, road);
        let waits = lay.and_then(|a| waits_short(sim, sim.content.actions.get(a), text));
        let given = percent(bonus(sim, road).0 * i64::from(done));
        let locked = done == 0 && waits.is_some();
        SpotView {
            id: def.id.clone(),
            name: name(sim, road, text),
            icon: IconRef::new(def.icon.clone()),
            at: def.spot,
            grades: split(&def.grades, done),
            note: waits.filter(|_| locked).unwrap_or(given),
            locked,
            picked: n == picked,
            running: now.is_some_and(|(r, _)| r == road),
        }
    });
    RoadsView {
        tabs: super::tab_views(sim, page, &tabs, tab, text),
        home: text.get("roads.home"),
        spots: spots.collect(),
        detail: ids
            .get(picked)
            .map_or_default(|&road| detail(sim, ui, road, text, &fmt)),
    }
}

/// `done` stretches over `grades`: how many of each are done, of how many.
fn split(grades: &[rules::content::kinds::road::GradeDef], done: u8) -> Vec<(u8, u8)> {
    let mut left = done;
    let mut out = Vec::with_capacity(grades.len());
    for grade in grades {
        let own = left.min(grade.stretches);
        left -= own;
        out.push((own, grade.stretches));
    }
    out
}

/// The road picked, in words.
fn detail(sim: &Sim, ui: &UiState, road: RoadId, text: &Text<'_>, fmt: &Fmt) -> RoadDetail {
    let content = &sim.content;
    let def = content.roads.get(road);
    let done = roads::stretches(&sim.world, road);
    let grades = split(&def.grades, done).into_iter().zip(&def.grades);
    let grades = grades.enumerate().map(|(n, ((own, of), grade))| GradeView {
        name: grade_name(n, text),
        done: own,
        of,
        needs: waits(sim, content.actions.get(grade.lay), text).filter(|_| own < of),
    });
    let mut view = RoadDetail {
        id: def.id.clone(),
        name: name(sim, road, text),
        icon: IconRef::new(def.icon.clone()),
        gives: if done > 0 {
            gives(sim, road, done, text)
        } else {
            each(sim, road, text)
        },
        begun: done > 0,
        grades: grades.collect(),
        ..RoadDetail::default()
    };
    let lay = roads::lay_now(content, &sim.world, road);
    let Some((action, plan)) = lay.and_then(|a| Some((a, sim.plan(a, None).ok()?))) else {
        view.why = Some(text.get("roads.finished"));
        return view;
    };
    let row = content.actions.get(action);
    let run = running(sim).filter(|(a, _)| *a == action);
    let says = roads::forecast(sim, action, &plan);
    view.stretch = says
        .as_ref()
        .map(|says| stretch(sim, road, row, &plan, says, text, fmt));
    let plan_view = plan_view(sim, row, &plan, text, fmt);
    view.facts = facts(sim, row, &plan_view, says.as_ref(), text, fmt);
    view.why = plan
        .missing
        .first()
        .filter(|_| run.is_none())
        .map(|why| refusal_text(sim, why, text));
    view.button = Some(ButtonView {
        label: text.get(if run.is_some() {
            "pages.stop"
        } else {
            "roads.lay"
        }),
        enabled: run.is_some() || plan.missing.is_empty(),
        lit: run.is_none() && plan.missing.is_empty(),
    });
    view.does = if run.is_some() {
        Some(Intent::Run(Command::Stop))
    } else {
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        plan.missing.is_empty().then_some(Intent::Run(start))
    };
    view.pick = picks::build(sim, ui, action, text, fmt);
    view.plan = Some(Box::new(plan_view));
    view.action.clone_from(&row.id);
    view.progress = run.map(|(_, p)| p);
    view
}

/// The items `input` can be, the one held most of first.
fn choices(sim: &Sim, input: &Input) -> Vec<ItemId> {
    let mut items = match input {
        Input::Item { item, .. } => vec![*item],
        Input::Tag { tag, .. } => {
            let tagged = sim.content.items_with_tag.get(tag);
            tagged.cloned().unwrap_or_default()
        }
    };
    let held = |item: &ItemId| -> u64 {
        let stacks = sim.world.bank.stacks_of(*item);
        stacks.map(|(_, s)| s.count).sum()
    };
    items.sort_by_key(|item| std::cmp::Reverse(held(item)));
    items
}

/// What `input` is called.
fn input_name(sim: &Sim, input: &Input, text: &Text<'_>) -> String {
    match input {
        Input::Item { item, .. } => item_name(&sim.content, *item, text),
        Input::Tag { tag, .. } => text.get(&format!("tag.{}", sim.content.tags.name(*tag))),
    }
}

/// The stretch of `road` that `def` lays, planned as `plan`.
fn stretch(
    sim: &Sim,
    road: RoadId,
    def: &ActionDef,
    plan: &Plan,
    says: &Forecast,
    text: &Text<'_>,
    fmt: &Fmt,
) -> StretchView {
    let ctx = text.ctx();
    let length = sim.content.roads.get(road).length;
    let part = roads::laid(&sim.world, road).part;
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let needs = def
        .inputs
        .iter()
        .zip(&says.needs)
        .map(|(input, &(n, held))| {
            let items = choices(sim, input);
            let missing = plan.missing.iter().any(|why| match (why, input) {
                (Refusal::NoInputs(a), Input::Item { item, .. }) => a == item,
                (Refusal::NoneOf(a), Input::Tag { tag, .. }) => a == tag,
                _ => false,
            });
            let icon = items
                .first()
                .map(|&i| sim.content.items.get(i).icon.clone());
            NeedView {
                icon: IconRef::new(icon.unwrap_or_default()),
                name: input_name(sim, input, text),
                count: ctx.text_with("roads.held", &[("held", &count(held)), ("of", &count(n))]),
                missing,
                enough: held >= n,
                source: source(sim, &items),
            }
        });
    let yards = [("done", &(part / 100) as _), ("of", &(length / 100) as _)];
    StretchView {
        label: text.get("roads.next"),
        yards: ctx.text_with("roads.yards", &yards),
        part: (part, length),
        takes: text.get("roads.takes"),
        needs: needs.collect(),
    }
}

/// The numbers of a load, and how long what is held lasts.
fn facts(
    sim: &Sim,
    def: &ActionDef,
    plan: &PlanView,
    says: Option<&Forecast>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Vec<Fact> {
    let mut facts = vec![
        Fact::new(text.get("pages.label_chance"), plan.chance.clone()),
        Fact::new(text.get("pages.label_gain"), plan.gain.clone()),
    ];
    let Some(says) = says else {
        return facts;
    };
    facts.push(Fact::new(
        text.get("roads.stretch_time"),
        fmt.duration_steps(says.steps),
    ));
    if let Some((time, n)) = says.lasts.filter(|&(time, _)| time > 0)
        && let Some(input) = def.inputs.get(n)
    {
        let what = input_name(sim, input, text);
        let label = text.ctx().text_with("roads.lasts", &[("item", &what)]);
        facts.push(Fact::new(label, fmt.duration_steps(time)));
    }
    facts
}

/// What the pointer asks of the Roads body this frame.
pub fn input(view: &RoadsView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(asked) = picks::input(view.detail.pick.as_ref(), ui, pointer) {
        return asked;
    }
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let hit = pointer.clicked.filter(|h| h.widget == widget::ROAD);
    let Some(n) = hit.map(|h| h.item) else {
        return Vec::new();
    };
    if n == item::MAIN {
        // The page follows the work from here, as it goes on to the next.
        ui.selection.remove(&ui.page);
        return view.detail.does.iter().cloned().collect();
    }
    let need = n.checked_sub(item::NEED).and_then(|n| {
        let needs = &view.detail.stretch.as_ref()?.needs;
        needs.get(usize::try_from(n).ok()?)?.source.clone()
    });
    if let Some(place) = need {
        return vec![Intent::Go(place)];
    }
    let spot = usize::try_from(n).is_ok_and(|n| n < view.spots.len());
    let pick = u16::try_from(n).ok().filter(|_| spot);
    pick.map(|n| Intent::Select(SelectRef::Body(n)))
        .into_iter()
        .collect()
}

/// What a click on a road's tag asks for, `road` being the page's.
pub fn tag_input(road: Option<&RoadTag>, pointer: &PointerInput) -> Option<Intent> {
    let hit = pointer.clicked?;
    let on = hit.widget == widget::ROAD && hit.item == item::TAG;
    road.filter(|_| on).map(|tag| Intent::Road(tag.road))
}

/// The action that lays a road, for a test or a tool that starts one.
pub fn lays(sim: &Sim, road: &str) -> Option<ActionId> {
    let (road, _) = sim.content.roads.find(road)?;
    roads::lay_now(&sim.content, &sim.world, road)
}
