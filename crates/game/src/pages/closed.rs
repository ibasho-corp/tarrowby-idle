//! A page the player can't use yet (ticket 0424): it has its row in the menu
//! from the start, with a padlock, and this body until it opens. The body says
//! what the page is for, what opens it and how far the player is, with a button
//! to the work that gets there, and what waits on it.
//!
//! What opens a page is read from the content: the levels its first work asks
//! for of skills that can rise now ([`ways`]). Several works may each open it.

use std::collections::BTreeMap;

use rules::Sim;
use rules::content::kinds::action::{ActionDef, Req};
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::ids::SkillId;
use rules::refusal::Refusal;
use rules::units::Pts;
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::{Place, collection, homestead, item_name, refusal_text};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, PageRef};
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, Level, sidebar};

/// The most ways to open a page that are told.
const WAYS: usize = 3;
/// The most works of a page that are named before the rest are counted.
const WORKS: usize = 11;

/// Something that opens the page, and how far the player is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WayView {
    /// Its icon: the skill's.
    pub icon: IconRef,
    /// What it asks and what the player has, in words.
    pub words: String,
    /// The same, for its bar: what the player has, and what is asked.
    pub done: (u64, u64),
    /// Goes to the work that gets there.
    pub button: ButtonView,
    /// Where that is.
    pub go: Option<Place>,
}

/// Something that waits on the page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WaitsView {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// What it asks for.
    pub needs: String,
}

/// The body of a page with a padlock.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ClosedView {
    /// The page's name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// What it is for, in a sentence.
    pub about: String,
    /// What opens it, in words.
    pub opens: String,
    /// Each thing that opens it.
    pub ways: Vec<WayView>,
    /// Said under them: what else opens it; empty for nothing.
    pub note: String,
    /// What heads what waits on it.
    pub title: String,
    /// What waits on it, the first to open first.
    pub works: Vec<WaitsView>,
    /// How many more wait, in words; empty for none.
    pub more: String,
    /// Whether its head is a low one, as the page's own will be.
    #[serde(skip)]
    pub plain: bool,
}

/// The levels some work asks for, all of them together.
type Levels = Vec<(SkillId, Pts)>;

/// Whether `skill` can rise now: some work of it is open, or it is fought with.
fn rises(sim: &Sim, skill: SkillId) -> bool {
    let content = &sim.content;
    let mut works = content.actions_of_skill.get(&skill).into_iter().flatten();
    content.tuning.combat.fighting == Some(skill) || works.any(|&a| sim.unlocked(a))
}

/// What opens one of the works that ask for `all`: the levels each way still
/// asks for, the lowest first. A way that needs all another does and more is
/// left out, and so is one with a skill that can't rise yet, unless none is
/// left.
fn ways<'a>(sim: &Sim, all: impl Iterator<Item = &'a [Req]>) -> Vec<Levels> {
    let short = |reqs: &[Req]| {
        let unmet = reqs.iter().filter_map(|req| match req {
            Req::Skill(skill, level) if sim.world.skill(*skill) >= *level => None,
            Req::Skill(skill, level) => Some(Some((*skill, *level))),
            // What is built or held says so itself, once the page is open.
            other => sim.first_unmet(std::slice::from_ref(other)).map(|_| None),
        });
        unmet.collect::<Option<Levels>>().filter(|l| !l.is_empty())
    };
    let mut all: Vec<Levels> = all.filter_map(short).collect();
    // Each skill is asked about once: that looks at all its work.
    let mut known: BTreeMap<SkillId, bool> = BTreeMap::new();
    let mut open = |l: &Levels| {
        let mut skills = l.iter().map(|&(s, _)| s);
        skills.all(|s| *known.entry(s).or_insert_with(|| rises(sim, s)))
    };
    if all.iter().any(&mut open) {
        all.retain(open);
    }
    let hard = |l: &Levels| (l.iter().map(|&(_, at)| at).max(), l.len());
    all.sort_by(|a, b| hard(a).cmp(&hard(b)).then_with(|| a.cmp(b)));
    let mut out: Vec<Levels> = Vec::new();
    for levels in all {
        let within = |way: &Levels| {
            let mut asked = way.iter();
            asked.all(|(s, at)| levels.iter().any(|(of, most)| of == s && most >= at))
        };
        if !out.iter().any(within) {
            out.push(levels);
        }
    }
    // cut: the first ways to open it; one is enough.
    out.truncate(WAYS);
    out
}

/// The ways `all` open, in words (`Opens at Digging 5 or Mining 7`).
fn words(sim: &Sim, all: &[Levels], text: &Text<'_>) -> Option<String> {
    let one = |&(skill, level): &(SkillId, Pts)| {
        let name = collection::skill_name(sim, skill, text);
        let words = [("skill", &name as _), ("level", &level.whole() as _)];
        text.ctx().text_with("open.level", &words)
    };
    let and = |way: &Levels| {
        let all: Vec<String> = way.iter().map(one).collect();
        all.join(&text.get("open.and"))
    };
    let all: Vec<String> = all.iter().map(and).collect();
    let levels = all.join(&text.get("open.or"));
    (!all.is_empty()).then(|| text.ctx().text_with("open.at", &[("levels", &levels)]))
}

