//! What a fighter comes back for (`docs/design/combat.md` §10, §12; tickets
//! 0330, 0331 and 0333): the path of places at the head of the combat page
//! ([`PlaceView`]), and its Great beasts tab ([`BeastsView`]): the one that is
//! here, and all others by the level each turns up from.
//!
//! A great beast is fought on its tab and nowhere else (ticket 0706): while it is,
//! the tab has the fight's own panels ([`combat::panels`](super::combat::panels))
//! beside what there is to know of it.
//!
//! A click on a place shows it (`PLACE` hits); a click on the great beast that is
//! here fights it (a `CREATURE` hit).

use std::collections::BTreeSet;

use rules::away::AwayReport;
use rules::combat::odds::Help;
use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::kinds::action::Req;
use rules::content::kinds::item::CureKind;
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::hunt;
use rules::hunt::uniques::{self, BeastEvent, Here};
use rules::ids::{AreaId, CreatureId, ItemId};
use rules::units::{Pts, Steps};
use rules::{Command, Content, Event, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::camps;
use super::cards::item_of;
use super::combat::{
    self as fight, AreaRow, CombatView, FactView, ThreatView, fact, fight_of, foe_name, hour_view,
    kind_facts, req_text, threat_view, waits_text,
};
use super::gear_facts;
use super::need::{self, Gear, NeedView, Want};
use super::step_back;
use super::traps::{self, TrapsView};
use super::wear_facts::in_fight;
use super::{Place, page_of, shown_tab, tab_views, tabs};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::overlay::{AwayRow, WonView};
use crate::view::{ButtonView, IconRef, TabView};

/// A place on the path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "five answers about a place, each its own"
)]
pub struct PlaceView {
    /// Its area's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its name, and what it still needs.
    pub words: String,
    /// Its icon.
    pub icon: IconRef,
    /// It can be entered.
    pub open: bool,
    /// It is the one shown.
    pub shown: bool,
    /// The fight is in it.
    pub fought: bool,
    /// It is open and nothing has been killed there yet.
    pub fresh: bool,
    /// A goblin camp waits in it (ticket 0332).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub camp: bool,
    /// The great beast that is in it (ticket 0333): its id and its icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beast: Option<(String, IconRef)>,
}

/// The place in the path of the area that is shown: the one picked, else the
/// one fought in, else the last that is open.
pub fn shown(sim: &Sim, picked: Option<u16>) -> usize {
    let areas = path(sim);
    let fought = fight_of(&sim.world.activity).map(|f| f.area);
    let at = |area: AreaId| areas.iter().position(|&a| a == area);
    let open = |&area: &AreaId| {
        let def = sim.content.areas.get(area);
        sim.first_unmet(&def.requires).is_none()
    };
    let picked = picked.map(usize::from).filter(|&n| n < areas.len());
    picked
        .or_else(|| at(fought?))
        .or_else(|| areas.iter().rposition(open))
        .unwrap_or(0)
}

/// The areas from the first to open to the last.
pub fn path(sim: &Sim) -> Vec<AreaId> {
    let areas = sim.content.areas.iter();
    let mut areas: Vec<_> = areas.map(|(id, def)| (def.level(), id)).collect();
    areas.sort_unstable();
    areas.into_iter().map(|(_, id)| id).collect()
}

