//! The farm's page (ticket 0351): a tile for each field or bed, the one
//! picked told of beside them, and under it what is due and the buttons that
//! have it done. *Change* turns the tiles into the list of crops.
//!
//! What a plot does and gives is the rules' (`rules::farm`); this file only
//! puts it in words. A click on a tile picks it; the one after the last tells
//! what one more plot asks for. The game is played with the mouse alone
//! (ADR-0011).

use rules::content::Content;
use rules::content::kinds::action::Input;
use rules::content::kinds::crop::CropDef;
use rules::farm::{self, Do, FarmCmd, Growing, Plot, Seed};
use rules::shop::{ShopCmd, total_price};
use rules::state::{Activity, Bank, Until, Work};
use rules::units::{Chance, Ql, Steps};
use rules::{ActionId, Command, CropId, ItemId, Refusal, Sim, work};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::cards::item_of;
use super::{refusal_text, toward, toward_text};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, ModalOpen};
use crate::shell::modal::ConfirmOpen;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The `BUTTON` hits' items.
pub mod item {
    /// Does all that is due, then goes back to the work before.
    pub const ROUND: u32 = 0;
    /// Works the fields, or the garden, without end; stops it while it runs.
    pub const WORK: u32 = 1;
    /// Shows the list of crops for the plot picked, or puts it away.
    pub const CHANGE: u32 = 2;
    /// Plans the same crop everywhere it can be sown.
    pub const ALL: u32 = 3;
    /// Takes out what grows.
    pub const DIG: u32 = 4;
    /// Buys the seed that lacks.
    pub const BUY: u32 = 5;
    /// Makes one more plot.
    pub const CLEAR: u32 = 6;
    /// Leaves the plot picked empty.
    pub const LEAVE: u32 = 7;
    /// Switches compost.
    pub const COMPOST: u32 = 8;
}

/// The farm page's own state in the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FarmUi {
    /// The tile picked among the fields, and among the beds.
    pub picked: [u8; 2],
    /// Whether the list of crops shows in place of the tiles.
    pub choosing: bool,
}

/// How a plot stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Stand {
    /// Nothing grows in it, and nothing is planned.
    #[default]
    Empty,
    /// What is planned can be sown.
    ToSow,
    /// Something grows.
    Growing,
    /// Something grows that can be looked after.
    Care,
    /// Something is ripe.
    Ripe,
    /// Its next job can't be done: no seed, or no room.
    Blocked,
    /// Not made yet: the tile after the last.
    New,
}

/// A plot's picture: a crop and how far it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Picture {
    /// The crop's id; none for bare ground.
    pub crop: Option<String>,
    /// 0 sprouting, 1 young, 2 grown, 3 ripe.
    pub stage: u8,
    /// Whether it is a garden bed.
    pub garden: bool,
    /// The icon of what it gives, for a skin without the picture.
    pub icon: IconRef,
}

/// One plot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TileView {
    /// Its place among all the plots, for its commands.
    pub plot: u8,
    /// What grows in it, or its number.
    pub name: String,
    /// Its picture.
    pub picture: Picture,
    /// How it stands.
    pub stand: Stand,
    /// The same in words (`2h 10m`, `Ripe`, `No seed`).
    pub status: String,
    /// The price it shows in place of those words, in copper.
    pub coins: Option<u64>,
    /// How far what grows is, in thousandths.
    pub growth: Option<u32>,
    /// How many times it was looked after, how many it could be more now, and
    /// how many it can be in all.
    pub care: (u8, u8, u8),
    /// Whether it is the one told of.
    pub picked: bool,
    /// Whether it is being worked now.
    pub worked: bool,
}

/// The plot picked, or what one more asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PlotDetail {
    /// What grows in it, or its number.
    pub name: String,
    /// The line under it (`Field 3 · Ripe in 5h 20m`).
    pub about: String,
    /// Its picture.
    pub picture: Picture,
    /// How far what grows is, in thousandths.
    pub growth: Option<u32>,
    /// What there is to know of it.
    pub facts: Vec<Fact>,
    /// What is sown next: its icon and its words.
    pub next: Option<(IconRef, String)>,
    /// What keeps its next job from being done.
    pub trouble: Option<String>,
    /// Its buttons, each with its `BUTTON` item.
    pub buttons: Vec<(u32, ButtonView)>,
}

/// A crop of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CropRow {
    /// Its dense id, for its command (not shown).
    #[serde(skip)]
    pub id: u16,
    /// Its id.
    pub crop: String,
    /// The icon of what it gives.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How long it grows.
    pub grows: String,
    /// What is held of its seed.
    pub held: String,
    /// Whether that is enough to sow a plot.
    pub enough: bool,
    /// How many dishes take it by name.
    pub dishes: String,
    /// What it gives more for being of another family than the last.
    pub turned: String,
    /// The level it waits for, if it does.
    pub locked: Option<String>,
    /// Whether it is what the plot is sown with next.
    pub picked: bool,
}

/// The list of crops for the plot picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ChooseView {
    /// Its words (`Sow in field 3`).
    pub title: String,
    /// The words over its columns: grows, held, dishes.
    pub heads: [String; 3],
    /// The crops, the lowest level first.
    pub rows: Vec<CropRow>,
}

