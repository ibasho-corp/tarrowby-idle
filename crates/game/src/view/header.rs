//! The header's view (architecture §13.5): the page's title with its lead
//! skill to all six decimals, the coins and the bank's slots; then the
//! active strip, shown on every page: what is running, how far its
//! current attempt is and the time left.
//! The **Menu** button at its right end
//! opens the game's menu ([`crate::shell::pause`]).

use rules::content::kinds::action::ActionKind;
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::fed::{self, From};
use rules::in_use::Thing;
use rules::kitchen;
use rules::state::{Activity, Until, Work};
use rules::units::Mult;
use rules::{InstanceId, Sim, SkillId, combat, farm, improve};
use serde::Serialize;
use shuyi::core::timer::Countdown;

use super::{IconRef, Level};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::pages::bank::Fact;
use crate::pages::ends::EndsView;
use crate::pages::in_use::ToolHead;
use crate::pages::need::NeedView;
use crate::pages::{self, collection, draughts, food, item_in_line, tabs};
use crate::shell::finds;
use crate::shell::intent::PageRef;
use crate::text::Text;

/// The `HEADER` hit's item of the Menu button; the rest of the header is
/// item 0.
pub const MENU: u32 = 1;
/// The item of the Stop button beside what runs.
pub const STOP: u32 = 2;
/// The item of the coins, whose hint says what they are worth.
pub const COINS: u32 = 3;
/// The item of a mark under a link's own hit, over the same place: its row
/// lights less than a button (`Kit::link_hit`).
pub const LINK: u32 = 6;

/// The items of the prices on any page start here, each with the copper it
/// is: while the pointer is on one, a slip names its coins.
pub const PRICE: u32 = 1 << 31;

/// The `HEADER` item of a price of `copper`; none for one too dear to say.
pub fn price_item(copper: u64) -> Option<u32> {
    let copper = u32::try_from(copper).ok().filter(|&c| c < PRICE);
    copper.map(|c| PRICE + c)
}

/// The item of the meal, whose slip says what it gives.
pub const MEAL: u32 = 4;

/// The item of Rested: a click keeps it for later, or uses it again.
pub const RESTED: u32 = 5;

/// The item of a page's skill, whose slip says what adds to the skill gained.
pub const SKILL: u32 = 7;

/// The Rested the character has.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RestedView {
    /// How long it still lasts.
    pub left: String,
    /// Whether it is kept for later.
    pub kept: bool,
}

/// The meal the character is on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct MealView {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How long it still lasts.
    pub left: String,
    /// What it gives, a line each.
    pub facts: Vec<Fact>,
}

/// A page's lead skill in the header.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SkillLine {
    /// Its page of the Almanac.
    pub book: Option<Entry>,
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
    /// When it reaches its next level at the work under way
    /// (`Level 38 in 2h 10m`); none when that doesn't teach it.
    pub next: Option<String>,
    /// The draught that helps it, and the work it has left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draught: Option<String>,
    /// What adds to the skill gained, by name, and what it comes to: for the slip.
    #[serde(skip)]
    pub more: Vec<Fact>,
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
    /// Its words: the action, the foe or the area, dead.
    pub name: String,
    /// Steps done of the current attempt, swing or wait.
    pub done: u32,
    /// Steps it takes.
    pub total: u32,
    /// The time left, as text.
    pub left: String,
    /// Its Stop button's words; none for what can't be stopped.
    pub stop: Option<String>,
    /// When it stops by itself, and why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<EndsView>,
    /// What goes on then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
}

/// The pet beside the work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PetView {
    /// Its skill's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Said in the hint row while the pointer is on it.
    pub hint: String,
    /// Whether something runs: it sleeps while nothing does.
    pub awake: bool,
    /// The ticks since a level was gained, for a moment after.
    pub cheer: Option<u32>,
}

/// The header.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HeaderView {
    /// The page shown's id.
    pub page: String,
    /// The painted place at its head: the page's, the farm's by the season.
    pub scene: String,
    /// Its title.
    pub title: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its lead skill, for a content page that hosts one.
    pub skill: Option<SkillLine>,
    /// The name of the slip of what adds to the skill gained.
    #[serde(skip)]
    pub gains: String,
    /// The coins, as text.
    pub coins: String,
    /// The coins, in copper.
    pub copper: u64,
    /// The names of gold, silver and copper coins.
    pub coin_names: [String; 3],
    /// What each is worth of the next.
    pub coin_worth: [String; 2],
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
    /// What it was for want of, and where that is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// The tool of the work the page shows: the one in use, or the one that
    /// lacks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolHead>,
    /// Whether it stopped because it was done: no trouble.
    pub finished: bool,
    /// The words of the Menu button.
    pub menu: String,
    /// The meal the character is on, if any.
    pub meal: Option<MealView>,
    /// The Rested it has, if any.
    pub rested: Option<RestedView>,
    /// The pet beside the work, if one is shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pet: Option<PetView>,
}

