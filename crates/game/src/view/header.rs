//! The header's view (architecture §13.5): the page's title with its lead
//! skill to all six decimals, the coins and the bank's slots; then the
//! active strip, shown on every page: what is running, how far its
//! current attempt is and the time left, the spark marker, and the
//! stamina, hunger and Rested meters. The **Menu** button at its right end
//! opens the game's menu ([`crate::shell::pause`]).

use rules::Sim;
use rules::state::Activity;
use rules::units::Ql;
use serde::Serialize;
use shuyi::core::timer::Countdown;

use super::{IconRef, Level};
use crate::fmt::Fmt;
use crate::shell::intent::PageRef;
use crate::text::Text;

/// The `HEADER` hit's item of the Menu button; the rest of the header is
/// item 0.
pub const MENU: u32 = 1;
/// The item of the Stop button beside what runs.
pub const STOP: u32 = 2;
/// The item of the coins, whose hint says what they are worth.
pub const COINS: u32 = 3;
/// The item of the stamina meter, whose hint says what it does.
pub const STAMINA: u32 = 4;
/// Below this percent a meter's label says so in a word.
pub const LOW: u32 = 15;

/// A page's lead skill in the header.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SkillLine {
    /// The skill's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its level.
    pub level: Level,
    /// Its whole points (`43`).
    pub whole: String,
    /// Its mark and six decimals (`.271654`), which the skin dims.
    pub decimals: String,
}

/// What kind of thing is running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum ActiveKind {
    /// An action being repeated.
    #[default]
    Working,
    /// A fight.
    Fighting,
    /// Catching breath before going on.
    Resting,
    /// Dead, until the timer runs out.
    Dead,
}

/// The active strip: what is running and how far it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ActiveStrip {
    /// What kind of thing it is.
    pub kind: ActiveKind,
    /// The action's id, while working.
    pub action: Option<String>,
    /// Its words: the action, the foe or the area, resting, dead.
    pub name: String,
    /// Steps done of the current attempt, swing or wait.
    pub done: u32,
    /// Steps it takes.
    pub total: u32,
    /// The time left, as text.
    pub left: String,
    /// Its Stop button's words; none for what can't be stopped.
    pub stop: Option<String>,
    /// A spark window is open (ticket 0440 fills it).
    pub spark: bool,
}

/// A meter of the active strip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct MeterView {
    /// Its id (`stamina`, `hunger`).
    pub id: String,
    /// Its label, with how full it is (`stamina 84%`, `tired 6%`).
    pub label: String,
    /// How full it is, of `of`.
    pub value: u32,
    /// What full is.
    pub of: u32,
}

/// The header.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HeaderView {
    /// The page shown's id.
    pub page: String,
    /// Its title.
    pub title: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its lead skill, for a content page that hosts one.
    pub skill: Option<SkillLine>,
    /// The coins, as text.
    pub coins: String,
    /// The coins, in iron.
    pub iron: u64,
    /// The bank's slots used and how many there are.
    pub bank: (u16, u16),
    /// The bank's slots, as text.
    pub bank_text: String,
    /// What is running, if anything.
    pub active: Option<ActiveStrip>,
    /// The strip's words when nothing runs.
    pub idle: String,
    /// Said in their place when the work stopped by itself: why
    /// (`docs/design/ui.md` §4).
    pub stopped: Option<String>,
    /// Stamina, and how fed the character is.
    pub meters: Vec<MeterView>,
    /// The words of the Menu button.
    pub menu: String,
}

/// The header of `sim`'s world on page `page`.
pub fn build(sim: &Sim, page: &PageRef, text: &Text<'_>, fmt: &Fmt) -> HeaderView {
    let world = &sim.world;
    let def = match page {
        PageRef::Page(id) => sim.content.pages.find(id).map(|(_, p)| p),
        _ => None,
    };
    let skill = def.and_then(|p| p.hosts.first()).map(|&id| {
        let points = world.skill(id);
        let (whole, decimals) = fmt.skill_parts(i64::from(points.0));
        let def = sim.content.skills.get(id);
        SkillLine {
            id: def.id.clone(),
            name: text.get(&format!("skill.{}", def.id)),
            level: Level::of(points),
            whole,
            decimals,
        }
    });
    let icon = def.map_or_else(|| format!("page.{}", page.id()), |p| p.icon.clone());
    let bank = (world.bank.used(), world.bank.slots);
    let ctx = text.ctx();
    HeaderView {
        page: page.id().to_owned(),
        title: text.get(&format!("page.{}", page.id())),
        icon: IconRef::new(icon),
        skill,
        coins: fmt.coins(world.coins.0),
        iron: world.coins.0,
        bank,
        bank_text: ctx.text_with("shell.bank", &[("used", &bank.0), ("slots", &bank.1)]),
        active: active(sim, text, fmt),
        idle: text.get("shell.idle"),
        stopped: None,
        meters: meters(sim, text),
        menu: text.get("shell.menu"),
    }
}

/// The strip of what `timer` has done and has left.
fn strip(kind: ActiveKind, name: String, timer: Countdown, fmt: &Fmt) -> ActiveStrip {
    ActiveStrip {
        kind,
        action: None,
        name,
        done: timer.elapsed(),
        total: timer.length(),
        left: fmt.duration_steps(u64::from(timer.remaining())),
        stop: None,
        spark: false,
    }
}