/// What is done on the farm, at the foot of the page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FarmFoot {
    /// What is due in the fields and the garden, or the job being done.
    pub words: String,
    /// How long that takes, or when something is ripe next.
    pub note: String,
    /// Why nothing can be done here, if so, and how far the skill is.
    pub locked: Option<String>,
    /// How far the player's skill is toward the level it needs.
    pub toward: Option<(u32, u32)>,
    /// The job being done: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// Does the rounds.
    pub round: ButtonView,
    /// Works the fields, or the garden, without end; or stops.
    pub work: ButtonView,
    /// Compost, on or off.
    pub compost: ButtonView,
    /// What is held of it.
    pub compost_held: String,
}

/// The farm page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PlotsView {
    /// The fields and the garden.
    pub tabs: Vec<TabView>,
    /// Whether the garden shows.
    pub garden: bool,
    /// The plots, and after the last the one more that can be made.
    pub tiles: Vec<TileView>,
    /// The list of crops, in place of the tiles.
    pub choose: Option<ChooseView>,
    /// The tile picked.
    pub detail: PlotDetail,
    /// What is due, and the buttons.
    pub foot: FarmFoot,
    /// What is asked before what grows is dug up: the title, the question,
    /// yes and no.
    #[serde(skip)]
    pub sure: Option<[String; 4]>,
    /// What the buttons ask for, by their item (not shown).
    #[serde(skip)]
    pub asks: Vec<(u32, Command)>,
}

/// What the page builds with.
struct Build<'a> {
    sim: &'a Sim,
    text: &'a Text<'a>,
    fmt: &'a Fmt,
}

impl Build<'_> {
    fn content(&self) -> &Content {
        &self.sim.content
    }

    fn crop(&self, crop: CropId) -> &CropDef {
        self.content().crops.get(crop)
    }

    fn item(&self, item: ItemId) -> String {
        super::item_name(self.content(), item, self.text)
    }

    /// The name of `crop`: of what it gives.
    fn name(&self, crop: CropId) -> String {
        self.item(self.crop(crop).item)
    }

    fn icon(&self, crop: CropId) -> IconRef {
        let item = self.crop(crop).item;
        IconRef::new(self.content().items.get(item).icon.clone())
    }

    /// `Field 3`, or within a line `field 3`.
    // check-text: not player text, text keys
    fn number(&self, garden: bool, n: usize, inside: bool) -> String {
        let key = match (garden, inside) {
            (false, false) => "farm.field",
            (false, true) => "farm.the_field",
            (true, false) => "farm.bed",
            (true, true) => "farm.the_bed",
        };
        self.text.ctx().text_with(key, &[("n", &(n + 1))])
    }

    fn left(&self, grows: &Growing) -> String {
        let left = grows.ripe.0.saturating_sub(self.sim.world.now.0);
        // To the minute: a clock of days needs no seconds.
        let minute = Steps::secs(60).0;
        let left = if left > minute {
            left.div_ceil(minute) * minute
        } else {
            left
        };
        self.fmt.duration_steps(left)
    }

    fn picture(&self, plot: &Plot) -> Picture {
        let grows = plot.grows.as_ref();
        let growth = grows.map(|g| farm::growth(g, self.sim.world.now));
        Picture {
            crop: grows.map(|g| self.crop(g.crop).id.clone()),
            stage: growth.map_or(0, stage),
            garden: plot.garden,
            icon: grows
                .map(|g| g.crop)
                .or(plot.plan)
                .map_or_default(|crop| self.icon(crop)),
        }
    }

    /// How `plot` stands, and the words for it.
    // check-text: not player text, text keys
    fn stand(&self, plot: &Plot) -> (Stand, String) {
        let said = |stand, key: &str| (stand, self.text.get(key));
        match farm::wants(self.content(), &self.sim.world, plot) {
            Ok(Some(Do::Care)) => match plot.grows.as_ref() {
                Some(g) if self.sim.world.now < g.ripe => {
                    let words = [("time", &self.left(g) as _)];
                    let said = self.text.ctx().text_with("farm.care_due", &words);
                    (Stand::Care, said)
                }
                // Its cares are done with the harvest.
                _ => said(Stand::Ripe, "farm.ripe"),
            },
            Ok(Some(Do::Harvest)) => said(Stand::Ripe, "farm.ripe"),
            Ok(Some(Do::Sow)) => said(Stand::ToSow, "farm.to_sow"),
            Ok(Some(Do::Soil) | None) => match &plot.grows {
                Some(g) => (Stand::Growing, self.left(g)),
                None => said(Stand::Empty, "farm.empty"),
            },
            Err(Refusal::BankFull) => said(Stand::Blocked, "farm.no_room"),
            Err(Refusal::NoInputs(_)) => said(Stand::Blocked, "farm.no_seed"),
            Err(why) => (Stand::Blocked, refusal_text(self.sim, &why, self.text)),
        }
    }

    fn fact(&self, key: &str, value: String) -> Fact {
        Fact::new(self.text.get(key), value)
    }

    fn button(&self, key: &str, enabled: bool, lit: bool) -> ButtonView {
        ButtonView {
            label: self.text.get(key),
            enabled,
            lit,
        }
    }
}

/// The picture of a crop `growth` thousandths grown.
const fn stage(growth: u32) -> u8 {
    match growth {
        0..250 => 0,
        250..600 => 1,
        600..1_000 => 2,
        _ => 3,
    }
}

