//! Goblin camps on the Combat page (`docs/design/combat.md` §14, tickets
//! 0332 and 0312). The Places tab has [`CampView`]: the defenders in the
//! creatures' place while the character is among them, else one line for a
//! camp that waits in the place shown or for chests held. The Camps tab,
//! with a padlock until Fighting is high enough for one, is [`CampsView`]: the
//! camp with its defenders and the switch that goes in by itself, and the chests with what
//! the last ones opened held.

use rules::away::AwayReport;
use rules::bank_cmd::BankCmd;
use rules::caskets;
use rules::content::kinds::creature::{CreatureDef, Role};
use rules::content::kinds::page::PageLayout;
use rules::event::Event;
use rules::hunt::camps::{self, Camp, CampCmd, CampEvent};
use rules::{AreaId, CasketId, Chance, Command, ItemId, PrefixId, Sim};
use serde::Serialize;
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::combat::{
    HourView, ThreatView, foe_name, hour_view, show_fight, threat_view, waits_text,
};
use super::source::fights;
use super::treasure::{CasketRow, lines};
use super::{Place, hunt, item_name, refusal_text, tabs};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The mark of a camp.
// check-text: not player text, an icon id
pub const MARK: &str = "mark.camp";

/// The `BUTTON` items of camps, clear of the Combat page's own.
pub mod item {
    /// Goes into the camp.
    pub const CLEAR: u32 = 40;
    /// Goes in by itself, or not.
    pub const BY_ITSELF: u32 = 41;
    /// Goes to the tab that shows the fight in the camp.
    pub const SHOW: u32 = 44;
    /// Opens every chest.
    pub const OPEN_ALL: u32 = 42;
    /// Goes to the Camps tab.
    pub const SEE: u32 = 43;
    /// Opens a chest of the first kind held, the others after it.
    pub const OPEN: u32 = 50;
}

/// A camp's defender.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct DefenderView {
    /// Its creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its role's mark.
    pub role: Option<IconRef>,
    /// What its role does, in words; nothing for one that only fights.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub does: String,
    /// How it measures up, while it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threat: Option<ThreatView>,
    /// It has fallen.
    pub fallen: bool,
    /// It is the one fought now, or next.
    pub now: bool,
}

/// One line on camps over the creatures of the place shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StripView {
    /// Its icon.
    pub icon: IconRef,
    /// What there is.
    pub words: String,
    /// More on it.
    pub note: String,
    /// How a camp's chief measures up.
    pub threat: Option<ThreatView>,
    /// The skill an hour the goblins in it bring.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hour: Option<HourView>,
    /// Goes into the camp, or to the chests.
    pub button: ButtonView,
    /// The button's item.
    #[serde(skip)]
    pub item: u32,
}

/// What the Places tab shows of camps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CampView {
    /// How strong the camp is that the character is in, in words.
    pub title: String,
    /// Its place.
    pub place: String,
    /// Its place's id and icon.
    pub picture: (String, IconRef),
    /// Its defenders, while the character is among them.
    pub defenders: Vec<DefenderView>,
    /// How many chests it has, in words.
    pub chests: String,
    /// What the character goes back to after it, if anything waits.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// The line, while it isn't.
    pub strip: Option<StripView>,
    /// The place of the Camps tab in its page's.
    #[serde(skip)]
    pub tab: Option<u8>,
}

/// The camp there is, as the Camps tab shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CampCard {
    /// How strong it is, in words.
    pub title: String,
    /// Its place.
    pub place: String,
    /// Its place's id and icon.
    pub picture: (String, IconRef),
    /// How its chief measures up.
    pub threat: Option<ThreatView>,
    /// The skill an hour the goblins in it bring.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hour: Option<HourView>,
    /// Its defenders, in the order they come; none while the character is among them:
    /// the Places tab has the fight.
    pub defenders: Vec<DefenderView>,
    /// How many are left, and its chests.
    pub left: String,
    /// What the character does about it.
    pub note: String,
    /// Goes in, or to where the fight is shown.
    pub clear: ButtonView,
    /// The button's item.
    #[serde(skip)]
    pub item: u32,
    /// Where the fight in it is shown.
    #[serde(skip)]
    pub fight: Option<Place>,
}