/// The path, the place at `shown` lit.
pub fn places(sim: &Sim, shown: usize, text: &Text<'_>, fmt: &Fmt) -> Vec<PlaceView> {
    let fought = fight_of(&sim.world.activity).map(|f| f.area);
    let kills = &sim.world.records.kills;
    let here = sim.world.hunt.uniques.here;
    let view = |(n, area): (usize, AreaId)| {
        let def = sim.content.areas.get(area);
        let needs = sim.first_unmet(&def.requires);
        let open = needs.is_none();
        let name = text.get(&format!("area.{}", def.id));
        let words = needs.map(|req| {
            let needs = req_text(sim, req, text, fmt);
            let words = [("name", &name as _), ("needs", &needs as _)];
            text.ctx().text_with("combat.place_needs", &words)
        });
        PlaceView {
            id: def.id.clone(),
            words: words.unwrap_or_else(|| name.clone()),
            name,
            icon: IconRef::new(def.icon.clone()),
            open,
            shown: n == shown,
            fought: fought == Some(area),
            fresh: open && !def.foes.iter().any(|(c, _)| kills.contains_key(c)),
            camp: camps::waits_in(sim, area),
            beast: here.filter(|h| h.area == area).map(|h| {
                let def = sim.content.creatures.get(h.creature);
                (def.id.clone(), IconRef::new(def.icon.clone()))
            }),
        }
    };
    path(sim).into_iter().enumerate().map(view).collect()
}

/// What `event` is in the hunt's words, with its icon: a place that opened,
/// a great beast that came or went, an alpha or a beast beaten, an easier foe
/// picked.
pub fn news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<(String, String)> {
    let content = &sim.content;
    let ctx = text.ctx();
    let icon = |c: CreatureId| content.creatures.get(c).icon.clone();
    let named = |key: &str, creature: CreatureId| {
        let name = foe_name(sim, creature, text);
        (ctx.text_with(key, &[("name", &name)]), icon(creature))
    };
    match event {
        Event::Whole { skill, level } => {
            let opens =
                |req: &Req| matches!(req, Req::Skill(s, at) if s == skill && at.whole() == *level);
            let mut areas = content.areas.iter();
            let (_, area) = areas.find(|(_, area)| area.requires.iter().any(opens))?;
            let name = text.get(&format!("area.{}", area.id));
            let words = ctx.text_with("toast.place", &[("name", &name)]);
            Some((words, area.icon.clone()))
        }
        Event::Combat(CombatEvent::Killed { creature, prefix }) => {
            let alpha = prefix.is_some_and(|p| content.prefixes.get(p).extra.is_some());
            alpha.then(|| named("toast.alpha", *creature))
        }
        Event::Beast(BeastEvent::Came { beast, .. }) => Some(named("toast.beast", *beast)),
        Event::Beast(BeastEvent::Left { beast, .. }) => Some(named("toast.beast_left", *beast)),
        Event::Beast(BeastEvent::Lost { beast, .. }) => Some(named("toast.beast_lost", *beast)),
        Event::Combat(CombatEvent::BeastBeaten { beast, .. }) => {
            Some(named("toast.beast_beaten", *beast))
        }
        Event::Combat(CombatEvent::Settled { to, .. }) => Some(named("toast.settled", *to)),
        _ => None,
    }
}

/// A great beast that was beaten, and what it left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Won {
    /// The beast.
    pub beast: CreatureId,
    /// What it paid.
    pub coins: u64,
    /// What it left but for its corpse, and how many of each.
    pub goods: Vec<(ItemId, u64)>,
}

/// What `beast` always leaves but for its corpse, which is cut up in time.
pub fn leaves(content: &Content, beast: CreatureId) -> Vec<ItemId> {
    let loot = content.loot.get(content.creatures.get(beast).loot);
    // check-text: not player text, a tag
    let corpse = content.tags.get("corpse");
    let is_corpse =
        |item: ItemId| corpse.is_some_and(|t| content.items.get(item).tags.contains(&t));
    let all = loot.always.iter().map(|row| row.item);
    all.filter(|&item| !is_corpse(item)).collect()
}

/// What came in with `event`: the thing and how many.
const fn came_in(event: &Event) -> Option<(ItemId, u64)> {
    match event {
        Event::Got { key, count, .. } => Some((key.item, *count)),
        Event::Made { item, .. } => Some((*item, 1)),
        _ => None,
    }
}