/// The farm's work that runs, if it does: the fields', or the garden's.
fn working(sim: &Sim) -> Option<&Work> {
    let Activity::Working(work) = &sim.world.activity else {
        return None;
    };
    farm::plans(&sim.content, work.action).then_some(work)
}

/// The job `work`, the farm's, is at, in words: the crop and the plot
/// (`Harvesting Barley, field 3`).
// check-text: not a data name, text keys and the view's words
pub fn job_words(sim: &Sim, work: &Work, text: &Text<'_>) -> Option<String> {
    let content = &sim.content;
    if !farm::plans(content, work.action) {
        return None;
    }
    let job = sim.plan_until(work.action, None, work.until).ok()?.plot?;
    let fmt = Fmt::of(text.ctx());
    let b = Build {
        sim,
        text,
        fmt: &fmt,
    };
    let plots = farm::plots(content, &sim.world);
    let at = usize::from(job.plot);
    let garden = plots.get(at)?.garden;
    let n = plots[..at].iter().filter(|p| p.garden == garden).count();
    let plot = b.number(garden, n, true);
    let crop = job.crop.map_or_default(|crop| {
        let item = b.crop(crop).item;
        super::item_in_line(content, item, text)
    });
    let key = match (job.what, garden) {
        (Do::Care, _) => "farm.job_care",
        (Do::Harvest, false) => "farm.job_harvest",
        (Do::Harvest, true) => "farm.job_pick",
        (Do::Sow, false) => "farm.job_sow",
        (Do::Sow, true) => "farm.job_plant",
        (Do::Soil, _) => "farm.job_soil",
    };
    Some(
        text.ctx()
            .text_with(key, &[("crop", &crop), ("plot", &plot)]),
    )
}

/// How many dishes of the kitchen take `item` by name.
fn dishes(content: &Content, item: ItemId) -> usize {
    let mut kitchen = content.pages.iter();
    let Some((page, _)) = kitchen.find(|(_, p)| p.pantry) else {
        return 0;
    };
    let hosts = |skill| content.skills.get(skill).page == Some(page);
    let all = content.actions.iter().filter(|(_, def)| hosts(def.skill));
    let own = |input: &Input| matches!(input, Input::Item { item: i, .. } if *i == item);
    all.filter(|(_, def)| def.inputs.iter().any(own)).count()
}

/// How many plots are ripe.
pub fn ripe(sim: &Sim) -> usize {
    let plots = sim.world.farm.plots.iter();
    let grows = plots.filter_map(|p| p.grows.as_ref());
    grows.filter(|g| g.ripe <= sim.world.now).count()
}

/// Whether the crops of the plot at `plot` are harvested by the work under
/// way, so that a ripe one is no news.
pub fn seen_to(sim: &Sim, plot: u8) -> bool {
    let plots = &sim.world.farm.plots;
    let garden = plots.get(usize::from(plot)).is_some_and(|p| p.garden);
    working(sim).is_some_and(|w| farm::in_garden(&sim.content, w.action) == garden)
}

/// The names of the crops whose level `rose` says was passed: what each skill
/// was before and is now.
pub fn opened(
    sim: &Sim,
    rose: impl Fn(rules::SkillId) -> Option<(rules::Pts, rules::Pts)>,
    text: &Text<'_>,
) -> Vec<String> {
    let content = &*sim.content;
    let new = |c: &CropDef| {
        let open = farm::work_of(content, c.garden).is_some_and(|a| sim.unlocked(a));
        let passed = farm::skill_of(content, c.garden)
            .filter(|_| open)
            .and_then(&rose);
        passed.is_some_and(|(from, to)| from < c.level && c.level <= to)
    };
    let mut new: Vec<&CropDef> = content
        .crops
        .iter()
        .map(|(_, c)| c)
        .filter(|c| new(c))
        .collect();
    new.sort_by_key(|c| std::cmp::Reverse(c.level));
    new.iter()
        .map(|c| super::item_name(content, c.item, text))
        .collect()
}