/// The Camps tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CampsView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The heads of its two sides.
    pub heads: [String; 2],
    /// The camp there is.
    pub camp: Option<CampCard>,
    /// How camps are found.
    pub about: String,
    /// Goes into camps by itself: its label, and whether it does.
    pub by_itself: ButtonView,
    /// The chests held, the plainest first.
    pub chests: Vec<CasketRow>,
    /// Where chests come from, with none held.
    pub none: String,
    /// Opens them all.
    pub open_all: Option<ButtonView>,
    /// What the last ones opened held: a heading, then each thing, what is found
    /// only in camps first.
    pub opened: Option<(String, Vec<(IconRef, String)>)>,
    /// How many of those are found only in camps.
    pub prizes: usize,
}

/// The words for how strong a camp is.
fn grade_name(sim: &Sim, grade: PrefixId, text: &Text<'_>) -> String {
    text.get(&format!("prefix.{}", sim.content.prefixes.get(grade).id))
}

/// The name of place `area`.
fn place_name(sim: &Sim, area: AreaId, text: &Text<'_>) -> String {
    text.get(&format!("area.{}", sim.content.areas.get(area).id))
}

/// `n` in the words of the text key `one`, or of `many`.
fn counted(n: u32, one: &str, many: &str, text: &Text<'_>) -> String {
    let key = if n == 1 { one } else { many };
    text.ctx().text_with(key, &[("n", &n)])
}

/// The name of `role` in icons and texts.
// check-text: not player text, ids
const fn role_name(role: Role) -> &'static str {
    match role {
        Role::Fighter => "fighter",
        Role::Thrower => "thrower",
        Role::Shield => "shield",
        Role::Healer => "healer",
        Role::Brute => "brute",
        Role::Poisoner => "poisoner",
        Role::Chief => "chief",
    }
}

/// What the role of `def` does, in words; nothing for one that only fights.
fn does(def: &CreatureDef, text: &Text<'_>) -> String {
    let ctx = text.ctx();
    if def.block > Chance::ZERO {
        let share = Fmt::of(ctx).chance(def.block.0);
        return ctx.text_with("camp.role.shield", &[("share", &share)]);
    }
    match def.role {
        Some(role @ (Role::Healer | Role::Brute | Role::Thrower | Role::Poisoner)) => {
            text.get(&format!("camp.role.{}", role_name(role)))
        }
        _ => String::new(),
    }
}

/// The defenders of `camp` in the order they come.
fn defenders(sim: &Sim, camp: &Camp, text: &Text<'_>) -> Vec<DefenderView> {
    let fallen = usize::from(camp.fallen);
    let view = |(n, &creature): (usize, &rules::CreatureId)| {
        let def = sim.content.creatures.get(creature);
        let threat = || threat_view(sim, creature, Some(camp.grade), text);
        DefenderView {
            id: def.id.clone(),
            name: foe_name(sim, creature, text),
            icon: IconRef::new(def.icon.clone()).with_book(Some(Entry::Creature(creature))),
            role: def
                .role
                .map(|role| IconRef::new(format!("role.{}", role_name(role)))),
            does: does(def, text),
            threat: (n >= fallen).then(threat).flatten(),
            fallen: n < fallen,
            now: n == fallen,
        }
    };
    camp.foes.iter().enumerate().map(view).collect()
}

/// The id and the icon of `area`'s picture.
fn picture(sim: &Sim, area: AreaId) -> (String, IconRef) {
    let def = sim.content.areas.get(area);
    let icon = IconRef::new(def.icon.clone());
    (def.id.clone(), icon.with_book(Some(Entry::Area(area))))
}

/// Whether a camp waits in `area` that the character isn't in.
pub fn waits_in(sim: &Sim, area: AreaId) -> bool {
    let camp = sim.world.hunt.camps.camp.as_ref();
    camp.is_some_and(|c| c.area == area)
}

