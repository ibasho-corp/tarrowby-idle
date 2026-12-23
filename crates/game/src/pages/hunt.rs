//! What a fighter comes back for (`docs/design/combat.md` §10, §12; tickets
//! 0330 and 0331): the path of places at the head of the combat page
//! ([`PlaceView`]), and its Bounties tab ([`BountiesView`]): the three
//! bounties on the board, and the places' great beasts under them.
//!
//! A click on a place shows it (`PLACE` hits); a click on a bounty's Fight
//! goes for its creature in the newest place it lives in, on Swap takes
//! another in its stead; a click on a great beast fights it (`CREATURE`
//! hits).

use rules::combat::board::{self, Bounty};
use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::kinds::action::Req;
use rules::hunt::{self, Lair};
use rules::ids::{AreaId, CreatureId};
use rules::units::Steps;
use rules::{Command, Event, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::combat::{ThreatView, fight_of, foe_name, req_text, threat_view};
use super::{BarView, page_of, shown_tab, tab_views, tabs};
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
    reason = "four answers about a place, each its own"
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
        }
    };
    path(sim).into_iter().enumerate().map(view).collect()
}

/// What `event` is in the hunt's words, with its icon: a place that opened,
/// a great beast that can be fought, an alpha or a beast beaten, a bounty
/// paid, an easier foe picked.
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
            let mut areas = content.areas.iter();
            let beast = areas.any(|(_, area)| area.beast.is_some_and(|(b, _)| b == *creature));
            if beast {
                return Some(named("toast.beast_beaten", *creature));
            }
            alpha.then(|| named("toast.alpha", *creature))
        }
        Event::Combat(CombatEvent::BeastOpened { beast }) => Some(named("toast.beast", *beast)),
        Event::Combat(CombatEvent::BountyPaid { creature, .. }) => {
            Some(named("toast.bounty", *creature))
        }
        Event::Combat(CombatEvent::Settled { to, .. }) => Some(named("toast.settled", *to)),
        _ => None,
    }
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

/// A bounty, or the place of the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BountyView {
    /// The creature asked for, its id; empty while none is.
    pub id: String,
    /// Its icon.
    pub icon: IconRef,
    /// What to do (`Beat 20 fen adders`), or that a new one comes.
    pub words: String,
    /// Where the creature lives.
    pub place: String,
    /// The kills so far, of how many.
    pub done: (u32, u32),
    /// The same as text.
    pub done_text: String,
    /// What it pays, in copper.
    pub pays: u64,
    /// How its creature measures up.
    pub threat: Option<ThreatView>,
    /// Goes and fights it: disabled while it is what is fought.
    pub fight: ButtonView,
    /// Takes another in its place.
    pub swap: ButtonView,
    /// The wait for a new one, while there is none.
    pub next: Option<BarView>,
    /// Where the click goes, for the command.
    #[serde(skip)]
    pub at: Option<(AreaId, CreatureId)>,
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
    /// It can be fought now.
    pub open: bool,
    /// What is in the way, or how it stands.
    pub note: String,
    /// How often it was beaten, in words, once it was.
    pub beaten: Option<String>,
    /// Its place and itself, for the command.
    #[serde(skip)]
    pub at: Option<(AreaId, CreatureId)>,
}

/// The Bounties tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BountiesView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The bounties' heading.
    pub title: String,
    /// The bounties, in the board's order; none before the board opens.
    pub bounties: Vec<BountyView>,
    /// While there is no board: when it opens.
    pub closed: Option<String>,
    /// How they work.
    pub about: String,
    /// The beasts' heading.
    pub beasts_title: String,
    /// The great beasts, along the path; none where the content has none.
    pub beasts: Vec<BeastView>,
    /// What beating one gives.
    pub beasts_about: String,
    /// The label of a bounty's pay.
    pub pays_label: String,
}

/// The `BUTTON` items of the Bounties tab: two a bounty.
pub mod item {
    /// The first bounty's Fight.
    pub const FIGHT: u32 = 10;
    /// The first bounty's Swap.
    pub const SWAP: u32 = 20;
}

/// The tabs of the page `ui` shows, and the one shown.
pub fn page_tabs(sim: &Sim, ui: &UiState, text: &Text<'_>) -> Vec<TabView> {
    let Some((_, page)) = page_of(sim, ui) else {
        return Vec::new();
    };
    let tabs = tabs(sim, page);
    tab_views(sim, page, &tabs, shown_tab(ui, tabs.len()), text)
}

/// The newest place that is open where `creature` lives.
fn home(sim: &Sim, creature: CreatureId) -> Option<AreaId> {
    let lives = |&area: &AreaId| {
        let mut foes = sim.content.areas.get(area).foes.iter();
        foes.any(|&(c, _)| c == creature)
    };
    let mut areas = path(sim).into_iter().rev().filter(lives);
    let last = areas.clone().next();
    let open = areas.find(|&a| combat::engageable(sim, a, Some(creature)).is_ok());
    open.or(last)
}