/// The body of the farm's page.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> PlotsView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return PlotsView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let content = &*sim.content;
    let b = Build {
        sim,
        text,
        fmt: &fmt,
    };
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let garden = tabs
        .get(shown)
        .and_then(|(_, actions)| actions.first())
        .is_some_and(|&a| farm::in_garden(content, a));
    let plots = farm::plots(content, &sim.world);
    let own: Vec<(u8, &Plot)> = (0u8..)
        .zip(plots.iter())
        .filter(|(_, p)| p.garden == garden)
        .collect();
    let (_, more) = farm::more(content, &sim.world, garden);
    let last = own.len() + usize::from(more.is_some());
    let picked = usize::from(ui.farm.picked[usize::from(garden)]).min(last.saturating_sub(1));
    let worked = working(sim)
        .and_then(|w| sim.plan_until(w.action, None, w.until).ok()?.plot)
        .map(|job| job.plot);

    let mut tiles: Vec<TileView> = own
        .iter()
        .enumerate()
        .map(|(n, &(at, plot))| tile(&b, plot, at, (n, picked == n, worked == Some(at))))
        .collect();
    if let Some(more) = more {
        // Short of coins, it shows how many.
        let lacks = farm::clearable(sim, garden).err();
        let lacks = lacks.filter(|why| !matches!(why, Refusal::NotEnoughCoins { .. }));
        tiles.push(TileView {
            plot: u8::MAX,
            name: text.get(if garden {
                "farm.new_bed"
            } else {
                "farm.new_field"
            }),
            picture: Picture {
                garden,
                ..Picture::default()
            },
            stand: Stand::New,
            status: lacks
                .as_ref()
                .map_or_else(String::new, |why| refusal_text(sim, why, text)),
            coins: lacks.is_none().then_some(more.coins.0),
            picked: picked == own.len(),
            ..TileView::default()
        });
    }
    let mut asks = Vec::new();
    let mut choose = None;
    let detail = match own.get(picked) {
        Some(&(at, plot)) => {
            if ui.farm.choosing && !(garden && plot.grows.is_some()) {
                choose = Some(crops(&b, plot, picked));
            }
            plot_detail(&b, (at, picked), plot, choose.is_some(), &mut asks)
        }
        None => new_detail(&b, garden, &mut asks),
    };
    let grows = own.get(picked).and_then(|(_, p)| p.grows);
    PlotsView {
        sure: grows.map(|g| {
            let words = [("crop", &b.name(g.crop) as _)];
            [
                text.ctx().text_with("farm.sure", &words),
                text.get(if garden {
                    "farm.sure_bed"
                } else {
                    "farm.sure_why"
                }),
                text.get("farm.dig_up"),
                text.get("farm.sure_no"),
            ]
        }),
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        garden,
        tiles,
        choose,
        detail,
        foot: foot(&b, garden, &mut asks),
        asks,
    }
}

/// The tile of `plot`, the `n`th of its kind.
fn tile(b: &Build<'_>, plot: &Plot, at: u8, (n, picked, worked): (usize, bool, bool)) -> TileView {
    let now = b.sim.world.now;
    let grows = plot.grows.as_ref();
    let (stand, status) = b.stand(plot);
    let crop = grows.map(|g| g.crop).or(plot.plan);
    TileView {
        plot: at,
        name: crop.map_or_else(|| b.number(plot.garden, n, false), |crop| b.name(crop)),
        picture: b.picture(plot),
        stand,
        status,
        coins: None,
        growth: grows.map(|g| farm::growth(g, now)),
        care: grows.map_or((0, 0, 0), |g| {
            let due = farm::care_due(b.content(), g, now);
            (g.cared, due, b.crop(g.crop).care)
        }),
        picked,
        worked,
    }
}

/// What there is to know of `plot`, a line each.
// check-text: not a data name, text keys and the view's words
fn plot_facts(b: &Build<'_>, plot: &Plot) -> Vec<Fact> {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (content, world) = (b.content(), &sim.world);
    let ctx = text.ctx();
    let grows = plot.grows.as_ref();
    let crop = grows.map(|g| g.crop).or(plot.plan);
    let mut facts = Vec::new();
    let action = farm::work_of(content, plot.garden);
    let limit = action.map_or(Ql::ZERO, |a| rules::improve::limit(content, world, a));
    let soil = ctx.text_with(
        "farm.of_limit",
        &[("ql", &fmt.ql(plot.soil.0)), ("limit", &fmt.ql(limit.0))],
    );
    facts.push(b.fact("farm.soil", soil));
    if let Some(crop) = crop {
        let def = b.crop(crop);
        let most = def.care;
        if let Some(g) = grows {
            let care = ctx.text_with("farm.care_of", &[("done", &g.cared), ("of", &most)]);
            facts.push(b.fact("farm.care", care));
        } else {
            let grow = rules::mods::faster_growth(content, world, def.grow);
            facts.push(b.fact("farm.grows", fmt.duration_steps(grow.into())));
        }
        let seed = grows.map(|g| (g.ql, g.picked)).or_else(|| {
            let seed = farm::seed(content, world, plot, crop)?;
            let picked = match &seed {
                Seed::Plant(_, plant) => plant.picked,
                _ => 0,
            };
            Some((seed.ql(), picked))
        });
        if let Some((ql, picked)) = seed {
            let key = if plot.garden {
                "farm.plant_ql"
            } else {
                "farm.seed_ql"
            };
            facts.push(b.fact(key, fmt.ql(ql.0)));
            if plot.garden {
                let times = ctx.text_with("farm.times", &[("n", &picked)]);
                facts.push(b.fact("farm.picked", times));
            }
        }
        if let Some(all) = farm::harvest(sim, plot, most) {
            let (lo, hi) = all.count;
            let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
            let words = if lo == hi {
                count(lo)
            } else {
                format!("{}-{}", count(lo), count(hi))
            };
            facts.push(b.fact("farm.gives", words));
            let ql = format!("{}-{}", fmt.ql(all.ql.0.0), fmt.ql(all.ql.1.0));
            facts.push(b.fact("farm.gives_ql", ql));
        }
        if farm::turned(content, plot, def) {
            facts.push(b.fact("farm.turned", turned(content)));
        }
    }
    facts
}