/// Whether camps have something for the player: a chest to open, or a camp the
/// character is not in, won't go into by itself and hasn't given up.
pub fn ready(sim: &Sim) -> bool {
    let camp = sim.world.hunt.camps.camp.as_ref();
    let asks = camp.is_some_and(|c| !c.given_up) && !camps::is_in(&sim.world);
    !camps::chests(sim).is_empty() || (asks && !goes_in(sim))
}

/// Whether the character hunts where the camp is and goes in before its next
/// foe.
fn goes_in(sim: &Sim) -> bool {
    let camp = sim.world.hunt.camps.camp.as_ref();
    let fight = super::combat::fight_of(&sim.world.activity);
    let here = camp
        .zip(fight)
        .is_some_and(|(camp, fight)| camp.area == fight.area);
    here && camps::dares(sim)
}

/// What the Places tab shows of camps in the place `area`; nothing with no
/// camp there and no chest.
pub fn build(sim: &Sim, area: AreaId, text: &Text<'_>, fmt: &Fmt) -> Option<CampView> {
    let camp = sim.world.hunt.camps.camp.as_ref();
    let camp = camp.filter(|c| c.area == area);
    let mut view = CampView {
        tab: camps_tab(sim),
        ..CampView::default()
    };
    if let Some(camp) = camp.filter(|_| camps::is_in(&sim.world)) {
        view.title = grade_name(sim, camp.grade, text);
        view.place = place_name(sim, area, text);
        view.picture = picture(sim, area);
        view.defenders = defenders(sim, camp, text);
        view.chests = counted(camp.chests.into(), "camp.holds_one", "camp.holds", text);
        view.after = waits_text(sim, text).map_or_default(|work| {
            let words = [("work", &work as _)];
            text.ctx().text_with("camp.after", &words)
        });
        return Some(view);
    }
    let strip = if let Some(camp) = camp {
        let chief = camp.chief();
        let left = u32::try_from(camp.left()).unwrap_or(u32::MAX);
        StripView {
            icon: IconRef::new(MARK.to_owned()),
            words: grade_name(sim, camp.grade, text),
            note: counted(left, "camp.left_one", "camp.left", text),
            threat: chief.and_then(|c| threat_view(sim, c, Some(camp.grade), text)),
            hour: hour(sim, camp, text, fmt),
            button: ButtonView {
                label: text.get("camp.clear"),
                enabled: camps::can_clear(sim).is_ok(),
                lit: true,
            },
            item: item::CLEAR,
        }
    } else {
        let held = camps::chests(sim);
        let &(first, _) = held.first()?;
        let count = held.iter().map(|&(_, n)| n).sum();
        StripView {
            icon: IconRef::new(sim.content.caskets.get(first).icon.clone()),
            words: counted(count, "camp.chests_one", "camp.chests", text),
            button: ButtonView {
                label: text.get("camp.see"),
                enabled: view.tab.is_some(),
                lit: true,
            },
            item: item::SEE,
            ..StripView::default()
        }
    };
    view.strip = Some(strip);
    Some(view)
}

/// The place of the Camps tab in its page's tabs, while it shows.
fn camps_tab(sim: &Sim) -> Option<u8> {
    let mut pages = sim.content.pages.iter();
    pages.find_map(|(_, page)| {
        let is_it = |tab: Option<usize>| {
            page.tabs
                .get(tab?)?
                .layout
                .filter(|l| *l == PageLayout::Camps)
        };
        let at = tabs(sim, page)
            .iter()
            .position(|&(tab, _)| is_it(tab).is_some())?;
        u8::try_from(at).ok()
    })
}

/// What a click on `hit` asks of the camp on the Places tab, if it is the
/// camp's.
pub fn input(view: &CampView, hit: Hit) -> Option<Intent> {
    let strip = view.strip.as_ref()?;
    if hit.widget != widget::BUTTON || hit.item != strip.item || !strip.button.enabled {
        return None;
    }
    match hit.item {
        item::SEE => view.tab.map(Intent::Tab),
        _ => Some(Intent::Run(Command::Camp(CampCmd::Clear))),
    }
}