/// The Bounties tab of the page `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> BountiesView {
    let content = &sim.content;
    let board = &sim.world.hunt.board;
    let wait = sim.world.hunt.swap_at.0.saturating_sub(sim.world.now.0);
    let areas = path(sim).into_iter();
    let beasts = areas.filter_map(|area| beast(sim, area, text, fmt));
    let closed = board.is_empty().then(|| {
        let level = board::FROM.whole();
        if combat::fights_at(content, &sim.world, board::FROM) {
            text.get("combat.bounty.first")
        } else {
            let words = [("level", &level as _)];
            text.ctx().text_with("combat.bounty.closed", &words)
        }
    });
    let slots = board.iter().map(|slot| match &slot.bounty {
        Some(bounty) => asked(sim, bounty, Steps(wait), text, fmt),
        None => BountyView {
            words: text.get("combat.bounty.next"),
            next: Some(BarView::of(slot.next, fmt)),
            ..BountyView::default()
        },
    });
    BountiesView {
        tabs: page_tabs(sim, ui, text),
        title: text.get("combat.bounty.title"),
        bounties: slots.collect(),
        closed,
        about: text.get("combat.bounty.about"),
        beasts_title: text.get("combat.beast.title"),
        beasts: beasts.collect(),
        beasts_about: text.get("combat.beast.about"),
        pays_label: text.get("combat.bounty.pays"),
    }
}

/// The view of `bounty`; another swap waits for `wait`.
fn asked(sim: &Sim, bounty: &Bounty, wait: Steps, text: &Text<'_>, fmt: &Fmt) -> BountyView {
    let content = &sim.content;
    let ctx = text.ctx();
    let def = content.creatures.get(bounty.creature);
    let at = home(sim, bounty.creature);
    let fight = fight_of(&sim.world.activity);
    let on = fight.is_some_and(|f| f.pick == Some(bounty.creature));
    let name = foe_name(sim, bounty.creature, text);
    let swap = if wait.0 == 0 {
        text.get("combat.bounty.swap")
    } else {
        ctx.text_with("combat.bounty.swap_in", &[("time", &hours(wait, fmt))])
    };
    let able = at.is_some_and(|a| combat::engageable(sim, a, Some(bounty.creature)).is_ok());
    BountyView {
        id: def.id.clone(),
        icon: IconRef::new(def.icon.clone()),
        words: name,
        place: at.map_or_default(|a| text.get(&format!("area.{}", content.areas.get(a).id))),
        done: (bounty.done, bounty.of),
        done_text: ctx.text_with(
            "combat.bounty.done",
            &[("done", &bounty.done), ("of", &bounty.of)],
        ),
        pays: bounty.pays(content).0,
        threat: threat_view(sim, bounty.creature, None, text),
        fight: ButtonView {
            label: text.get(if on {
                "combat.bounty.fighting"
            } else {
                "combat.bounty.fight"
            }),
            enabled: able && !on,
            lit: true,
        },
        swap: ButtonView {
            label: swap,
            enabled: wait.0 == 0,
            lit: false,
        },
        next: None,
        at: at.map(|a| (a, bounty.creature)),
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
    Some(BeastView {
        id: def.id.clone(),
        name: foe_name(sim, creature, text),
        icon: IconRef::new(def.icon.clone()),
        place: text.get(&format!("area.{}", area_def.id)),
        known: beaten > 0 || (locked.is_none() && !matches!(lair, Lair::Closed { .. })),
        open: combat::engageable(sim, area, Some(creature)).is_ok(),
        note,
        beaten: (beaten > 0).then(|| ctx.text_with("combat.beast.beaten", &[("times", &beaten)])),
        at: Some((area, creature)),
    })
}

/// What a click on the Bounties tab asks for.
pub fn input(view: &BountiesView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let engage = |at: Option<(AreaId, CreatureId)>| {
        let (area, creature) = at?;
        let creature = Some(creature);
        let command = FightCmd::Engage { area, creature };
        Some(Intent::Run(Command::Fight(command)))
    };
    if let Some(n) = item_of(pointer.clicked, widget::CREATURE) {
        let beast = view.beasts.get(n).filter(|b| b.open);
        return beast.and_then(|b| engage(b.at)).into_iter().collect();
    }
    let Some(hit) = pointer.clicked.filter(|h| h.widget == widget::BUTTON) else {
        return Vec::new();
    };
    let at = |first: u32| {
        let n = u8::try_from(hit.item.checked_sub(first)?).ok()?;
        Some((n, view.bounties.get(usize::from(n))?))
    };
    if let Some((n, bounty)) = at(item::SWAP) {
        let swap = Intent::Run(Command::Fight(FightCmd::Swap(n)));
        return bounty.swap.enabled.then_some(swap).into_iter().collect();
    }
    let fight = at(item::FIGHT).filter(|(_, b)| b.fight.enabled);
    fight.and_then(|(_, b)| engage(b.at)).into_iter().collect()
}