/// The buttons of the plot at `at`, and what each asks for in `asks`.
// check-text: not a data name, text keys and the view's words
fn plot_buttons(
    b: &Build<'_>,
    (at, plot): (u8, &Plot),
    choosing: bool,
    asks: &mut Vec<(u32, Command)>,
) -> Vec<(u32, ButtonView)> {
    let grows = plot.grows.as_ref();
    let mut buttons = Vec::new();
    // A bed's plant stays: there is nothing to sow after it.
    let stays = plot.garden && grows.is_some();
    if !stays {
        let key = match (choosing, plot.plan) {
            (true, _) => "farm.back",
            (false, Some(_)) => "farm.change",
            (false, None) => "farm.choose",
        };
        buttons.push((item::CHANGE, b.button(key, true, plot.plan.is_none())));
    }
    if let Some(crop) = plot.plan
        && !stays
        && !choosing
        && elsewhere(b, plot.garden, crop)
    {
        let key = if plot.garden {
            "farm.all_beds"
        } else {
            "farm.all_fields"
        };
        buttons.push((item::ALL, b.button(key, true, false)));
        asks.push((item::ALL, Command::Farm(FarmCmd::PlanAll { crop })));
    }
    if grows.is_some() {
        buttons.push((item::DIG, b.button("farm.dig_up", true, false)));
        asks.push((item::DIG, Command::Farm(FarmCmd::DigUp { plot: at })));
    } else if choosing && plot.plan.is_some() {
        buttons.push((item::LEAVE, b.button("farm.leave", true, false)));
        let leave = FarmCmd::Plan {
            plot: at,
            crop: None,
        };
        asks.push((item::LEAVE, Command::Farm(leave)));
    }
    buttons
}

/// What there is to know of `plot`, the `n`th of its kind.
// check-text: not a data name, text keys and the view's words
fn plot_detail(
    b: &Build<'_>,
    (at, n): (u8, usize),
    plot: &Plot,
    choosing: bool,
    asks: &mut Vec<(u32, Command)>,
) -> PlotDetail {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (content, world) = (b.content(), &sim.world);
    let ctx = text.ctx();
    let grows = plot.grows.as_ref();
    let number = b.number(plot.garden, n, false);
    let (_, status) = b.stand(plot);
    let status = match grows {
        Some(g) if world.now < g.ripe => ctx.text_with("farm.ripe_in", &[("time", &b.left(g))]),
        Some(_) => text.get("farm.ripe"),
        None => status,
    };
    let crop = grows.map(|g| g.crop).or(plot.plan);
    let mut facts = plot_facts(b, plot);
    let mut buttons = plot_buttons(b, (at, plot), choosing, asks);
    let wants = farm::wants(content, world, plot);
    let trouble = wants.err().map(|why| match why {
        Refusal::BankFull => text.get("farm.trouble_room"),
        Refusal::NoInputs(item) => {
            let name = b.item(item);
            let need = crop.map_or(0, |c| b.crop(c).seed);
            ctx.text_with("farm.trouble_seed", &[("n", &need), ("item", &name)])
        }
        why => refusal_text(sim, &why, text),
    });
    let empty = plot.plan.filter(|_| grows.is_none() && !choosing);
    if let Some((buy, copper, enabled)) = empty.and_then(|crop| seed_to_buy(sim, crop)) {
        let price = text.get("farm.seed_price");
        facts.push(Fact::price(price, fmt.coins(copper), copper));
        // First: it is what the plot waits for.
        buttons.insert(0, (item::BUY, b.button("farm.buy", enabled, enabled)));
        asks.push((item::BUY, buy));
    }
    let next = plot.plan.filter(|_| grows.is_some() && !plot.garden);
    PlotDetail {
        about: if crop.is_some() {
            format!("{number} · {status}")
        } else {
            status
        },
        name: crop.map_or(number, |crop| b.name(crop)),
        picture: b.picture(plot),
        growth: grows.map(|g| farm::growth(g, world.now)),
        facts,
        next: next.map(|crop| {
            let words = ctx.text_with("farm.next", &[("crop", &b.name(crop))]);
            (b.icon(crop), words)
        }),
        trouble,
        buttons,
    }
}

/// What another family than the last gives more, in words.
fn turned(content: &Content) -> String {
    format!("+{}%", content.tuning.farm.turned.0 / 100)
}

/// Whether some other plot could be sown with `crop` and isn't to be.
fn elsewhere(b: &Build<'_>, garden: bool, crop: CropId) -> bool {
    let plots = farm::plots(b.content(), &b.sim.world);
    let mut own = plots.iter().filter(|p| p.garden == garden);
    own.any(|p| p.plan != Some(crop) && !(garden && p.grows.is_some()))
}

/// The purchase of the seed that lacks for every empty plot to be sown with
/// `crop`, its price, and whether it can be made; none when nothing lacks or
/// no shop sells it.
fn seed_to_buy(sim: &Sim, crop: CropId) -> Option<(Command, u64, bool)> {
    use rules::content::kinds::shop::Give;
    let (content, world) = (&*sim.content, &sim.world);
    let def = content.crops.get(crop);
    let plots = farm::plots(content, world);
    let own = |plot: &&Plot| plot.garden == def.garden && plot.plan == Some(crop);
    let mut waits = 0u32;
    let mut nursery = world.farm.nursery.iter().filter(|p| p.crop == crop).count();
    for plot in plots.iter().filter(own).filter(|p| p.grows.is_none()) {
        let kept = plot.stock.is_some_and(|(kept, _)| kept == crop);
        if plot.garden && nursery > 0 {
            nursery -= 1;
        } else if !kept {
            waits += def.seed;
        }
    }
    // What a sowing takes is of one stack: the largest plain one counts.
    let plain = world.bank.stacks_of(def.plant);
    let plain = plain.filter(|(key, s)| key.is_plain() && !s.locked);
    let held = plain.map(|(_, s)| s.count).max().unwrap_or(0);
    let lacks = waits.saturating_sub(u32::try_from(held).unwrap_or(u32::MAX));
    if lacks == 0 {
        return None;
    }
    content.shops.iter().find_map(|(shop, s)| {
        let mut offers = (0u16..).zip(&s.offers);
        let sells = |o: &rules::content::kinds::shop::Offer| {
            matches!(o.give, Give::Item { item, .. } if item == def.plant)
                && sim.first_unmet(&o.requires).is_none()
        };
        let (offer, row) = offers.find(|(_, o)| sells(o))?;
        let bought = world.shops.count(shop, offer);
        let price = total_price(row, bought, lacks).0;
        let buy = Command::Shop(ShopCmd::Buy {
            shop,
            offer,
            count: lacks,
        });
        let can = shuyi::core::TurnRules::check(sim, &buy).is_ok();
        Some((buy, price, can))
    })
}