/// The great beast beaten in `events`, if one was.
pub fn won(events: &[Event], sim: &Sim) -> Option<Won> {
    let (beast, coins) = events.iter().find_map(|e| match e {
        Event::Combat(CombatEvent::BeastBeaten { beast, coins }) => Some((*beast, coins.0)),
        _ => None,
    })?;
    let of = |item| {
        let came = events.iter().filter_map(came_in);
        let count = came.filter(|(i, _)| *i == item).map(|(_, n)| n).sum();
        (item, count)
    };
    let goods = leaves(&sim.content, beast).into_iter().map(of);
    Some(Won {
        beast,
        coins,
        goods: goods.filter(|(_, n)| *n > 0).collect(),
    })
}

/// Whether the box of `won` tells of `event`.
pub fn tells(won: &Won, event: &Event) -> bool {
    match event {
        Event::Combat(CombatEvent::BeastBeaten { .. }) => true,
        Event::Coins { delta } => u64::try_from(*delta) == Ok(won.coins),
        _ => came_in(event).is_some_and(|(item, _)| won.goods.iter().any(|(i, _)| *i == item)),
    }
}

/// What the first win over `beast` gives for good, in words; nothing after it, or
/// for one that gives nothing. `before` is how often it was beaten before.
fn first_win(
    sim: &Sim,
    (beast, before): (CreatureId, u32),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let mods = &sim.content.creatures.get(beast).mods;
    let gives = mods.iter().filter_map(|m| in_fight(m, 1, text, fmt));
    let gives: Vec<String> = gives.collect();
    let gives = gives.join(&text.get("combat.drop_sep"));
    let first = before == 0 && !gives.is_empty();
    first.then(|| text.ctx().text_with("won.for_good", &[("gives", &gives)]))
}

/// How often `beast` was beaten.
fn times_beaten(sim: &Sim, beast: CreatureId) -> u32 {
    sim.world.hunt.beasts.get(&beast).map_or(0, |b| b.beaten)
}

