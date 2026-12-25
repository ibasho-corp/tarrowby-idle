//! What a fighter comes back for (`docs/design/combat.md` §10, §12; tickets
//! 0330 and 0331): the path of places at the head of the combat page
//! ([`PlaceView`]), and its Great beasts tab ([`BeastsView`]): the places'
//! great beasts, along the path.
//!
//! A click on a place shows it (`PLACE` hits); a click on a great beast
//! fights it (`CREATURE` hits).

use rules::away::AwayReport;
use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::kinds::action::Req;
use rules::hunt::{self, Lair};
use rules::ids::{AreaId, CreatureId};
use rules::units::Steps;
use rules::{Command, Event, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::camps;
use super::cards::item_of;
use super::combat::{ThreatView, fight_of, foe_name, req_text, threat_view};
use super::{page_of, shown_tab, tab_views, tabs};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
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
    /// The great beast that is in it (ticket 0333).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beast: Option<IconRef>,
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
            fresh: open && hunt::kills_in(&sim.content, &sim.world, area) == 0,
            camp: camps::waits_in(sim, area),
            beast: None,
        }
    };
    path(sim).into_iter().enumerate().map(view).collect()
}

/// What `event` is in the hunt's words, with its icon: a place that opened,
/// a great beast that can be fought, an alpha or a beast beaten, an easier foe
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
        Event::Combat(CombatEvent::BeastOpened { beast }) => Some(named("toast.beast", *beast)),
        Event::Combat(CombatEvent::BeastBeaten { beast, .. }) => {
            Some(named("toast.beast_beaten", *beast))
        }
        Event::Combat(CombatEvent::Settled { to, .. }) => Some(named("toast.settled", *to)),
        _ => None,
    }
}

/// The away report's lines on great beasts that turned up (ticket 0333).
pub fn told(_report: &AwayReport, _sim: &Sim, _text: &Text<'_>) -> Vec<String> {
    Vec::new()
}

/// What stands in the way of the great beast that is as `lair`, in words.
pub fn lair_text(lair: Lair, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let ctx = text.ctx();
    match lair {
        Lair::Open => None,
        Lair::Closed { kills, of } => {
            Some(ctx.text_with("combat.beast.closed", &[("kills", &kills), ("of", &of)]))
        }
        Lair::Away(left) => {
            Some(ctx.text_with("combat.beast.away", &[("time", &hours(left, fmt))]))
        }
    }
}

/// `left` to the minute.
fn hours(left: Steps, fmt: &Fmt) -> String {
    let minute = Steps::secs(60).0;
    fmt.duration_steps(left.0.div_ceil(minute) * minute)
}

/// A great beast.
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
    /// It has shown itself: enough was killed in its place.
    pub known: bool,
    /// What is in the way, or how it stands.
    pub note: String,
    /// How often it was beaten, in words, once it was.
    pub beaten: Option<String>,
    /// How it measures up to the character.
    pub threat: Option<ThreatView>,
    /// What beating it pays, in copper.
    pub prize: u64,
    /// Goes and fights it: disabled while it can't be, or is fought already.
    pub fight: ButtonView,
    /// Its place and itself, for the command.
    #[serde(skip)]
    pub at: Option<(AreaId, CreatureId)>,
}

/// The Great beasts tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BeastsView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// How they come and what beating one gives; that there are none yet
    /// where the content has none.
    pub about: String,
    /// The great beasts, along the path.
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
    let areas = path(sim).into_iter();
    let beasts: Vec<_> = areas.filter_map(|a| beast(sim, a, text, fmt)).collect();
    let about = if beasts.is_empty() {
        "combat.beast.none"
    } else {
        "combat.beast.about"
    };
    BeastsView {
        tabs: page_tabs(sim, ui, text),
        about: text.get(about),
        beasts,
        pays_label: text.get("combat.beast.pays"),
    }
}

/// The great beast of `area`, if it has one.
fn beast(sim: &Sim, area: AreaId, text: &Text<'_>, fmt: &Fmt) -> Option<BeastView> {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    let (creature, lair) = hunt::lair(content, world, area)?;
    let def = content.creatures.get(creature);
    let area_def = content.areas.get(area);
    let locked = sim.first_unmet(&area_def.requires);
    let beaten = world.hunt.beasts.get(&creature).map_or(0, |b| b.beaten);
    let note = match (locked, lair_text(lair, text, fmt)) {
        (Some(req), _) => req_text(sim, req, text, fmt),
        (None, Some(words)) => words,
        (None, None) => {
            let left = def.wounds_max.less(hunt::wounds(content, world, creature));
            let health = fmt.count(i64::from(left.0 / rules::Ql::SCALE));
            ctx.text_with("combat.beast.health", &[("health", &health)])
        }
    };
    let on = fight_of(&world.activity).is_some_and(|f| f.pick == Some(creature));
    let label = if on {
        "combat.beast.fighting"
    } else {
        "combat.beast.fight"
    };
    Some(BeastView {
        id: def.id.clone(),
        name: foe_name(sim, creature, text),
        icon: IconRef::new(def.icon.clone()),
        place: text.get(&format!("area.{}", area_def.id)),
        known: beaten > 0 || (locked.is_none() && !matches!(lair, Lair::Closed { .. })),
        note,
        beaten: (beaten > 0).then(|| ctx.text_with("combat.beast.beaten", &[("times", &beaten)])),
        threat: threat_view(sim, creature, None, text),
        prize: def.prize.0,
        fight: ButtonView {
            label: text.get(label),
            enabled: !on && combat::engageable(sim, area, Some(creature)).is_ok(),
            lit: true,
        },
        at: Some((area, creature)),
    })
}

/// What a click on the Great beasts tab asks for.
pub fn input(view: &BeastsView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let beast = item_of(pointer.clicked, widget::CREATURE).and_then(|n| view.beasts.get(n));
    let at = beast.filter(|b| b.fight.enabled).and_then(|b| b.at);
    let engage = |(area, creature)| {
        let creature = Some(creature);
        Intent::Run(Command::Fight(FightCmd::Engage { area, creature }))
    };
    at.map(engage).into_iter().collect()
}
