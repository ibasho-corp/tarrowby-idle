//! What is in use, in words (ticket 0651): the one place where the pages, the
//! bank, the notices and the away report get them. What is in use is the rules'
//! answer ([`rules::in_use`]); nothing here picks a tool or a sword itself.
//!
//! - [`said`]: what the bank's sheet says of a thing: `Used for Woodcutting and
//!   Forestry`, or for a spare `You use a better one: Hatchet 24.10`.
//! - [`tool`]: the tool of the work a page shows, at its head, or the one that
//!   lacks. Every page with work gets it by being in [`job`].
//! - [`took_over`]: the notice of a thing that takes the place of another.
//! - [`named`]: a thing in use as a link, painted like anything needed
//!   (`Kit::need`): a click goes to where it is told of ([`way`]).

use rules::content::Content;
use rules::content::kinds::action::Need;
use rules::ids::{ActionId, InstanceId, SkillId, ToolKind};
use rules::in_use::{InUse, Role, Than, Thing};
use rules::rarity::gives;
use rules::state::{Activity, ImproveStep};
use rules::units::{Mult, Pts, Ql};
use rules::work::check;
use rules::{Holding, Sim, farm, grove, improve};
use serde::Serialize;

use super::need::{self, NeedView, Want};
use super::{Place, best, gear, gear_facts, kitchen, plots, sheet, tool_name, upgrade};
use crate::fmt::Fmt;
use crate::shell::finds;
use crate::shell::intent::PageRef;
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{PageView, sidebar};

/// The most skills a line names before it counts the rest.
const NAMED: usize = 3;

/// What a sheet says of a thing's use.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct UseView {
    /// Whether it is in use.
    pub used: bool,
    /// For what, or what is used in its place.
    pub words: String,
    /// What is used in its place: a click shows it.
    #[serde(skip)]
    pub other: Option<Holding>,
}

/// The tool at a page's head: the one in use, or the one that lacks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ToolHead {
    /// It, and where a click goes: to it, or to where it is had.
    pub need: NeedView,
    /// Whether the work can't be done, for want of it.
    pub stops: bool,
    /// Its name, or that it is needed.
    pub words: String,
    /// Its quality; none for one that lacks.
    pub ql: String,
    /// Its quality's band.
    pub band: u8,
}

/// `all` in a line: `Mining`, `Mining and Digging`, `Mining, Digging, Masonry and 2 more`.
// check-text: not a data name, text keys
fn listed(all: &[String], text: &Text<'_>) -> String {
    let sep = text.get("combat.drop_sep");
    let ctx = text.ctx();
    match all {
        [] => String::new(),
        [one] => one.clone(),
        // cut: it says how many more.
        _ if all.len() > NAMED => {
            let words = [
                ("names", &all[..NAMED].join(&sep) as _),
                ("n", &(all.len() - NAMED) as _),
            ];
            ctx.text_with("wear.and_more", &words)
        }
        [first @ .., last] => {
            // check-text: not player text, the names of the text's parts
            let words = [("names", &first.join(&sep) as _), ("last", last as _)];
            ctx.text_with("use.list", &words)
        }
    }
}