/// The active strip of `sim`'s world, if anything runs.
fn active(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<ActiveStrip> {
    let content = &sim.content;
    let mut shown = match &sim.world.activity {
        Activity::Idle => return None,
        Activity::Working(work) => {
            let id = &content.actions.get(work.action).id;
            let name = text.get(&format!("action.{id}"));
            let mut strip = strip(ActiveKind::Working, name, work.timer, fmt);
            strip.action = Some(id.clone());
            strip
        }
        Activity::Fighting(fight) => {
            let (name, timer) = if let Some(foe) = &fight.foe {
                let id = &content.creatures.get(foe.creature).id;
                (text.get(&format!("creature.{id}")), fight.swing)
            } else {
                let id = &content.areas.get(fight.area).id;
                (text.get(&format!("area.{id}")), fight.between)
            };
            strip(ActiveKind::Fighting, name, timer, fmt)
        }
        Activity::Resting { timer, .. } => {
            strip(ActiveKind::Resting, text.get("shell.resting"), *timer, fmt)
        }
        Activity::Dead { timer } => strip(ActiveKind::Dead, text.get("shell.dead"), *timer, fmt),
    };
    if shown.kind != ActiveKind::Dead {
        shown.stop = Some(text.get("shell.stop"));
    }
    Some(shown)
}

/// The strip's meters, each good when it is full: stamina; how fed the
/// character is, once the content has something to eat (until then nothing
/// a player does could fill it). Rested comes with the buffs (ticket 0441).
// check-text: not player text, the meters' ids
fn meters(sim: &Sim, text: &Text<'_>) -> Vec<MeterView> {
    let body = &sim.world.body;
    let meter = |id: &str, value: u32, of: u32| {
        let part = u64::from(value) * 100 / u64::from(of.max(1));
        let low = if part < LOW.into() { ".low" } else { "" };
        let key = format!("shell.meter.{id}{low}");
        MeterView {
            id: id.to_owned(),
            label: text.ctx().text_with(&key, &[("value", &part)]),
            value,
            of,
        }
    };
    let mut shown = vec![meter("stamina", body.stamina.0, Ql::MAX.0)];
    if sim
        .content
        .items
        .iter()
        .any(|(_, item)| item.food.is_some())
    {
        let fed = Ql::MAX.0.saturating_sub(body.hunger.0);
        shown.push(meter("hunger", fed, Ql::MAX.0));
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;
    use rules::state::Until;
    use rules::units::{Coins, Pts};

    #[test]
    fn the_header_shows_the_page_its_skill_the_coins_and_the_bank() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let mut sim = Sim::new(fixtures::tiny(), 3);
        let woodcutting = sim.content.skills.find("woodcutting").map(|(s, _)| s.0);
        let woodcutting = usize::from(woodcutting.unwrap_or_else(|| panic!("no woodcutting")));
        sim.world.skills[woodcutting] = Pts(43_271_654);
        sim.world.coins = Coins(1_20_05);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let page = PageRef::Page("woodland".to_owned());
        let view = build(&sim, &page, &text, &fmt);
        assert_eq!(view.page, "woodland");
        assert_eq!(view.title, "Woodland");
        let skill = view.skill.unwrap_or_else(|| panic!("no skill"));
        assert_eq!(skill.name, "Woodcutting");
        assert_eq!(
            (skill.whole.as_str(), skill.decimals.as_str()),
            ("43", ".271654")
        );
        assert_eq!(view.coins, fmt.coins(1_20_05));
        assert_eq!(view.bank, (sim.world.bank.used(), sim.world.bank.slots));
        assert!(view.bank_text.contains(&view.bank.1.to_string()));
        assert_eq!(view.active, None);
        let ids: Vec<&str> = view.meters.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["stamina"], "nothing in the content to eat");

        let bank = build(&sim, &PageRef::Bank, &text, &fmt);
        assert_eq!(bank.skill, None);
        assert_eq!(bank.title, ctx.text("page.bank"));
        assert_eq!(bank.icon.id, "page.bank");
    }

    #[test]
    fn the_strip_follows_the_running_action() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let mut sim = Sim::new(fixtures::tiny(), 3);
        let content = sim.content.clone();
        let text = Text::over(&ctx, &content.text);
        let fmt = Fmt::of(&ctx);
        let fell = sim.content.actions.find("fell_birch").map(|(id, _)| id);
        let start = rules::Command::Start {
            action: fell.unwrap_or_else(|| panic!("no fell_birch")),
            target: None,
            until: Until::Forever,
        };
        sim.apply_to(&start, &mut rules::event::Discard)
            .unwrap_or_else(|e| panic!("{e:?}"));
        sim.apply_to(
            &rules::Command::Advance { steps: 60 },
            &mut rules::event::Discard,
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        let strip = active(&sim, &text, &fmt).unwrap_or_else(|| panic!("nothing runs"));
        assert_eq!(strip.kind, ActiveKind::Working);
        assert_eq!(strip.action.as_deref(), Some("fell_birch"));
        assert_eq!(strip.name, "Fell Birch");
        assert_eq!(strip.done, 60);
        assert!(strip.total > strip.done, "{strip:?}");
        assert_eq!(
            strip.left,
            fmt.duration_steps(u64::from(strip.total - strip.done))
        );
    }
}