/// The box that tells of `won`.
pub fn won_view(won: &Won, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> WonView {
    let content = &sim.content;
    let def = content.creatures.get(won.beast);
    let area = uniques::home(content, won.beast);
    let times = times_beaten(sim, won.beast);
    let goods = won.goods.iter().map(|&(item, n)| {
        let icon = content.items.get(item).icon.clone();
        let count = fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
        (
            IconRef::new(icon),
            count,
            super::item_name(content, item, text),
        )
    });
    let first = first_win(sim, (won.beast, times.saturating_sub(1)), text, fmt);
    WonView {
        id: def.id.clone(),
        icon: IconRef::new(def.icon.clone()),
        place_id: area.map_or_default(|area| content.areas.get(area).id.clone()),
        name: foe_name(sim, won.beast, text),
        coins: won.coins,
        goods: goods.collect(),
        tab: page(content),
        line: match first {
            Some(gives) => text.ctx().text_with("won.first", &[("gives", &gives)]),
            None => text.ctx().text_with("won.times", &[("n", &times)]),
        },
    }
}

/// The great beasts beaten in `report`, and the things they left, which the
/// report tells of with them and nowhere else.
pub fn away_wins(report: &AwayReport, sim: &Sim) -> Vec<(CreatureId, Vec<ItemId>)> {
    let kills = report.kills.keys().copied();
    let beasts = kills.filter(|&c| uniques::home(&sim.content, c).is_some());
    let mut told = BTreeSet::new();
    let own = |beast| {
        let all = leaves(&sim.content, beast).into_iter();
        // Two of them may leave the same.
        let new = all.filter(|item| told.insert(*item));
        (beast, new.collect())
    };
    beasts.map(own).collect()
}

/// The away report's rows of the great beasts beaten: each, what its first win
/// gives, and what it left.
pub fn away_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<AwayRow> {
    let content = &sim.content;
    let mut rows = Vec::new();
    for (beast, goods) in away_wins(report, sim) {
        let def = content.creatures.get(beast);
        let n = report.kills.get(&beast).copied().unwrap_or(0);
        let before = times_beaten(sim, beast).saturating_sub(n);
        let first = first_win(sim, (beast, before), text, fmt);
        let name = foe_name(sim, beast, text);
        rows.push(AwayRow {
            id: def.id.clone(),
            icon: IconRef::new(def.icon.clone()),
            name: name.clone(),
            value: first.unwrap_or_else(|| text.get("away.beast_beaten")),
            note: fmt.count(n.into()),
            raw: (n.into(), 0),
            ..AwayRow::default()
        });
        for item in goods {
            let got = report.got.iter().filter(|(key, _)| key.item == item);
            let n: u64 = got.map(|(_, (n, _))| n).sum();
            if n == 0 {
                continue;
            }
            let def = content.items.get(item);
            let words = [("name", &name as _)];
            let n = i64::try_from(n).unwrap_or(i64::MAX);
            rows.push(AwayRow {
                id: def.id.clone(),
                icon: IconRef::new(def.icon.clone()),
                name: super::item_name(content, item, text),
                value: text.ctx().text_with("away.beast_goods", &words),
                note: fmt.count(n),
                raw: (n, 0),
                ..AwayRow::default()
            });
        }
    }
    rows
}

/// The away report's lines on the great beasts that moved on, and on one that
/// turned up and is still here.
pub fn told(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Vec<String> {
    let left = report.hunt.beasts.left.iter().map(|&beast| {
        let name = foe_name(sim, beast, text);
        text.ctx().text_with("away.beast_left", &[("name", &name)])
    });
    // Lost to again and again, it is told once.
    let lost: BTreeSet<CreatureId> = report.hunt.beasts.lost.iter().copied().collect();
    let lost = lost.into_iter().map(|beast| {
        let name = foe_name(sim, beast, text);
        text.ctx().text_with("away.beast_lost", &[("name", &name)])
    });
    let here = sim.world.hunt.uniques.here;
    let here = here.filter(|h| report.hunt.beasts.came.contains(&h.creature));
    let words = here.map(|here| {
        let (name, place) = names(sim, &here, text);
        let stays = stays(sim, &here, text);
        let words = [
            ("name", &name as _),
            ("place", &place as _),
            ("stays", &stays as _),
        ];
        text.ctx().text_with("away.beast", &words)
    });
    lost.chain(left).chain(words).collect()
}

/// The names of the great beast that is `here` and of its place.
fn names(sim: &Sim, here: &Here, text: &Text<'_>) -> (String, String) {
    let area = &sim.content.areas.get(here.area).id;
    let place = text.get(&format!("area.{area}"));
    (foe_name(sim, here.creature, text), place)
}

/// How long the great beast that is `here` stays, in words.
fn stays(sim: &Sim, here: &Here, text: &Text<'_>) -> String {
    let until = uniques::leaves_at(&sim.content, &sim.world, here);
    let left = until.0.saturating_sub(sim.world.now.0);
    let hour = Steps::secs(3_600).0;
    // In days from a day and a half on, then in hours.
    let (key, n) = if left >= 36 * hour {
        ("combat.beast.days", (left + 12 * hour) / (24 * hour))
    } else {
        ("combat.beast.hours", left.div_ceil(hour).max(1))
    };
    text.ctx().text_with(key, &[("n", &n)])
}

/// The number of the visit of the great beast that is here.
pub fn visit(sim: &Sim) -> Option<u32> {
    let uniques = &sim.world.hunt.uniques;
    uniques.here.map(|_| uniques.shown)
}

/// The great beast that is here while the character fights it, rests for the next
/// round or lies dead before it.
pub fn bout(sim: &Sim) -> Option<Here> {
    let fought = uniques::fought(&sim.content, &sim.world);
    let here = sim.world.hunt.uniques.here;
    here.filter(|h| fought == Some((h.area, h.creature)))
}

/// Whether the great beast that is here is fought.
pub fn fought(sim: &Sim) -> bool {
    bout(sim).is_some()
}

/// The text `key` with the round that is on or comes next against the beast that is
/// `here`, of how many, and the wounds a rest ends at.
pub fn round_text(sim: &Sim, here: &Here, key: &str, text: &Text<'_>) -> String {
    let of = sim.content.tuning.hunt.uniques.rounds;
    let n = hunt::rounds(&sim.world, here.creature) + 1;
    let at = sim.content.tuning.combat.return_at.0 / rules::Ql::SCALE;
    let words = [("n", &n as _), ("of", &of as _), ("at", &at as _)];
    text.ctx().text_with(key, &words)
}

/// What the character does between the rounds against the beast that is `here`, and
/// what after the last.
fn after_text(sim: &Sim, here: &Here, text: &Text<'_>) -> String {
    let ctx = text.ctx();
    // check-text: not player text, text keys
    let between = text.get(if sim.world.settings.no_butcher {
        "combat.beast.between"
    } else {
        "combat.beast.between_cut"
    });
    let after = if let Some(work) = waits_text(sim, text) {
        ctx.text_with("combat.beast.after", &[("work", &work)])
    } else {
        let (_, place) = names(sim, here, text);
        ctx.text_with("combat.beast.after_here", &[("place", &place)])
    };
    format!("{between} {after}")
}

/// The tab of `page` with the great beasts, if it has one.
pub fn tab_of(page: &PageDef) -> Option<u8> {
    let mut tabs = page.tabs.iter();
    let at = tabs.position(|t| t.layout == Some(PageLayout::Beasts))?;
    u8::try_from(at).ok()
}

/// The page and the tab with the great beasts.
pub fn page(content: &Content) -> Option<Place> {
    let mut pages = content.pages.iter();
    pages.find_map(|(_, page)| {
        Some(Place {
            page: page.id.clone(),
            tab: tab_of(page)?,
            ..Place::default()
        })
    })
}

/// The great beast that is here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HereView {
    /// Its creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its place's id, for what is behind it.
    pub place_id: String,
    /// Its place's name.
    pub place: String,
    /// How it measures up to the character.
    pub threat: Option<ThreatView>,
    /// Its place's icon.
    pub place_icon: IconRef,
    /// Its wounds and the health they are of.
    pub wounds: (u32, u32),
    /// The same in words.
    pub health: String,
    /// The chance to win, the rounds there are left for it, how long it takes, how
    /// long it stays, what it hits with, what it takes more and less of, and what
    /// the first win gives.
    pub facts: Vec<FactView>,
    /// What would better the chance, the most first, each with where it is had;
    /// empty when nothing is needed.
    pub helps: Vec<NeedView>,
    /// The words before them.
    pub helps_label: String,
    /// What beating it pays, in copper.
    pub prize: u64,
    /// Goes and fights it: disabled while it can't be, or is fought already.
    pub fight: ButtonView,
    /// Its place and itself, for the command.
    #[serde(skip)]
    pub at: Option<(AreaId, CreatureId)>,
}

/// A great beast that isn't here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BeastView {
    /// Its creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its place's name.
    pub place: String,
    /// It may turn up, or did.
    pub known: bool,
    /// How often it was beaten, or the level it turns up from.
    pub note: String,
    /// What beating it pays, in copper.
    pub prize: u64,
}