/// The skill the tab `tab` of the page `def` is of: what its first work
/// raises; where its work is several skills', what the recipe `picked` on it
/// does; or the page's own for a tab with no work of its own and for upgrading.
fn skill_of(sim: &Sim, def: &PageDef, tab: u8, picked: Option<&str>) -> Option<SkillId> {
    use PageLayout::{Cards, Grove, Kitchen, Workbench};
    let shown = tabs(sim, def);
    let own = shown.get(usize::from(tab)).and_then(|(own, _)| *own);
    if own.is_some_and(|own| def.tabs[own].layout == Some(Grove)) {
        let round = rules::grove::round(&sim.content)?;
        return Some(sim.content.actions.get(round).skill);
    }
    let work = matches!(def.layout, Cards | Workbench | Kitchen)
        .then(|| shown.get(usize::from(tab)))
        .flatten()
        .and_then(|(_, all)| {
            let mut works = all.iter().map(|&a| sim.content.actions.get(a));
            let first = works.next()?.skill;
            if works.all(|def| def.skill == first) {
                return Some(first);
            }
            let (picked, def) = sim.content.actions.find(picked?)?;
            let own = def.kind != ActionKind::Improve && all.contains(&picked);
            own.then_some(def.skill)
        });
    work.or_else(|| def.hosts.first().copied())
}

/// The header of `sim`'s world on tab `tab` of page `page`, `picked` the recipe
/// picked there.
pub fn build(
    sim: &Sim,
    (page, tab, picked): (&PageRef, u8, Option<&str>),
    text: &Text<'_>,
    fmt: &Fmt,
) -> HeaderView {
    let world = &sim.world;
    let def = match page {
        PageRef::Page(id) => sim.content.pages.find(id).map(|(_, p)| p),
        _ => None,
    };
    let skill = def.and_then(|p| skill_of(sim, p, tab, picked)).map(|id| {
        let points = world.skill(id);
        let (whole, decimals) = fmt.skill_parts(i64::from(points.0));
        let def = sim.content.skills.get(id);
        SkillLine {
            book: Some(Entry::Skill(id)),
            id: def.id.clone(),
            name: text.get(&format!("skill.{}", def.id)),
            level: Level::of(points),
            whole,
            decimals,
            next: next_level(sim, id, text, fmt),
            draught: draughts::banner(sim, id, text, fmt),
            more: adds(sim, id, text, fmt),
        }
    });
    let icon = def.map_or_else(|| format!("page.{}", page.id()), |p| p.icon.clone());
    let bank = (world.bank.used(&sim.content), world.bank.room(&sim.content));
    let ctx = text.ctx();
    HeaderView {
        page: page.id().to_owned(),
        scene: if def.is_some_and(|p| p.layout == PageLayout::Plots) {
            format!("{}.{}", page.id(), farm::season(&sim.content, world).id())
        } else {
            page.id().to_owned()
        },
        title: text.get(&format!("page.{}", page.id())),
        icon: IconRef::new(icon),
        skill,
        gains: text.get("gain.title"),
        coins: fmt.coins(world.coins.0),
        copper: world.coins.0,
        coin_names: ["coin.gold", "coin.silver", "coin.copper"].map(|key| text.get(key)),
        coin_worth: ["coin.worth.silver", "coin.worth.gold"].map(|key| text.get(key)),
        bank,
        bank_text: ctx.text_with("shell.bank", &[("used", &bank.0), ("slots", &bank.1)]),
        active: active(sim, text, fmt),
        idle: text.get("shell.idle"),
        stopped: None,
        lack: None,
        tool: None,
        finished: false,
        menu: text.get("shell.menu"),
        meal: meal(sim, text, fmt),
        rested: (world.buffs.rested > 0).then(|| RestedView {
            left: fmt.duration_steps(world.buffs.rested_left().0),
            kept: world.buffs.keep_rested,
        }),
        pet: pet(sim, text),
    }
}