/// The names of the skills whose work the roles `roles` are for.
fn skills(content: &Content, in_use: &InUse<'_>, roles: &[Role], text: &Text<'_>) -> String {
    let mut names: Vec<String> = Vec::new();
    for skill in roles.iter().flat_map(|role| in_use.works(role)) {
        let name = text.get(&format!("skill.{}", content.skills.get(skill).id));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    listed(&names, text)
}

/// What a thing that fills `roles` is used for, a sentence each.
// check-text: not a data name, text keys
fn uses(content: &Content, in_use: &InUse<'_>, roles: &[Role], text: &Text<'_>) -> String {
    let mut said: Vec<String> = Vec::new();
    let mut say = |words: String| {
        if !said.contains(&words) {
            said.push(words);
        }
    };
    let of = |wanted: fn(&Role) -> bool| {
        let own: Vec<Role> = roles.iter().filter(|r| wanted(r)).cloned().collect();
        own
    };
    let tools = of(|r| matches!(r, Role::Tool(_) | Role::ToolFor(..)));
    let clothes = of(|r| matches!(r, Role::Clothes(..)));
    for (own, key) in [(tools, "use.tool"), (clothes, "use.clothes")] {
        let names = skills(content, in_use, &own, text);
        if !names.is_empty() {
            say(text.ctx().text_with(key, &[("skills", &names)]));
        }
    }
    for role in roles {
        let key = match role {
            Role::Tool(_) | Role::ToolFor(..) | Role::Clothes(..) => continue,
            Role::Weapon | Role::Shield | Role::Arrow => "use.fights",
            Role::Bow => "use.bow",
            Role::Worn(_) => "use.worn",
            Role::Bed => "use.bed",
            Role::Home(_) => "use.home",
            Role::Cure(_) => "use.cure",
        };
        say(text.get(key));
    }
    said.join(" ")
}

/// `thing` by its name and its quality (`Hatchet 24.10`).
pub fn thing(sim: &Sim, thing: &Thing, text: &Text<'_>, fmt: &Fmt) -> String {
    let name = finds::name(sim, thing.item, thing.rarity, text);
    format!("{name} {}", fmt.ql(thing.ql.0))
}

/// What the bank's sheet says of the use of `what`; nothing for what the game
/// picks for no use, and for one of which none is in use.
// check-text: not a data name, text keys
pub fn said(
    sim: &Sim,
    in_use: &InUse<'_>,
    what: Holding,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<UseView> {
    let about = in_use.about(what);
    if !about.used.is_empty() {
        return Some(UseView {
            used: true,
            words: uses(&sim.content, in_use, &about.used, text),
            other: None,
        });
    }
    let other = about.instead()?;
    let key = match (other.than, &other.role) {
        (Than::Better, _) => "use.better",
        (Than::AsGood, _) => "use.as_good",
        (Than::First, _) => "use.first",
        (Than::Chosen, Role::Worn(_)) => "use.wears",
        (Than::Chosen, Role::Tool(_) | Role::ToolFor(..)) => "use.picked",
        (Than::Chosen, _) => "use.holds",
    };
    let there = Thing::of(&sim.world, other.what)?;
    let named = thing(sim, &there, text, fmt);
    Some(UseView {
        used: false,
        words: text.ctx().text_with(key, &[("thing", &named)]),
        other: Some(other.what),
    })
}

/// The notice that `to` is used from now on in the place of `from`: what it says
/// of the one, of the other, and the other's name.
// check-text: not a data name, text keys
pub fn took_over(
    sim: &Sim,
    role: &Role,
    (from, to): (&Thing, &Thing),
    text: &Text<'_>,
    fmt: &Fmt,
) -> [String; 3] {
    let key = match role {
        Role::Weapon | Role::Shield => "use.now_fights",
        Role::Clothes(..) | Role::Worn(_) => "use.now_wears",
        _ => "use.now",
    };
    let [from, to] = [from, to].map(|t| thing(sim, t, text, fmt));
    let ctx = text.ctx();
    [
        ctx.text_with(key, &[("thing", &to)]),
        ctx.text_with("use.instead", &[("thing", &from)]),
        from,
    ]
}

/// Where a click on something in use goes: the row of a page of skills or the
/// slot of the Gear page that tells of it, else the thing in the bank.
pub fn way(sim: &Sim, what: Holding) -> (PageRef, Option<u16>) {
    let content = &sim.content;
    let found = match what {
        Holding::Instance(id) => sheet::row_of(sim, id).or_else(|| gear::slot_of(sim, id)),
        Holding::Stack(_) => None,
    };
    let open = |page: &PageRef| sidebar::standing(sim, page) != sidebar::Standing::Locked;
    if let Some((page, row)) = found.filter(|(page, _)| open(page)) {
        return (page, Some(row));
    }
    let pantry = Thing::of(&sim.world, what).is_some_and(|t| content.in_pantry(t.item));
    let page = if pantry {
        PageRef::Pantry
    } else {
        PageRef::Bank
    };
    (page, None)
}

/// `what` as a link to where it is told of.
pub fn named(sim: &Sim, what: Holding, text: &Text<'_>, fmt: &Fmt) -> Option<NeedView> {
    let there = Thing::of(&sim.world, what)?;
    let def = sim.content.items.get(there.item);
    let place = Place {
        page: way(sim, what).0.id().to_owned(),
        ..Place::default()
    };
    Some(NeedView {
        want: Want::Thing(what).id(&sim.content),
        icon: crate::view::IconRef::new(def.icon.clone()),
        name: finds::name(sim, there.item, there.rarity, text),
        count: fmt.ql(there.ql.0),
        short: false,
        full: String::new(),
        from: need::place_name(&place, text),
        source: Some(place),
        choice: false,
        chosen: false,
        hit: Want::Thing(what).hit(),
    })
}

/// The hint of something in use: what a tool adds, its wear, where a click goes.
// check-text: not a data name, text keys
pub fn hint(sim: &Sim, what: Holding, text: &Text<'_>) -> Option<String> {
    let ctx = text.ctx();
    let fmt = Fmt::of(ctx);
    let there = Thing::of(&sim.world, what)?;
    let def = sim.content.items.get(there.item);
    let mut said = vec![format!("{}.", thing(sim, &there, text, &fmt))];
    if def.tool.is_some() {
        let (faster, points) = adds(sim, &there);
        let faster = gear_facts::percent(faster, &fmt);
        let points = fmt.ql(points.0 / (Pts::SCALE / Ql::SCALE));
        let words = [("n", &faster as _), ("points", &points as _)];
        said.push(ctx.text_with("use.adds", &words));
    }
    if let Holding::Instance(id) = what
        && let Some(best) = best(sim.world.bank.instances.get(&id)?, text, &fmt)
    {
        said.push(ctx.text_with("use.wear", &[("best", &best)]));
    }
    let page = need::place_name(&named(sim, what, text, &fmt)?.source?, text);
    said.push(ctx.text_with("use.go", &[("page", &page)]));
    Some(said.join(" "))
}

/// How much faster work is with the tool `there` than with one of no quality, in
/// ten-thousandths, and the points it adds to the skill.
fn adds(sim: &Sim, there: &Thing) -> (i64, Pts) {
    let core = &sim.content.tuning.core;
    let (rare, more) = gives::tool(&sim.content, there.rarity);
    let ql = Ql(there.ql.0.saturating_add(more.0)).min(Ql::MAX);
    let speed = |ql: Ql| u64::from(core.tool_speed.at(i64::from(ql.0)).0).max(1);
    let one = u64::from(Mult::SCALE);
    let faster = (speed(Ql::ZERO) * one / speed(ql)).saturating_sub(one);
    let faster = faster.saturating_add(u64::from(rare.0));
    let points = check::tool_bonus(core, ql);
    (i64::try_from(faster).unwrap_or(i64::MAX), points)
}

/// The work a page shows: what is pointed at, what runs there, what is picked
/// or comes first.
#[derive(Clone, Copy, Debug)]
enum Job {
    /// An action.
    Action(ActionId),
    /// The upgrading of a thing by an action.
    Upgrade(ActionId, InstanceId),
    /// The farm's work, on this plot.
    Plot(ActionId, Option<u8>),
    /// Cooking a dish of this skill in what is this kind of tool.
    Vessel(ToolKind, SkillId),
}

/// The work `page` shows in `sim`'s world, looked at as `ui` says. A page with
/// work of its own kind has its line here; one with none says so.
fn job(sim: &Sim, ui: &UiState, page: &PageView) -> Option<Job> {
    let content = &sim.content;
    let action = |id: &str| content.actions.find(id).map(|(id, _)| id);
    let running = match &sim.world.activity {
        Activity::Working(work) => Some(work.action),
        _ => None,
    };
    match page {
        PageView::Cards(view) => {
            let over = ui.hover.filter(|on| on.widget == widget::CARD.0);
            let over = over.and_then(|on| view.cards.get(usize::try_from(on.item).ok()?));
            let runs = || view.cards.iter().find(|card| card.active);
            if let Some(card) = over.or_else(runs) {
                return Some(Job::Action(ActionId(card.id)));
            }
            // The first that can be done and takes a tool.
            let with = |id| kind_of(sim, Job::Action(id)).is_some();
            let mut all: Vec<ActionId> = view.cards.iter().map(|c| ActionId(c.id)).collect();
            all.retain(|&id| with(id));
            let open = all.iter().find(|&&id| sim.unlocked(id));
            open.or(all.first()).copied().map(Job::Action)
        }
        PageView::Workbench(view) => {
            let detail = view.detail.as_ref()?;
            Some(Job::Action(ActionId(detail.id)))
        }
        PageView::Upgrade(_) => {
            let (action, thing) = upgrade::told(sim, ui)?;
            Some(Job::Upgrade(action, thing))
        }
        PageView::Roads(view) => action(&view.detail.action).map(Job::Action),
        PageView::Plots(view) => {
            let work = farm::work_of(content, view.garden)?;
            let runs = running == Some(work);
            let plot = plots::picked(sim, ui, view.garden).filter(|_| !runs);
            Some(Job::Plot(work, plot))
        }
        PageView::Grove(_) => grove::round(content).map(Job::Action),
        PageView::Pens(_) => {
            let own = super::page_of(sim, ui)?.1;
            let tabs = super::tabs(sim, own);
            let (_, actions) = tabs.get(super::shown_tab(ui, tabs.len()))?;
            actions.first().copied().map(Job::Action)
        }
        PageView::Kitchen(view) => {
            let at = view.vessels.iter().position(|v| v.button.lit)?;
            let vessel = *content.kitchen.vessels.get(at)?;
            let skill = kitchen::skill(sim, &ui.kitchen, vessel)?;
            vessel.tool.map(|kind| Job::Vessel(kind, skill))
        }
        // No work with a tool, or no work at all.
        PageView::Loads(_)
        | PageView::Bag(_)
        | PageView::Sheet(_)
        | PageView::Combat(_)
        | PageView::Beasts(_)
        | PageView::Camps(_)
        | PageView::Bank(_)
        | PageView::Shop(_)
        | PageView::Homestead(_)
        | PageView::Shrine(_)
        | PageView::Meditation(_)
        | PageView::Character(_)
        | PageView::Gear(_)
        | PageView::Log(_)
        | PageView::Settings(_)
        | PageView::Almanac(_)
        | PageView::Collection(_)
        | PageView::Treasure(_)
        | PageView::Closed(_) => None,
    }
}

/// The kind of tool `job` takes, and whether it can't do without.
fn kind_of(sim: &Sim, job: Job) -> Option<(ToolKind, bool)> {
    let content = &sim.content;
    match job {
        Job::Action(action) if farm::plans(content, action) => {
            kind_of(sim, Job::Plot(action, None))
        }
        Job::Action(action) => {
            let tool = content.actions.get(action).tool.as_ref()?;
            Some((tool.kind, tool.need == Need::Required))
        }
        Job::Plot(action, plot) => farm::tool(sim, action, plot).map(|kind| (kind, false)),
        Job::Vessel(kind, _) => Some((kind, true)),
        Job::Upgrade(action, thing) => {
            let held = sim.world.bank.instances.get(&thing)?;
            let profile = improve::profile(content, content.actions.get(action), held.item)?;
            // The tool of the step under way, else of the next that takes one.
            let from = usize::from(held.pass.at).min(profile.steps.len());
            let (before, after) = profile.steps.split_at(from);
            let mut steps = after.iter().chain(before);
            steps.find_map(|step| match step.uses {
                ImproveStep::Tool(kind) => Some((kind, true)),
                ImproveStep::Material(_) => None,
            })
        }
    }
}

/// The skill whose work `job` is.
fn skill_of(sim: &Sim, job: Job) -> SkillId {
    let actions = &sim.content.actions;
    match job {
        Job::Action(id) | Job::Upgrade(id, _) | Job::Plot(id, _) => actions.get(id).skill,
        Job::Vessel(_, skill) => skill,
    }
}

/// The tool of the work `page` shows, for its head; none where it takes none.
// check-text: not a data name, text keys
pub fn tool(
    sim: &Sim,
    ui: &UiState,
    page: &PageView,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<ToolHead> {
    let job = job(sim, ui, page)?;
    let (kind, must) = kind_of(sim, job)?;
    let used = InUse::of(sim).tool(kind, skill_of(sim, job));
    if let Some(held) = used {
        let need = named(sim, held, text, fmt)?;
        let there = Thing::of(&sim.world, held)?;
        return Some(ToolHead {
            words: need.name.clone(),
            ql: need.count.clone(),
            band: ql_band(there.ql.0),
            stops: false,
            need,
        });
    }
    let need = need::plain(sim, Want::Tool(kind), true, text);
    let name = tool_name(&sim.content, kind, text).to_lowercase();
    let key = if must {
        "pages.needs_tool"
    } else {
        "use.helps"
    };
    Some(ToolHead {
        words: text.ctx().text_with(key, &[("tool", &name)]),
        stops: must,
        need,
        ..ToolHead::default()
    })
}