/// With a camp, how long it stays; with none, when the next one is found, or
/// from which level the first one is.
fn about(sim: &Sim, text: &Text<'_>) -> String {
    let tuning = &sim.content.tuning.hunt.camps;
    let state = &sim.world.hunt.camps;
    if state.camp.is_some() {
        return text.get("camp.about");
    }
    if !rules::combat::fights_at(&sim.content, &sim.world, tuning.from) {
        let words = [("level", &tuning.from.whole() as _)];
        return text.ctx().text_with("camp.about_from", &words);
    }
    // check-text: not player text, text keys
    let (key, (from, to)) = if state.found == 0 {
        ("camp.none_first", tuning.first)
    } else {
        ("camp.none", tuning.wait)
    };
    let time = hunt::span(from, to, text);
    text.ctx().text_with(key, &[("time", &time)])
}

/// The skill an hour the goblins still standing in `camp` bring.
fn hour(sim: &Sim, camp: &Camp, text: &Text<'_>, fmt: &Fmt) -> Option<HourView> {
    let left = camp.foes.iter().skip(usize::from(camp.fallen));
    let left: Vec<_> = left.map(|&c| (c, Some(camp.grade), 1)).collect();
    hour_view(sim, &left, text, fmt)
}

/// The Camps tab of the page `ui` shows.
pub fn page(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> CampsView {
    let state = &sim.world.hunt.camps;
    let held = camps::chests(sim);
    let all: u32 = held.iter().map(|&(_, n)| n).sum();
    let chests = held.iter().map(|&(id, n)| {
        let def = sim.content.caskets.get(id);
        let why = caskets::can_open(sim, id).err();
        CasketRow {
            id: id.0,
            icon: IconRef::new(def.icon.clone()).with_book(Some(Entry::Casket(id))),
            name: text.get(&format!("casket.{}", def.id)),
            count: fmt.count(i64::from(n)),
            button: ButtonView {
                label: text.get("treasure.open"),
                enabled: why.is_none(),
                lit: true,
            },
            why: why.map(|why| refusal_text(sim, &why, text)),
        }
    });
    let chests: Vec<CasketRow> = chests.collect();
    let any = chests.iter().any(|c| c.button.enabled);
    let (prizes, rest) = summed(ui.chests_opened.as_deref().unwrap_or_default());
    CampsView {
        tabs: hunt::page_tabs(sim, ui, text),
        heads: [text.get("camp.head"), text.get("camp.chests_head")],
        camp: state.camp.as_ref().map(|camp| card(sim, camp, text, fmt)),
        about: about(sim, text),
        by_itself: ButtonView {
            label: text.get("camp.by_itself"),
            enabled: true,
            lit: !state.stay_out,
        },
        none: text.get("camp.no_chests"),
        open_all: (all > 1).then(|| ButtonView {
            label: text.get("camp.open_all"),
            enabled: any,
            lit: true,
        }),
        chests,
        opened: ui.chests_opened.as_ref().map(|_| {
            let mut things = lines(sim, &prizes, text, fmt);
            things.extend(lines(sim, &rest, text, fmt));
            (text.get("camp.opened"), things)
        }),
        prizes: prizes.len(),
    }
}

/// What the chests opened with `events` held, a line for each thing however many
/// of them had it: what is found only in camps, then the rest.
fn summed(events: &[Event]) -> (Vec<Event>, Vec<Event>) {
    let only: Vec<ItemId> = events.iter().filter_map(prize).collect();
    let (mut coins, mut rest, mut prizes) = (0i64, Vec::new(), Vec::new());
    for event in events {
        match event {
            Event::Camp(_) => {}
            Event::Coins { delta } => coins = coins.saturating_add(*delta),
            Event::Got { key, count, ql } => {
                let into = if only.contains(&key.item) {
                    &mut prizes
                } else {
                    &mut rest
                };
                let same = into.iter_mut().find_map(|e| match e {
                    Event::Got {
                        key: k, count, ql, ..
                    } if k.item == key.item => Some((count, ql)),
                    _ => None,
                });
                if let Some((had, best)) = same {
                    // One quality for all of them: their average.
                    let sum = u64::from(best.0) * *had + u64::from(ql.0) * count;
                    *had += count;
                    best.0 = u32::try_from(sum / (*had).max(1)).unwrap_or(best.0);
                } else {
                    into.push(event.clone());
                }
            }
            Event::Made { item, .. } if only.contains(item) => prizes.push(event.clone()),
            _ => rest.push(event.clone()),
        }
    }
    if coins > 0 {
        rest.insert(0, Event::Coins { delta: coins });
    }
    (prizes, rest)
}

/// The item `event` says was found only in a camp.
const fn prize(event: &Event) -> Option<ItemId> {
    match event {
        Event::Camp(CampEvent::Prize { item }) => Some(*item),
        _ => None,
    }
}

/// The camp there is.
fn card(sim: &Sim, camp: &Camp, text: &Text<'_>, fmt: &Fmt) -> CampCard {
    let state = &sim.world.hunt.camps;
    let inside = camps::is_in(&sim.world);
    let can = camps::can_clear(sim);
    let key = match () {
        () if inside => "camp.note.in",
        () if camp.beat_you() => "camp.note.beaten",
        () if camp.given_up => "camp.note.given_up",
        () if state.stay_out => "camp.note.waits",
        () if !camps::dares(sim) => "camp.note.too_hard",
        () if goes_in(sim) => "camp.note.next",
        () => "camp.note.when_there",
    };
    let left = u32::try_from(camp.left()).unwrap_or(u32::MAX);
    let words = [
        counted(left, "camp.left_one", "camp.left", text),
        counted(camp.chests.into(), "camp.end_one", "camp.end", text),
    ];
    // The fight and all that changes with it is on the Places tab alone.
    let chief = camp.chief().filter(|_| !inside);
    CampCard {
        title: grade_name(sim, camp.grade, text),
        place: place_name(sim, camp.area, text),
        picture: picture(sim, camp.area),
        threat: chief.and_then(|c| threat_view(sim, c, Some(camp.grade), text)),
        hour: chief.and_then(|_| hour(sim, camp, text, fmt)),
        defenders: if inside {
            Vec::new()
        } else {
            defenders(sim, camp, text)
        },
        left: words.join(&text.get("combat.drop_sep")),
        note: match can {
            Err(why) if !inside => refusal_text(sim, &why, text),
            _ => text.get(key),
        },
        clear: if inside {
            show_fight(text)
        } else {
            ButtonView {
                label: text.get("camp.clear"),
                enabled: camps::can_clear(sim).is_ok(),
                lit: true,
            }
        },
        item: if inside { item::SHOW } else { item::CLEAR },
        fight: fights(sim, camp.area),
    }
}

/// What the pointer asks of the Camps tab this frame.
pub fn page_input(view: &CampsView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    let pressed = item_of(pointer.clicked, widget::BUTTON);
    let Some(pressed) = pressed.and_then(|n| u32::try_from(n).ok()) else {
        return Vec::new();
    };
    let camp = |cmd| vec![Intent::Run(Command::Camp(cmd))];
    let card = view.camp.as_ref().filter(|c| c.clear.enabled);
    // The fight in it is on the Places tab, which is shown with the click that begins it.
    let fight = || card.and_then(|c| c.fight.clone()).map(Intent::Go);
    match pressed {
        item::CLEAR if card.is_some() => {
            let clear = Intent::Run(Command::Camp(CampCmd::Clear));
            std::iter::once(clear).chain(fight()).collect()
        }
        item::SHOW => fight().into_iter().collect(),
        item::BY_ITSELF => camp(CampCmd::ByItself(!view.by_itself.lit)),
        item::OPEN_ALL if view.open_all.as_ref().is_some_and(|b| b.enabled) => {
            camp(CampCmd::OpenAll)
        }
        n if n >= item::OPEN => {
            let row = usize::try_from(n - item::OPEN).ok();
            let row = row.and_then(|n| view.chests.get(n));
            let row = row.filter(|row| row.button.enabled);
            let open = row.map(|row| Command::Bank(BankCmd::Open(CasketId(row.id))));
            open.map(Intent::Run).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// Whether `command` opens a camp's chests.
pub fn opens(sim: &Sim, command: &Command) -> bool {
    match command {
        Command::Bank(BankCmd::Open(casket)) => camps::is_chest(&sim.content, *casket),
        Command::Camp(CampCmd::OpenAll) => true,
        _ => false,
    }
}

/// The Camps tab, for what leads there.
pub fn place(content: &rules::Content) -> Option<Place> {
    let mut pages = content.pages.iter();
    pages.find_map(|(_, page)| {
        let mut tabs = page.tabs.iter();
        let at = tabs.position(|t| t.layout == Some(PageLayout::Camps))?;
        Some(Place {
            page: page.id.clone(),
            tab: u8::try_from(at).ok()?,
            ..Place::default()
        })
    })
}

/// What `event` is in words, the lines under them, and its icon.
pub fn news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<(String, Vec<String>, String)> {
    let Event::Camp(event) = event else {
        return None;
    };
    let (area, grade) = match *event {
        CampEvent::Prize { item } => {
            let name = item_name(&sim.content, item, text);
            let words = text.ctx().text_with("camp.prize", &[("item", &name)]);
            return Some((words, Vec::new(), sim.content.items.get(item).icon.clone()));
        }
        CampEvent::Found { area, grade, .. }
        | CampEvent::Cleared { area, grade, .. }
        | CampEvent::GivenUp { area, grade } => (area, grade),
    };
    let (place, grade_words) = (place_name(sim, area, text), grade_name(sim, grade, text));
    let said = |key: &str| text.ctx().text_with(key, &[("grade", &grade_words)]);
    let (said, more, icon) = match *event {
        CampEvent::Found { replaced, .. } => {
            let gone = replaced.then(|| text.get("camp.old_gone"));
            (said("camp.found"), gone, None)
        }
        CampEvent::GivenUp { .. } | CampEvent::Prize { .. } => {
            let there = text.get("camp.still_there");
            (said("camp.too_strong"), Some(there), None)
        }
        CampEvent::Cleared { chests, .. } => {
            let open = counted(chests.into(), "camp.now_open_one", "camp.now_open", text);
            let chest = camps::chest_of(&sim.content, area, grade);
            let icon = chest.map(|c| sim.content.caskets.get(c).icon.clone());
            (said("camp.cleared"), Some(open), icon)
        }
    };
    let under = std::iter::once(place).chain(more).collect();
    Some((said, under, icon.unwrap_or_else(|| MARK.to_owned())))
}

/// The away report's lines on camps.
pub fn told(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Vec<String> {
    let told = &report.hunt.camps;
    let mut out = Vec::new();
    if told.cleared > 0 {
        let caskets = report.caskets.iter();
        let chests = caskets.filter(|&(&id, _)| camps::is_chest(&sim.content, id));
        let chests: u32 = chests.map(|(_, n)| n).sum();
        let cleared = counted(told.cleared, "camp.away_one", "camp.away", text);
        let chests = counted(chests, "camp.to_open_one", "camp.to_open", text);
        out.push(format!("{cleared} {chests}"));
    }
    let line = |key: &str, area, grade| {
        let (place, grade) = (place_name(sim, area, text), grade_name(sim, grade, text));
        text.ctx()
            .text_with(key, &[("grade", &grade), ("place", &place)])
    };
    if let Some((area, grade)) = told.gone {
        out.push(line("camp.away_gone", area, grade));
    }
    if let Some((area, grade)) = told.too_strong {
        out.push(line("camp.given_up", area, grade));
    } else if told.found > 0
        && let Some(camp) = &sim.world.hunt.camps.camp
        && !camps::is_in(&sim.world)
    {
        out.push(line("camp.away_waits", camp.area, camp.grade));
    }
    out
}