/// What opens the first of the works that ask for `all`, in words; none while
/// one of them is open.
pub fn opens_first<'a>(
    sim: &Sim,
    all: impl Iterator<Item = &'a [Req]> + Clone,
    text: &Text<'_>,
) -> Option<String> {
    if all.clone().any(|reqs| sim.first_unmet(reqs).is_none()) {
        return None;
    }
    words(sim, &ways(sim, all), text)
}

/// What `page`'s works ask for, each.
fn asked<'a>(sim: &'a Sim, page: &'a PageDef) -> Vec<&'a [Req]> {
    if page.layout == PageLayout::Combat {
        let areas = sim.content.areas.iter();
        return areas.map(|(_, area)| &area.requires[..]).collect();
    }
    let works = super::works_of(&sim.content, page);
    works.map(|def| &def.requires[..]).collect()
}

/// What the homestead's works ask for, each.
fn built(sim: &Sim) -> Vec<&[Req]> {
    let works = homestead::works(&sim.content);
    works.map(|(_, def)| &def.requires[..]).collect()
}

/// The ways that open `page`.
fn ways_of(sim: &Sim, page: &PageRef) -> Vec<Levels> {
    match page {
        PageRef::Homestead => ways(sim, built(sim).into_iter()),
        PageRef::Page(id) => match sim.content.pages.find(id) {
            Some((_, page)) => ways(sim, asked(sim, page).into_iter()),
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// What opens `page`, in words, while it has a padlock.
pub fn opens(sim: &Sim, page: &PageRef, text: &Text<'_>) -> Option<String> {
    if sidebar::standing(sim, page) != sidebar::Standing::Locked {
        return None;
    }
    if *page == PageRef::Collection {
        return Some(text.get("closed.after"));
    }
    words(sim, &ways_of(sim, page), text).or_else(|| Some(text.get("closed.later")))
}

/// What `page` is for: what its one skill is, else its own sentence, else its
/// first skill's.
// check-text: not a data name, text keys
fn about(sim: &Sim, page: &PageRef, text: &Text<'_>) -> String {
    let PageRef::Page(id) = page else {
        return text.get(&format!("open.{}", page.id()));
    };
    let hosts = sim.content.pages.find(id).map(|(_, p)| &p.hosts[..]);
    let hosts = hosts.unwrap_or_default();
    let first = hosts.first().map(|&s| &sim.content.skills.get(s).id);
    let of_skill = || super::about(first?, text);
    let own = || text.find(&format!("page.{id}.about"));
    let said = if hosts.len() == 1 {
        of_skill().or_else(own)
    } else {
        own().or_else(of_skill)
    };
    said.unwrap_or_default()
}

/// The lines of the way that asks for `levels`: one for each skill it needs.
fn way_views(sim: &Sim, levels: &Levels, text: &Text<'_>, fmt: &Fmt) -> Vec<WayView> {
    let ctx = text.ctx();
    let line = |&(skill, level): &(SkillId, Pts)| {
        let have = sim.world.skill(skill);
        let name = collection::skill_name(sim, skill, text);
        let at = Level::of(have).two_decimals(fmt.decimal());
        let go = collection::work_of(sim, skill);
        let page = go.as_ref().map(|go| text.get(&format!("page.{}", go.page)));
        WayView {
            icon: IconRef::new(sim.content.skills.get(skill).icon.clone()),
            words: ctx.text_with(
                "closed.way",
                &[("skill", &name), ("level", &level.whole()), ("have", &at)],
            ),
            done: (have.0.into(), level.0.into()),
            button: ButtonView {
                label: ctx.text_with("pets.go", &[("page", &page.unwrap_or(name))]),
                enabled: go.is_some(),
                lit: true,
            },
            go,
        }
    };
    levels.iter().map(line).collect()
}

/// What waits on `page`, the first to open first.
// check-text: not a data name, the trays' words in the player's language
fn works(sim: &Sim, page: &PageRef, text: &Text<'_>, fmt: &Fmt) -> Vec<WaitsView> {
    let content = &sim.content;
    let needs = |req: &Req| refusal_text(sim, &Refusal::Locked(req.clone()), text);
    let PageRef::Page(id) = page else {
        if *page != PageRef::Homestead {
            return Vec::new();
        }
        let trays = homestead::build(sim, &UiState::on(page.clone()), text, fmt).trays;
        let absent = trays.into_iter().filter(|tray| tray.absent);
        let view = absent.map(|tray| WaitsView {
            icon: tray.icon,
            name: tray.name,
            needs: tray.note,
        });
        return view.collect();
    };
    let Some((_, page)) = content.pages.find(id) else {
        return Vec::new();
    };
    if page.layout == PageLayout::Plots {
        // The field's work is one: what it grows is what waits.
        let first = asked(sim, page).into_iter().next().unwrap_or_default();
        let first = sim.first_unmet(first);
        let farming = page.hosts.first();
        let mut crops: Vec<_> = content.crops.iter().map(|(_, c)| c).collect();
        crops.sort_by_key(|c| c.level);
        let view = crops.into_iter().map(|c| {
            let own = farming.map(|&s| Req::Skill(s, c.level));
            let own = own.filter(|req| sim.first_unmet(std::slice::from_ref(req)).is_some());
            WaitsView {
                icon: IconRef::new(content.items.get(c.item).icon.clone()),
                name: item_name(content, c.item, text),
                needs: own.as_ref().or(first).map_or_default(needs),
            }
        });
        return view.collect();
    }
    let highest = |def: &ActionDef| {
        let levels = def.requires.iter().map(|req| match req {
            Req::Skill(_, level) => *level,
            _ => Pts::ZERO,
        });
        levels.max().unwrap_or(Pts::ZERO)
    };
    let tabs = super::tabs(sim, page).into_iter();
    let mut all: Vec<_> = tabs.flat_map(|(_, works)| works).collect();
    // What opens the page comes before what a skill of its own opens later.
    let later = |def: &ActionDef| {
        let mut asked = def.requires.iter();
        asked.any(|req| matches!(req, Req::Skill(skill, _) if !rises(sim, *skill)))
    };
    all.sort_by_key(|&a| {
        let def = content.actions.get(a);
        (later(def), highest(def), a)
    });
    let view = all.into_iter().map(|a| {
        let def = content.actions.get(a);
        WaitsView {
            icon: super::action_icon(content, def),
            name: super::action_name(def, text),
            needs: sim.first_unmet(&def.requires).map_or_default(needs),
        }
    });
    view.collect()
}

/// The body of `page`, which has a padlock in `sim`'s world.
pub fn build(sim: &Sim, page: &PageRef, text: &Text<'_>, fmt: &Fmt) -> ClosedView {
    let ctx = text.ctx();
    let def = match page {
        PageRef::Page(id) => sim.content.pages.find(id).map(|(_, p)| p),
        _ => None,
    };
    let mut works = works(sim, page, text, fmt);
    let more = works.len().saturating_sub(WORKS);
    // cut: `more` says how many follow.
    works.truncate(WORKS);
    let (ways, note) = if *page == PageRef::Collection {
        let worked = sim.world.pets.worked_in_all();
        let (time, of) = (worked.0, collection::SHOWS_AFTER.0);
        let time = fmt.duration_steps(time);
        let go = first_work(sim);
        let name = text.get(&format!("page.{}", go.page));
        let way = WayView {
            icon: IconRef::new("page.collection"),
            words: ctx.text_with("closed.worked", &[("time", &time)]),
            done: (worked.0, of),
            button: ButtonView {
                label: ctx.text_with("pets.go", &[("page", &name)]),
                enabled: true,
                lit: true,
            },
            go: Some(go),
        };
        (vec![way], text.get("closed.find"))
    } else {
        let ways = ways_of(sim, page);
        let lines = ways.iter().flat_map(|way| way_views(sim, way, text, fmt));
        (lines.collect(), String::new())
    };
    ClosedView {
        name: text.get(&format!("page.{}", page.id())),
        icon: IconRef::new(def.map_or_else(|| format!("page.{}", page.id()), |p| p.icon.clone())),
        about: about(sim, page, text),
        opens: opens(sim, page, text).unwrap_or_default(),
        ways,
        note,
        title: if works.is_empty() {
            String::new()
        } else {
            text.get("closed.works")
        },
        works,
        more: if more > 0 {
            ctx.text_with("closed.more", &[("n", &more)])
        } else {
            String::new()
        },
        plain: def.is_none(),
    }
}

/// Where any work is: what runs, else the first page that is open.
fn first_work(sim: &Sim) -> Place {
    super::running_at(sim).unwrap_or_else(|| Place {
        page: sidebar::first_page(sim).id().to_owned(),
        ..Place::default()
    })
}

/// What a click on the page asks for: to go to the work that opens it.
pub fn input(view: &ClosedView, pointer: &PointerInput) -> Vec<Intent> {
    let on = pointer.clicked.filter(|hit| hit.widget == widget::BUTTON);
    let at = on.and_then(|hit| usize::try_from(hit.item).ok());
    let go = at.and_then(|at| view.ways.get(at)?.go.clone());
    go.as_ref()
        .map(super::workbench::visit)
        .into_iter()
        .collect()
}