/// The pet of `sim`'s world that is shown beside the work.
fn pet(sim: &Sim, text: &Text<'_>) -> Option<PetView> {
    let pets = &sim.world.pets;
    let awake = rules::pets::at_work(&sim.content, &sim.world).is_some();
    if let Some(id) = pets.shown_old {
        let ([name, kind, _], was) = collection::old_words(sim, id, text)?;
        let kind_name = kind.to_lowercase();
        let faster = collection::faster(sim);
        let hint = match collection::old_helps(sim, id, text) {
            Some(skill) => text.ctx().text_with(
                "hint.pet",
                &[
                    ("name", &name),
                    ("kind", &kind_name),
                    ("skill", &skill),
                    ("faster", &faster),
                ],
            ),
            None => text.ctx().text_with(
                "hint.pet_old",
                &[("name", &name), ("kind", &kind_name), ("skill", &was)],
            ),
        };
        return Some(PetView {
            id: rules::pets::old(&sim.content, id)?.def.id.clone(),
            name,
            hint,
            awake,
            cheer: None,
        });
    }
    let skill = pets.shown?;
    let def = sim.content.pets.get(&skill)?;
    let [name, kind, _] = collection::words(sim, skill, text);
    let hint = text.ctx().text_with(
        "hint.pet",
        &[
            ("name", &name),
            ("kind", &kind.to_lowercase()),
            ("skill", &collection::skill_name(sim, skill, text)),
            ("faster", &collection::faster(sim)),
        ],
    );
    Some(PetView {
        id: def.id.clone(),
        name,
        hint,
        awake,
        cheer: None,
    })
}

/// When `skill` reaches its next level at the work or the fight of `sim`'s
/// world. A thing only brought back to its best is soon done, and says nothing.
fn next_level(sim: &Sim, skill: SkillId, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    if let Some(next) = combat::pace::to_next(sim, skill) {
        return Some(pages::next_words(next, text, fmt));
    }
    let Activity::Working(work) = &sim.world.activity else {
        return None;
    };
    let upgrades = sim.content.actions.get(work.action).kind == ActionKind::Improve;
    let plans = match (upgrades, work.target) {
        (true, _) if work.step.is_none() => return None,
        (true, thing) => improve::steps(sim, work.action, thing),
        // A round is soon done; the fields' work is mostly of the soil.
        _ if farm::plans(&sim.content, work.action) => match work.until {
            Until::Due => return None,
            _ => vec![farm::stroke(sim, work.action)],
        },
        _ => vec![sim.plan_until(work.action, work.target, work.until).ok()?],
    };
    pages::next_level(sim, &plans, skill, text, fmt)
}

/// What adds to the gain of `skill`, a line each, and all of it where there are a few
/// (`rules::fed`): the same at work and in fights, and for every skill but its
/// lessons.
// check-text: not a data name, text keys
fn adds(sim: &Sim, skill: SkillId, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    let (content, world) = (&sim.content, &sim.world);
    let name = |from: From| match from {
        From::Meal => world
            .body
            .meal
            .as_ref()
            .map_or_default(|meal| finds::name(sim, meal.item, meal.rarity, text)),
        From::Rested => text.get("shell.meter.rested"),
        From::Lessons => text.get("shop.lessons"),
        From::Thing(what) => Thing::of(world, what)
            .map_or_default(|thing| finds::name(sim, thing.item, thing.rarity, text)),
        From::Rest => text.get("gain.other"),
    };
    let parts = fed::parts(content, world, skill);
    let (mut names, mut shares): (Vec<String>, Vec<i64>) =
        parts.iter().map(|&(from, by)| (name(from), by)).unzip();
    if parts.len() > 1 {
        let whole = i64::from(fed::whole(content, world, skill).0) - i64::from(Mult::SCALE);
        names.push(text.get("gain.all"));
        shares.push(whole);
    }
    if names.is_empty() {
        return vec![Fact::new(text.get("gain.none"), String::new())];
    }
    // To the hundredth of a percent the rules reckon in, so the last line is what the
    // others come to as they are shown.
    let shares: Vec<u64> = shares.iter().map(|by| by.max(&0).unsigned_abs()).collect();
    let said = fmt.shares(&shares);
    let said = said
        .iter()
        .map(|by| text.ctx().text_with("gain.by", &[("share", by)]));
    names
        .into_iter()
        .zip(said)
        .map(|(name, by)| Fact::new(name, by))
        .collect()
}

/// The meal of `sim`'s character, if it is on one.
fn meal(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<MealView> {
    let meal = sim.world.body.meal.as_ref()?;
    let def = sim.content.items.get(meal.item);
    let food = def.food.as_ref()?;
    Some(MealView {
        icon: IconRef::new(def.icon.clone()),
        name: text.get(&format!("item.{}", def.id)),
        left: fmt.duration_steps(u64::from(meal.left.remaining())),
        facts: food::facts(&sim.content, food, (meal.ql, meal.rarity), text, fmt),
    })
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
        ends: None,
        then: None,
    }
}