/// The Great beasts tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BeastsView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// How they come, or that there are none where the content has none; empty
    /// while one is here.
    pub about: String,
    /// The one that is here.
    pub here: Option<HereView>,
    /// That none is, while none is.
    pub none: String,
    /// The fight with it, while there is one: the same as the Places tab has of any
    /// other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fight: Option<CombatView>,
    /// The trap slot, for the one that is here before it is fought.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traps: Option<TrapsView>,
    /// What the character does between the rounds and after the last, while it is
    /// fought.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// The others, by the level each turns up from; none while one is fought.
    pub beasts: Vec<BeastView>,
    /// The label of what one pays.
    pub pays_label: String,
}

/// The tabs of the page `ui` shows, and the one shown.
pub fn page_tabs(sim: &Sim, ui: &UiState, text: &Text<'_>) -> Vec<TabView> {
    let Some((_, page)) = page_of(sim, ui) else {
        return Vec::new();
    };
    let tabs = tabs(sim, page);
    tab_views(sim, page, &tabs, shown_tab(ui, tabs.len()), text)
}

/// The Great beasts tab of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> BeastsView {
    let areas = sim.content.areas.iter();
    let all =
        areas.flat_map(|(area, def)| def.beasts.iter().map(move |&(c, from)| (from, area, c)));
    let mut all: Vec<_> = all.collect();
    all.sort_unstable();
    let here = sim.world.hunt.uniques.here;
    let others = all.iter().filter(|&&(_, area, creature)| {
        here.is_none_or(|h| (h.area, h.creature) != (area, creature))
    });
    let fighting = sim.content.tuning.combat.fighting;
    let level = fighting.map_or(Pts::ZERO, |s| sim.world.skill(s));
    let none = match all.first().map(|&(from, ..)| from) {
        Some(from) if from > level => {
            let ctx = text.ctx();
            ctx.text_with("combat.beast.first_from", &[("level", &from.whole())])
        }
        Some(from) => next_comes(sim, from, text),
        None => text.get("combat.beast.nowhere"),
    };
    let bout = bout(sim);
    BeastsView {
        tabs: page_tabs(sim, ui, text),
        // The rules of the fight, once there is one to fight.
        about: here.map_or_default(|_| {
            // check-text: not player text, text keys
            text.get(match bout {
                Some(_) => "combat.beast.about_fight",
                None => "combat.beast.about",
            })
        }),
        fight: bout.map(|here| CombatView {
            // What is behind the fighters.
            place: AreaRow {
                id: sim.content.areas.get(here.area).id.clone(),
                ..AreaRow::default()
            },
            ..fight::panels(sim, ui, Some(here.area), text, fmt)
        }),
        traps: here
            .filter(|_| bout.is_none())
            .and_then(|here| traps::build(sim, ui, Some((here.creature, None)), text, fmt)),
        after: bout.map_or_default(|here| after_text(sim, &here, text)),
        here: here.map(|here| here_view(sim, &here, text, fmt)),
        none: if here.is_some() { String::new() } else { none },
        beasts: others
            .filter(|_| bout.is_none())
            .map(|&at| beast(sim, at, level, text))
            .collect(),
        pays_label: text.get("combat.beast.pays"),
    }
}