/// What one more field or bed asks for.
// check-text: not a data name, text keys and the view's words
fn new_detail(b: &Build<'_>, garden: bool, asks: &mut Vec<(u32, Command)>) -> PlotDetail {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (_, more) = farm::more(b.content(), &sim.world, garden);
    let Some(more) = more else {
        return PlotDetail::default();
    };
    let can = farm::clearable(sim, garden);
    let mut facts = Vec::new();
    if let Some(skill) = farm::skill_of(b.content(), garden) {
        let name = text.get(&format!("skill.{}", b.content().skills.get(skill).id));
        facts.push(Fact::new(name, more.level.whole().to_string()));
    }
    let coins = more.coins.0;
    let price = Fact::price(text.get("farm.price"), fmt.coins(coins), coins);
    facts.push(price);
    for input in &more.inputs {
        let (name, need, held) = asked(b, input);
        let words = [("held", &fmt.count(held) as _), ("need", &need as _)];
        facts.push(Fact::new(
            name,
            text.ctx().text_with("farm.held_of", &words),
        ));
    }
    let key = if garden {
        "farm.make_bed"
    } else {
        "farm.make_field"
    };
    asks.push((item::CLEAR, Command::Farm(FarmCmd::Clear { garden })));
    PlotDetail {
        name: text.get(if garden {
            "farm.new_bed"
        } else {
            "farm.new_field"
        }),
        about: text.get(if garden {
            "farm.new_bed_about"
        } else {
            "farm.new_field_about"
        }),
        picture: Picture {
            garden,
            ..Picture::default()
        },
        facts,
        trouble: can.as_ref().err().map(|why| match why {
            Refusal::NotEnoughCoins { .. } => text.get("shop.need"),
            why => refusal_text(sim, why, text),
        }),
        buttons: vec![(item::CLEAR, b.button(key, can.is_ok(), true))],
        ..PlotDetail::default()
    }
}

/// What `input` is called, how many it takes and how many are held.
fn asked(b: &Build<'_>, input: &Input) -> (String, u32, i64) {
    let bank = &b.sim.world.bank;
    let content = b.content();
    let (name, need, held) = match *input {
        Input::Item { item, count, .. } => (b.item(item), count, free(bank, item)),
        Input::Tag { tag, count, .. } => {
            let name = b.text.get(&format!("tag.{}", content.tags.name(tag)));
            (name, count, tagged(b.sim, tag))
        }
    };
    (name, need, i64::try_from(held).unwrap_or(i64::MAX))
}

/// How many units of `tag` the bank holds.
fn tagged(sim: &Sim, tag: rules::TagId) -> u64 {
    let items = sim.content.items_with_tag.get(&tag).into_iter().flatten();
    items.map(|&item| free(&sim.world.bank, item)).sum()
}

/// How many plain units of `item` work may take: none of a locked stack.
fn free(bank: &Bank, item: ItemId) -> u64 {
    let stacks = bank.stacks_of(item);
    let free = stacks.filter(|(key, s)| key.is_plain() && !s.locked);
    free.map(|(_, s)| s.count).sum()
}

/// The crops that can grow in `plot`, the `n`th of its kind.
// check-text: not a data name, text keys and the view's words
fn crops(b: &Build<'_>, plot: &Plot, n: usize) -> ChooseView {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (content, world) = (b.content(), &sim.world);
    let ctx = text.ctx();
    let mut rows: Vec<(CropId, &CropDef)> = content
        .crops
        .iter()
        .filter(|(_, c)| c.garden == plot.garden)
        .collect();
    rows.sort_by_key(|(id, c)| (c.level, *id));
    let row = |(id, c): (CropId, &CropDef)| {
        let locked = farm::grown(content, world, id).err();
        let held = free(&world.bank, c.plant);
        let grow = rules::mods::faster_growth(content, world, c.grow);
        let dishes = dishes(content, c.item);
        CropRow {
            id: id.0,
            crop: c.id.clone(),
            icon: b.icon(id),
            name: b.name(id),
            grows: fmt.duration_steps(grow.into()),
            held: fmt.count(i64::try_from(held).unwrap_or(i64::MAX)),
            enough: farm::seed(content, world, plot, id).is_some(),
            dishes: if dishes == 0 {
                String::new()
            } else {
                dishes.to_string()
            },
            turned: if farm::turned(content, plot, c) {
                turned(content)
            } else {
                String::new()
            },
            locked: locked.map(|why| refusal_text(sim, &why, text)),
            picked: plot.plan == Some(id),
        }
    };
    let plot_name = b.number(plot.garden, n, true);
    let key = if plot.garden {
        "farm.plant_in"
    } else {
        "farm.sow_in"
    };
    ChooseView {
        title: ctx.text_with(key, &[("plot", &plot_name)]),
        heads: [
            text.get("farm.head_grows"),
            text.get("farm.head_held"),
            text.get("farm.head_dishes"),
        ],
        rows: rows.into_iter().map(row).collect(),
    }
}