/// The words of `work` that upgrades a thing, or that stops a moment to
/// bring its tool back to its best; none for any other.
fn on_thing(sim: &Sim, work: &Work, text: &Text<'_>) -> Option<String> {
    let content = &sim.content;
    let ctx = text.ctx();
    let name = |id: InstanceId| {
        let held = sim.world.bank.instances.get(&id)?;
        Some(item_in_line(content, held.item, text))
    };
    let upgrades = content.actions.get(work.action).kind == ActionKind::Improve;
    if work.timer.elapsed() < work.upkeep {
        if upgrades {
            // The step to come uses something else than the one that wore it.
            return Some(text.get("shell.restoring_tool"));
        }
        let plan = sim.plan(work.action, work.target).ok()?;
        let item = name(plan.tool?)?;
        return Some(ctx.text_with("shell.restoring", &[("item", &item)]));
    }
    if !upgrades {
        return None;
    }
    let item = match content.actions.get(work.action).upgrades {
        Some((project, _)) => pages::homestead::name_of(content, project, text).to_lowercase(),
        None => name(work.target?)?,
    };
    // check-text: not player text, text keys
    let key = if work.step.is_none() {
        "shell.restoring"
    } else {
        "shell.upgrading"
    };
    Some(ctx.text_with(key, &[("item", &item)]))
}

/// What `work` is, in the words of the header.
pub fn work_words(sim: &Sim, work: &Work, text: &Text<'_>) -> String {
    let job = || crate::pages::plots::job_words(sim, work, text);
    // A dish cooked to learn it isn't told before it is.
    let own = || {
        if kitchen::knows(&sim.content, &sim.world, work.action) {
            crate::pages::action_name(sim.content.actions.get(work.action), text)
        } else {
            text.get("kitchen.unknown")
        }
    };
    on_thing(sim, work, text).or_else(job).unwrap_or_else(own)
}

/// The active strip of `sim`'s world, if anything runs.
fn active(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<ActiveStrip> {
    let content = &sim.content;
    let mut shown = match &sim.world.activity {
        Activity::Idle => return None,
        Activity::Working(work) => {
            let id = &content.actions.get(work.action).id;
            let name = work_words(sim, work, text);
            let mut strip = strip(ActiveKind::Working, name, work.timer, fmt);
            strip.action = Some(id.clone());
            strip
        }
        Activity::Fighting(fight) => {
            let (name, timer) = if fight.resting {
                (text.get("combat.resting"), fight.between)
            } else if let Some(foe) = &fight.foe {
                let id = &content.creatures.get(foe.creature).id;
                (text.get(&format!("creature.{id}")), fight.swing)
            } else {
                let id = &content.areas.get(fight.area).id;
                (text.get(&format!("area.{id}")), fight.between)
            };
            strip(ActiveKind::Fighting, name, timer, fmt)
        }
        Activity::Dead { timer, .. } => {
            strip(ActiveKind::Dead, text.get("shell.dead"), *timer, fmt)
        }
    };
    if shown.kind != ActiveKind::Dead {
        shown.stop = Some(text.get("shell.stop"));
    }
    Some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;
    use rules::state::Until;
    use rules::units::{Coins, Pts};

    #[test]
    fn a_tab_of_another_skill_shows_that_skill() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(ctx.game.own.clone(), 3);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        for (page, tab, skill) in [
            ("smithing", 0, "smithing"),
            ("smithing", 1, "blacksmithing"),
            ("smithing", 2, "blacksmithing"),
            ("smithing", 3, "blacksmithing"),
            ("woodcutting", 0, "woodcutting"),
        ] {
            let page = PageRef::Page(page.to_owned());
            let shown = build(&sim, (&page, tab, None), &text, &fmt).skill;
            assert_eq!(shown.map(|s| s.id).as_deref(), Some(skill));
        }
        // Among the weapons is a sword of the blacksmith's.
        if sim.content.actions.find("forge_dagger_iron").is_none() {
            return;
        }
        let page = PageRef::Page("smithing".to_owned());
        for (picked, skill) in [
            ("forge_dagger_iron", "weaponsmithing"),
            ("assemble_shortsword", "blacksmithing"),
        ] {
            let shown = build(&sim, (&page, 4, Some(picked)), &text, &fmt).skill;
            assert_eq!(shown.map(|s| s.id).as_deref(), Some(skill));
        }
    }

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
        let view = build(&sim, (&page, 0, None), &text, &fmt);
        assert_eq!(view.page, "woodland");
        assert_eq!(view.title, "Woodland");
        let skill = view.skill.unwrap_or_else(|| panic!("no skill"));
        assert_eq!(skill.name, "Woodcutting");
        assert_eq!(
            (skill.whole.as_str(), skill.decimals.as_str()),
            ("43", ".271654")
        );
        assert_eq!(view.coins, fmt.coins(1_20_05));
        assert_eq!(
            view.bank,
            (sim.world.bank.used(&sim.content), sim.world.bank.slots)
        );
        assert!(view.bank_text.contains(&view.bank.1.to_string()));
        assert_eq!(view.active, None);

        let bank = build(&sim, (&PageRef::Bank, 0, None), &text, &fmt);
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