/// When the next great beast comes, by the rules' own numbers: the first of all
/// after the level `first_from` is reached.
fn next_comes(sim: &Sim, first_from: Pts, text: &Text<'_>) -> String {
    let t = &sim.content.tuning.hunt.uniques;
    // check-text: not player text, text keys
    let (key, (from, to)) = if sim.world.hunt.uniques.shown == 0 {
        ("combat.beast.none_first", t.first)
    } else {
        ("combat.beast.none", t.wait)
    };
    let time = span(from.0, to.0, text);
    let words = [("time", &time as _), ("level", &first_from.whole() as _)];
    text.ctx().text_with(key, &words)
}

/// The time between `from` and `to` in words: `1 to 2.5 days`, `6 to 18 hours`.
pub fn span(from: Steps, to: Steps, text: &Text<'_>) -> String {
    let hour = Steps::secs(3_600).0;
    let days = from.0 >= 24 * hour;
    // In halves, which a day and a half is told in.
    let half = if days { 12 * hour } else { hour / 2 };
    let say = |time: Steps| {
        let halves = time.0 / half;
        let part = if halves.is_multiple_of(2) {
            String::new()
        } else {
            format!("{}5", text.get("fmt.decimal"))
        };
        format!("{}{part}", halves / 2)
    };
    // check-text: not player text, text keys
    let key = if days {
        "combat.span_days"
    } else {
        "combat.span_hours"
    };
    let words = [("from", &say(from) as _), ("to", &say(to) as _)];
    text.ctx().text_with(key, &words)
}