/// What is due and what does it, on the fields' tab or the garden's.
// check-text: not a data name, text keys and the view's words
fn foot(b: &Build<'_>, garden: bool, asks: &mut Vec<(u32, Command)>) -> FarmFoot {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (content, world) = (b.content(), &sim.world);
    let ctx = text.ctx();
    let runs = working(sim);
    let round = farm::round(sim);
    let on_round = runs.is_some_and(|w| work::errand(world, w));
    let start = |action: ActionId, until: Until| Command::Start {
        action,
        target: None,
        until,
    };
    let action = farm::work_of(content, garden);
    let can = |action: ActionId, until| work_check(sim, action, until);
    let locked = action.and_then(|a| {
        let plan = sim.plan(a, None).ok()?;
        plan.missing.into_iter().next()
    });
    if let Some(action) = round {
        asks.push((item::ROUND, start(action, Until::Due)));
    }
    if runs.is_some() {
        asks.push((item::WORK, Command::Stop));
    } else if let Some(action) = action {
        asks.push((item::WORK, start(action, Until::Forever)));
    }
    let compost = world.farm.compost;
    let toggle = FarmCmd::Compost { on: !compost };
    asks.push((item::COMPOST, Command::Farm(toggle)));
    let (words, note) = match (runs, &locked) {
        (Some(work), _) => {
            let job = job_words(sim, work, text).unwrap_or_default();
            let left = fmt.duration_steps(work.timer.remaining().into());
            (job, left)
        }
        (None, Some(why)) => (
            refusal_text(sim, why, text),
            toward_text(sim, why, text, fmt),
        ),
        (None, None) => due_words(b),
    };
    let held = content.tuning.farm.compost;
    let held = held.map_or(0, |(tag, _)| tagged(sim, tag));
    let held = fmt.count(i64::try_from(held).unwrap_or(i64::MAX));
    let key = match (runs.is_some(), garden) {
        (true, _) => "pages.stop",
        (false, false) => "action.work_fields",
        (false, true) => "action.work_garden",
    };
    let goes = action.is_some_and(|a| can(a, Until::Forever));
    FarmFoot {
        words,
        note,
        toward: locked.as_ref().and_then(|why| toward(sim, why)),
        locked: locked.map(|why| refusal_text(sim, &why, text)),
        progress: runs.map(|w| (w.timer.elapsed(), w.timer.length())),
        round: b.button(
            "farm.round",
            !on_round && round.is_some_and(|a| can(a, Until::Due)),
            true,
        ),
        work: b.button(key, runs.is_some() || goes, false),
        compost: b.button(
            if compost {
                "farm.compost_on"
            } else {
                "farm.compost_off"
            },
            true,
            compost,
        ),
        compost_held: ctx.text_with("farm.compost_held", &[("n", &held)]),
    }
}

/// Whether `action` can be started `until` then.
fn work_check(sim: &Sim, action: ActionId, until: Until) -> bool {
    let plan = sim.plan_until(action, None, until);
    let dead = matches!(sim.world.activity, Activity::Dead { .. });
    !dead && plan.is_ok_and(|p| p.missing.is_empty())
}

/// What is due everywhere on the farm, and how long it takes; or that nothing
/// is, and what is ripe next.
// check-text: not a data name, text keys and the view's words
fn due_words(b: &Build<'_>) -> (String, String) {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (content, world) = (b.content(), &sim.world);
    let ctx = text.ctx();
    let both = [false, true].map(|garden| farm::due(content, world, garden));
    let plots = farm::plots(content, world);
    let cares = |p: &&Plot| {
        let due = |g: &Growing| farm::care_due(content, g, world.now) > 0;
        p.grows.as_ref().is_some_and(due)
    };
    let counts = [
        ("farm.due_ripe", both[0].ripe + both[1].ripe),
        (
            "farm.due_care",
            u32::try_from(plots.iter().filter(cares).count()).unwrap_or(0),
        ),
        ("farm.due_sow", both[0].sow + both[1].sow),
    ];
    let words: Vec<String> = counts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(key, n)| ctx.text_with(key, &[("n", n)]))
        .collect();
    if words.is_empty() {
        let grows = plots.iter().filter_map(|p| p.grows.as_ref());
        let first = grows.filter(|g| world.now < g.ripe).min_by_key(|g| g.ripe);
        // What waits for the player comes before what only takes time.
        let waits = |why: fn(&Refusal) -> bool| {
            let mut all = plots.iter();
            all.any(|p| farm::wants(content, world, p).is_err_and(|e| why(&e)))
        };
        if waits(|e| *e == Refusal::BankFull) {
            return (text.get("pages.bank_full"), text.get("farm.trouble_room"));
        }
        if waits(|e| matches!(e, Refusal::NoInputs(_))) {
            return (text.get("farm.nothing_due"), text.get("farm.waits_seed"));
        }
        let note = first.map_or_else(
            || text.get("farm.nothing_grows"),
            |g| {
                let words = [("crop", &b.name(g.crop) as _), ("time", &b.left(g) as _)];
                ctx.text_with("farm.ripe_next", &words)
            },
        );
        return (text.get("farm.nothing_due"), note);
    }
    // A miss is done again, so the odds count.
    let time = [false, true].into_iter().zip(both).map(|(garden, due)| {
        let plan = farm::work_of(content, garden)
            .and_then(|a| sim.plan_until(a, None, Until::Due).ok())
            .filter(|p| p.plot.is_some() && p.chance.0 > 0);
        let one = plan.map_or(0, |p| {
            u64::from(p.steps) * u64::from(Chance::ONE.0) / u64::from(p.chance.0)
        });
        one * u64::from(due.jobs())
    });
    let secs = Steps(time.sum()).0.div_ceil(Steps::PER_SECOND);
    // To ten seconds: it is only about.
    let time = fmt.duration_secs(secs.div_ceil(10) * 10);
    let note = ctx.text_with("farm.takes", &[("time", &time)]);
    (words.join(", "), note)
}