/// At these odds or worse a great beast is too strong.
const HOPELESS: u8 = 4;

/// The chance to win of `odds` in a hundred, in words: to the nearest five, as
/// it is an estimate.
pub fn odds_text(odds: u8, text: &Text<'_>) -> String {
    match odds {
        ..=HOPELESS => text.get("combat.beast.odds_none"),
        96.. => text.get("combat.beast.odds_sure"),
        _ => {
            let n = (odds + 2) / 5 * 5;
            text.ctx()
                .text_with("combat.beast.odds_about", &[("n", &n)])
        }
    }
}

/// The three things that would better the chance against `beast` most, each a
/// link to where it is had.
fn helps(sim: &Sim, beast: CreatureId, text: &Text<'_>) -> Vec<NeedView> {
    let kind = gear_facts::kind_word(sim.content.creatures.get(beast).kind, text);
    let need = |help: &Help| {
        // check-text: not player text, text keys
        let (key, want) = match help {
            Help::Armor => ("combat.help.armor", Want::Better(Gear::Armor)),
            Help::Weapon => ("combat.help.weapon", Want::Better(Gear::Weapon)),
            Help::Shield => ("combat.help.shield", Want::Better(Gear::Shield)),
            Help::Meal => ("combat.help.meal", Want::Food),
            Help::Dressings => ("combat.help.dressings", Want::Cure(CureKind::Dressing)),
        };
        let words = text.ctx().text_with(key, &[("kind", &kind)]);
        need::plain(sim, want, true, text).called(words)
    };
    let helps = combat::odds::helps(sim, beast);
    // cut: the three that help the most.
    helps.iter().take(3).map(need).collect()
}

/// The great beast that is `here`.
fn here_view(sim: &Sim, here: &Here, text: &Text<'_>, fmt: &Fmt) -> HereView {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    let def = content.creatures.get(here.creature);
    let (name, place) = names(sim, here, text);
    let fight = fight_of(&world.activity).filter(|f| f.pick == Some(here.creature));
    let foe = fight.and_then(|f| f.foe.as_ref());
    let foe = foe.filter(|foe| foe.creature == here.creature);
    let wounds = foe.map_or_else(
        || hunt::wounds(content, world, here.creature),
        |foe| foe.wounds,
    );
    let on = fought(sim);
    let odds = combat::odds::odds(sim, here.creature);
    let mut facts = Vec::new();
    if let Some(odds) = odds {
        facts.push(fact("combat.beast.odds", odds_text(odds, text), text));
    }
    let most = content.tuning.hunt.uniques.rounds;
    let left = most.saturating_sub(hunt::rounds(world, here.creature));
    let words = [("left", &left as _), ("of", &most as _)];
    let rounds = ctx.text_with("combat.beast.of_rounds", &words);
    facts.push(fact("combat.beast.rounds", rounds, text));
    let stays = if on {
        text.get("combat.beast.stays_fought")
    } else {
        stays(sim, here, text)
    };
    let takes = combat::pace::to_beat(sim, here.creature);
    let takes = takes.map(|steps| {
        let minute = Steps::secs(60).0;
        match steps.div_ceil(minute) {
            n @ ..60 => ctx.text_with("food.minutes", &[("n", &n)]),
            n => fmt.duration_steps(n * minute),
        }
    });
    // The chance says it all of one that can't be won.
    if let Some(takes) = takes.filter(|_| odds.is_some_and(|odds| odds > HOPELESS)) {
        facts.push(fact("combat.beast.takes", takes, text));
    }
    facts.push(fact("combat.beast.stays", stays, text));
    // While it is fought its own panel has the rest.
    let hour = hour_view(sim, &[(here.creature, None, 1)], text, fmt);
    if let Some(hour) = hour.filter(|_| !on) {
        facts.push(fact("pages.label_gain", hour.gain, text));
    }
    if !on {
        facts.extend(kind_facts(sim, def, false, text, fmt));
    }
    let beaten = world
        .hunt
        .beasts
        .get(&here.creature)
        .map_or(0, |b| b.beaten);
    if beaten > 0 {
        facts.push(fact("combat.beast.wins", beaten.to_string(), text));
    } else {
        let gives = def.mods.iter().filter_map(|m| in_fight(m, 1, text, fmt));
        for gives in gives {
            facts.push(fact("combat.beast.first_win", gives, text));
        }
    }
    let health = def.wounds_max.less(wounds);
    let (left, of) = [health, def.wounds_max]
        .map(|w| w.0 / rules::Ql::SCALE)
        .into();
    let words = [("left", &left as _), ("of", &of as _)];
    HereView {
        id: def.id.clone(),
        name,
        icon: IconRef::new(def.icon.clone()).with_book(Some(Entry::Creature(here.creature))),
        place_id: content.areas.get(here.area).id.clone(),
        place,
        place_icon: IconRef::new(content.areas.get(here.area).icon.clone()),
        threat: threat_view(sim, here.creature, None, text),
        wounds: (wounds.0, def.wounds_max.0),
        health: ctx.text_with("combat.beast.health", &words),
        facts,
        helps: helps(sim, here.creature, text),
        helps_label: text.get("combat.beast.helps"),
        prize: def.prize.0,
        fight: ButtonView {
            label: text.get(if on {
                "combat.beast.fighting"
            } else {
                "combat.beast.fight"
            }),
            enabled: !on && combat::engageable(sim, here.area, Some(here.creature)).is_ok(),
            lit: true,
        },
        at: Some((here.area, here.creature)),
    }
}

/// The great beast `creature` of `area`, which turns up from the level `from`,
/// to a character of `level`.
pub fn beast(
    sim: &Sim,
    (from, area, creature): (Pts, AreaId, CreatureId),
    level: Pts,
    text: &Text<'_>,
) -> BeastView {
    let content = &sim.content;
    let ctx = text.ctx();
    let def = content.creatures.get(creature);
    let place = &content.areas.get(area).id;
    let beaten = sim.world.hunt.beasts.get(&creature);
    let beaten = beaten.map_or(0, |b| b.beaten);
    let note = match beaten {
        0 if level < from => ctx.text_with("combat.beast.from", &[("level", &from.whole())]),
        0 => text.get("combat.beast.unbeaten"),
        times => ctx.text_with("combat.beast.beaten", &[("times", &times)]),
    };
    BeastView {
        id: def.id.clone(),
        name: foe_name(sim, creature, text),
        icon: IconRef::new(def.icon.clone()).with_book(Some(Entry::Creature(creature))),
        place: text.get(&format!("area.{place}")),
        known: beaten > 0 || level >= from,
        note,
        prize: def.prize.0,
    }
}

/// What a click on the Great beasts tab asks for: a tab, the fight, or what the
/// fight's panels do.
pub fn input(view: &BeastsView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let fought = view.fight.as_ref().and_then(|f| f.you.traps.as_ref());
    let traps = view.traps.as_ref().or(fought);
    let line = view.fight.as_ref().map(|f| &f.you.step_back);
    let asked = step_back::input(line, ui, pointer);
    if let Some(asked) = asked.or_else(|| traps::input(traps, ui, pointer)) {
        return asked;
    }
    let pressed = pointer.clicked.filter(|hit| hit.widget == widget::BUTTON);
    if let Some((fight, hit)) = view.fight.as_ref().zip(pressed) {
        return fight::press(fight, ui, hit.item);
    }
    let clicked = item_of(pointer.clicked, widget::CREATURE).is_some();
    let here = view.here.as_ref().filter(|b| clicked && b.fight.enabled);
    let engage = |(area, creature)| {
        let creature = Some(creature);
        Intent::Run(Command::Fight(FightCmd::Engage { area, creature }))
    };
    here.and_then(|b| b.at).map(engage).into_iter().collect()
}