/// What the pointer asks of the farm's page this frame.
pub fn input(view: &PlotsView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let mut intents = Vec::new();
    let clicked = pointer.clicked;
    if let Some(tab) = item_of(clicked, widget::TAB) {
        ui.farm.choosing = false;
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX)));
    }
    if let Some(n) = item_of(clicked, widget::SLOT).filter(|&n| n < view.tiles.len()) {
        ui.farm.picked[usize::from(view.garden)] = u8::try_from(n).unwrap_or(0);
    }
    if let Some(choose) = &view.choose
        && let Some(row) = item_of(clicked, widget::RECIPE).and_then(|n| choose.rows.get(n))
        && row.locked.is_none()
    {
        let picked = view.tiles.iter().find(|t| t.picked);
        intents.extend(picked.map(|tile| {
            let crop = Some(CropId(row.id));
            Intent::Run(Command::Farm(FarmCmd::Plan {
                plot: tile.plot,
                crop,
            }))
        }));
        close(ui);
    }
    let Some(hit) = clicked.filter(|h| h.widget == widget::BUTTON) else {
        return intents;
    };
    if hit.item == item::CHANGE {
        if ui.farm.choosing {
            close(ui);
        } else {
            ui.farm.choosing = true;
            ui.scrolls.remove(&ui.page);
        }
        return intents;
    }
    let pressed = buttons(view)
        .filter(|(_, b)| b.enabled)
        .any(|(item, _)| item == hit.item);
    let asks = view.asks.iter().find(|(item, _)| *item == hit.item);
    if let Some((_, command)) = asks.filter(|_| pressed) {
        if hit.item == item::LEAVE {
            close(ui);
        }
        let sure = view.sure.clone().filter(|_| hit.item == item::DIG);
        intents.push(match sure {
            Some([title, question, yes, no]) => {
                Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
                    title,
                    question,
                    copper: None,
                    yes,
                    no,
                    then: Intent::Run(command.clone()),
                })))
            }
            None => Intent::Run(command.clone()),
        });
    }
    intents
}

/// Every button of the page, by its item.
pub fn buttons(view: &PlotsView) -> impl Iterator<Item = (u32, &ButtonView)> {
    let foot = &view.foot;
    let own = view.detail.buttons.iter();
    own.map(|(item, b)| (*item, b)).chain([
        (item::ROUND, &foot.round),
        (item::WORK, &foot.work),
        (item::COMPOST, &foot.compost),
    ])
}

/// Whether crop `row` of the list still waits for a level, and which.
pub fn locked(view: &PlotsView, row: u32) -> Option<&String> {
    let rows = &view.choose.as_ref()?.rows;
    rows.get(usize::try_from(row).ok()?)?.locked.as_ref()
}

/// Why `BUTTON` item `item` is off, where the page says it.
pub fn why_off(view: &PlotsView, item: u32) -> Option<String> {
    let off = buttons(view).any(|(own, b)| own == item && !b.enabled);
    match item {
        _ if !off => None,
        item::ROUND if view.foot.progress.is_none() => Some(view.foot.note.clone()),
        item::CLEAR => view.detail.trouble.clone(),
        _ => None,
    }
}

/// Puts the list of crops away.
fn close(ui: &mut UiState) {
    ui.farm.choosing = false;
    ui.scrolls.remove(&ui.page);
}

/// The hint of `BUTTON` item `item`, as a text key.
// check-text: not player text, text keys
pub const fn hint(item: u32, view: &PlotsView) -> Option<&'static str> {
    Some(match item {
        item::ROUND => "hint.farm_round",
        item::WORK if view.foot.progress.is_some() => "hint.stop",
        item::WORK => "hint.farm_work",
        item::CHANGE => "hint.farm_change",
        item::ALL => "hint.farm_all",
        item::DIG if view.garden => "hint.farm_dig_bed",
        item::DIG => "hint.farm_dig",
        item::BUY => "hint.farm_buy",
        item::CLEAR => "hint.farm_clear",
        item::LEAVE => "hint.farm_leave",
        item::COMPOST => "hint.farm_compost",
        _ => return None,
    })
}
