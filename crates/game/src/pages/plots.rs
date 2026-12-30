//! The farm's page (ticket 0351): a tile for each field or bed, the one
//! picked told of beside them, and under it what is due and the buttons that
//! have it done. *Change* turns the tiles into the list of crops. The season is
//! at the top; a field's rotation is a row of its crops, a click on one of which
//! opens the list for that step (ticket 0352).
//!
//! What a plot does and gives is the rules' (`rules::farm`); this file only
//! puts it in words. A click on a tile picks it; the one after the last tells
//! what one more plot asks for. The game is played with the mouse alone
//! (ADR-0011).

use rules::allow::Taker;
use rules::content::Content;
use rules::content::kinds::action::Input;
use rules::content::kinds::crop::CropDef;
use rules::event::Event;
use rules::farm::rotation::{self, Order};
use rules::farm::{self, Do, FarmCmd, FarmEvent, Growing, Plot, STEPS, Season, Seed};
use rules::shop::{ShopCmd, total_price};
use rules::state::{Activity, Bank, Pick, Until, Work};
use rules::units::{Chance, Ql, Steps};
use rules::{ActionId, Command, CropId, ItemId, Refusal, Sim, work};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bank::Fact;
use super::cards::item_of;
use super::need::{self, NeedView, Want};
use super::{refusal_text, toward, toward_text};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::asks;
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
    /// Plans a rotation for the field picked.
    pub const AUTO: u32 = 9;
    /// The first step of the rotation of the field picked; the others follow.
    pub const STEP: u32 = 20;
}

/// The farm page's own state in the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FarmUi {
    /// The tile picked among the fields, and among the beds.
    pub picked: [u8; 2],
    /// Whether the list of crops shows in place of the tiles.
    pub choosing: bool,
    /// The step of the field's rotation it is for.
    pub step: u8,
}

/// The season, at the top of the page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SeasonView {
    /// Its id.
    pub id: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How long it goes on, in words.
    pub left: String,
}

/// A step of a field's rotation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StepView {
    /// The crop's icon; none for the place of one more.
    pub icon: IconRef,
    /// The crop's name.
    pub name: String,
    /// Whether it is sown next.
    pub next: bool,
    /// Whether it is out of season.
    pub off: bool,
    /// Whether the list of crops is open for it.
    pub open: bool,
    /// The seed that lacks for it, in words; none where there is enough.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lacks: Option<String>,
}

impl StepView {
    /// Its hint: an icon alone doesn't say its crop.
    // check-text: not a data name, text keys and the view's words
    pub fn hint(&self, text: &Text<'_>) -> String {
        let key = match (self.name.is_empty(), self.off) {
            (true, _) => return text.get("hint.farm_step_new"),
            (false, true) => "hint.farm_step_off",
            (false, false) => "hint.farm_step",
        };
        let hint = text.ctx().text_with(key, &[("crop", &self.name)]);
        match &self.lacks {
            // check-text: not a data name, the view's words in the player's language
            Some(lacks) => format!("{lacks}. {hint}"),
            None => hint,
        }
    }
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
    /// The season's id.
    pub season: String,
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
    /// The page of the Almanac of what it shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<Entry>,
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
    /// What one more plot is made of, and where each is had.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<NeedView>,
    /// What is sown next: its icon and its words.
    pub next: Option<(IconRef, String)>,
    /// A field's rotation, and the place of one more step.
    pub steps: Vec<StepView>,
    /// Whether other fields go on with the same rotation, made by hand.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub together: bool,
    /// The button that plans it, beside them.
    pub auto: Option<ButtonView>,
    /// What keeps its next job from being done.
    pub trouble: Option<String>,
    /// The same in fewer words, for where there is no room for it: each step says
    /// its own part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble_short: Option<String>,
    /// What the seed that lacks costs, in copper: said on its button.
    pub seed: Option<u64>,
    /// What that is for want of, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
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
    /// Its seed, and where it is had; none while the crop waits for a level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<NeedView>,
    /// How many dishes take it by name.
    pub dishes: String,
    /// The name of its family; none in the garden.
    pub family: String,
    /// Whether it grows well in each season.
    pub seasons: [bool; 4],
    /// Whether it is in season now.
    pub in_season: bool,
    /// What the soil gains or loses by it, and whether it gains, if it does
    /// either (`+1.20`).
    pub soil: Option<(String, Option<bool>)>,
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
    /// The words over its columns: grows, held, dishes, seasons, soil.
    pub heads: [String; 5],
    /// The families in the order they go best, and which goes next here; none
    /// for a bed.
    pub wheel: Vec<(String, bool)>,
    /// What that order brings, in words.
    pub tip: String,
    /// Which season it is, from 0.
    pub season: u8,
    /// The step of the rotation it is for.
    pub step: u8,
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
    /// What goes on after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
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
    /// The same, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compost_need: Option<NeedView>,
}

/// The farm page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PlotsView {
    /// The fields and the garden.
    pub tabs: Vec<TabView>,
    /// Whether the garden shows.
    pub garden: bool,
    /// The season.
    pub season: SeasonView,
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

impl PlotsView {
    /// The step of the rotation shown that `BUTTON` item `item` is.
    pub fn step_at(&self, item: u32) -> Option<&StepView> {
        let step = usize::try_from(item.checked_sub(item::STEP)?).ok()?;
        self.detail.steps.get(step)
    }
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
            season: self.season().id().to_owned(),
            icon: self.crop_of(plot).map_or_default(|crop| self.icon(crop)),
        }
    }

    fn season(&self) -> Season {
        farm::season(self.content(), &self.sim.world)
    }

    /// What grows in `plot`, or is sown there next.
    fn crop_of(&self, plot: &Plot) -> Option<CropId> {
        let grows = plot.grows.map(|g| g.crop);
        grows.or_else(|| farm::to_sow(self.content(), &self.sim.world, plot))
    }

    /// The name of the family of `crop`.
    fn family(&self, crop: CropId) -> String {
        self.text.get(&format!("family.{}", self.crop(crop).family))
    }

    /// The most soil the skill allows in `garden` or the fields.
    fn limit(&self, garden: bool) -> Ql {
        let action = farm::work_of(self.content(), garden);
        action.map_or(Ql::ZERO, |a| {
            rules::improve::limit(self.content(), &self.sim.world, a)
        })
    }

    /// The soil of `plot` after a harvest of `crop`, and what does that.
    // check-text: not player text, text keys
    fn soil_after(&self, plot: &Plot, crop: CropId) -> String {
        let content = self.content();
        let soil = rotation::soil_after(content, plot, crop, self.limit(false));
        let order = rotation::order(content, plot.last, crop);
        if soil == plot.soil {
            let again = order == Order::Again;
            let key = if again {
                "farm.soil_low"
            } else {
                "farm.soil_stays"
            };
            return self.text.get(key);
        }
        let up = soil > plot.soil;
        let why = match (up, order) {
            (true, Order::Next) => "farm.why_next",
            (true, _) => "farm.why_feeds",
            (false, Order::Again) => "farm.why_again",
            (false, _) => "farm.why_takes",
        };
        let family = self.family(crop).to_lowercase();
        let why = self.text.ctx().text_with(why, &[("family", &family)]);
        let words = [("ql", &self.fmt.ql(soil.0) as _), ("why", &why as _)];
        let key = if up { "farm.soil_up" } else { "farm.soil_down" };
        self.text.ctx().text_with(key, &words)
    }

    /// How much more a crop in good order gives, in percent.
    fn turned(&self) -> u32 {
        self.content().tuning.farm.turned.0 / 100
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

/// The season and how long it goes on.
// check-text: not player text, text keys
fn season_view(b: &Build<'_>) -> SeasonView {
    let season = b.season();
    let left = farm::seasons::season_left(b.content(), &b.sim.world);
    let day = Steps::secs(86_400).0;
    // The last day by the hour.
    let left = if left.0 > day {
        let days = left.0.div_ceil(day);
        b.text.ctx().text_with("farm.days_left", &[("n", &days)])
    } else {
        let minute = Steps::secs(60).0;
        let time = b.fmt.duration_steps(left.0.div_ceil(minute) * minute);
        b.text.ctx().text_with("farm.time_left", &[("time", &time)])
    };
    SeasonView {
        id: season.id().to_owned(),
        icon: IconRef::new(format!("season.{}", season.id())),
        name: b.text.get(&format!("season.{}", season.id())),
        left,
    }
}

/// The news of the season that turned, once the farm is there, with its icon.
// check-text: not player text, text keys
pub fn news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<(String, String)> {
    let Event::Farm(FarmEvent::Season { season }) = event else {
        return None;
    };
    farm::work_of(&sim.content, false).filter(|&a| sim.unlocked(a))?;
    let id = season.id();
    let words = text.get(&format!("toast.season.{id}"));
    Some((words, format!("season.{id}")))
}

/// The tile picked of the fields or the `garden`'s beds, of `count`.
fn place(ui: &UiState, garden: bool, count: usize) -> usize {
    usize::from(ui.farm.picked[usize::from(garden)]).min(count.saturating_sub(1))
}

/// The plot picked among the fields or the `garden`'s beds, if it is one there is.
pub fn picked(sim: &Sim, ui: &UiState, garden: bool) -> Option<u8> {
    let plots = farm::plots(&sim.content, &sim.world);
    let own: Vec<u8> = (0u8..)
        .zip(plots.iter())
        .filter(|(_, p)| p.garden == garden)
        .map(|(at, _)| at)
        .collect();
    let (_, more) = farm::more(&sim.content, &sim.world, garden);
    let count = own.len() + usize::from(more.is_some());
    own.get(place(ui, garden, count)).copied()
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
    let picked = place(ui, garden, own.len() + usize::from(more.is_some()));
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
                season: b.season().id().to_owned(),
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
                let steps = plot.steps().len().min(STEPS - 1);
                let step = usize::from(ui.farm.step).min(steps);
                choose = Some(crops(&b, plot, (picked, step)));
            }
            let step = choose.as_ref().map(|c| c.step);
            plot_detail(&b, (at, picked), plot, step, &mut asks)
        }
        None => new_detail(&b, garden, &mut asks),
    };
    let grows = own.get(picked).and_then(|&(at, p)| {
        asks::loss(sim, &Command::Farm(FarmCmd::DigUp { plot: at }))?;
        p.grows
    });
    let keeps = own.get(picked).is_some_and(|(_, p)| p.rotates() || p.auto);
    PlotsView {
        sure: grows.map(|g| {
            let words = [("crop", &b.name(g.crop) as _)];
            [
                text.ctx().text_with("farm.sure", &words),
                text.get(match garden {
                    true => "farm.sure_bed",
                    false if keeps => "farm.sure_plan",
                    false => "farm.sure_why",
                }),
                text.get("farm.dig_up"),
                text.get("farm.sure_no"),
            ]
        }),
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        garden,
        season: season_view(&b),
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
    let status = match grows {
        Some(g) if g.off && stand == Stand::Growing => {
            let words = [("time", &status as _)];
            b.text.ctx().text_with("farm.slow", &words)
        }
        _ => status,
    };
    let crop = b.crop_of(plot);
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
    let crop = b.crop_of(plot);
    let mut facts = Vec::new();
    let limit = b.limit(plot.garden);
    let soil = ctx.text_with(
        "farm.of_limit",
        &[("ql", &fmt.ql(plot.soil.0)), ("limit", &fmt.ql(limit.0))],
    );
    facts.push(b.fact("farm.soil", soil));
    if let Some(crop) = crop {
        let def = b.crop(crop);
        if !plot.garden {
            facts.push(b.fact("farm.soil_after", b.soil_after(plot, crop)));
        }
        if grows.map_or(!farm::in_season(content, world, crop), |g| g.off) {
            let (longer, less) = content.tuning.farm.off;
            let words = [
                ("longer", &(longer.0 / 100) as _),
                ("less", &(less.0 / 100) as _),
            ];
            facts.push(b.fact("farm.off", ctx.text_with("farm.off_costs", &words)));
        }
        let most = def.care;
        if let Some(g) = grows.filter(|g| plot.garden || !g.off) {
            let care = ctx.text_with("farm.care_of", &[("done", &g.cared), ("of", &most)]);
            facts.push(b.fact("farm.care", care));
        } else if grows.is_none() {
            let grow = farm::grows_for(content, world, crop);
            facts.push(b.fact("farm.grows", fmt.duration_steps(grow.0)));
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
            let whole = |ql: Ql| ql.0 / Ql::SCALE;
            let words = [
                ("count", &words as _),
                ("lo", &whole(all.ql.0) as _),
                ("hi", &whole(all.ql.1) as _),
            ];
            let follows = rotation::order(content, plot.last, crop) == Order::Next;
            let label = if follows && !plot.garden {
                ctx.text_with("farm.gives_more", &[("n", &b.turned())])
            } else {
                text.get("farm.gives")
            };
            facts.push(Fact::new(label, ctx.text_with("farm.gives_of", &words)));
        }
    }
    facts
}

/// The buttons of the plot at `at`, and what each asks for in `asks`.
// check-text: not a data name, text keys and the view's words
fn plot_buttons(
    b: &Build<'_>,
    (at, plot): (u8, &Plot),
    step: Option<u8>,
    asks: &mut Vec<(u32, Command)>,
) -> Vec<(u32, ButtonView)> {
    let grows = plot.grows.as_ref();
    let choosing = step.is_some();
    let mut buttons = Vec::new();
    // A bed's plant stays: there is nothing to sow after it.
    let stays = plot.garden && grows.is_some();
    // A field's crops are changed by a click on them.
    if !stays && (choosing || plot.garden || plot.plan.is_none()) {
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
        && elsewhere(b, at, plot)
    {
        let key = if plot.garden {
            "farm.all_beds"
        } else {
            "farm.all_fields"
        };
        buttons.push((item::ALL, b.button(key, true, false)));
        let all = if plot.rotates() {
            FarmCmd::RotateAll { plot: at }
        } else {
            FarmCmd::PlanAll { crop }
        };
        asks.push((item::ALL, Command::Farm(all)));
    }
    let steps = plot.steps().len();
    if let Some(step) = step.filter(|&s| steps > 1 && usize::from(s) < steps) {
        buttons.push((item::LEAVE, b.button("farm.take_out", true, false)));
        let out = FarmCmd::Step {
            plot: at,
            step,
            crop: None,
        };
        asks.push((item::LEAVE, Command::Farm(out)));
    } else if grows.is_some() {
        buttons.push((item::DIG, b.button("farm.dig_up", true, false)));
        asks.push((item::DIG, Command::Farm(FarmCmd::DigUp { plot: at })));
    } else if choosing && steps == 1 {
        buttons.push((item::LEAVE, b.button("farm.leave", true, false)));
        let leave = FarmCmd::Plan {
            plot: at,
            crop: None,
        };
        asks.push((item::LEAVE, Command::Farm(leave)));
    }
    buttons
}

/// The rotation of the field at `at`, the place of one more step, and the
/// button that plans it; `open` is the step the list of crops is open for.
fn steps(
    b: &Build<'_>,
    (at, plot): (u8, &Plot),
    open: Option<u8>,
    asks: &mut Vec<(u32, Command)>,
) -> (Vec<StepView>, Option<ButtonView>) {
    let (content, world) = (b.content(), &b.sim.world);
    let all = plot.steps();
    let label = if plot.auto {
        "farm.auto_on"
    } else {
        "farm.auto"
    };
    if plot.garden || all.is_empty() && open.is_none() {
        let auto = (!plot.garden).then(|| b.button("farm.auto", true, true));
        asks.push((item::AUTO, Command::Farm(FarmCmd::Auto { plot: at })));
        return (Vec::new(), auto);
    }
    let mut steps: Vec<StepView> = (0u8..)
        .zip(&all)
        .map(|(step, &crop)| StepView {
            icon: b.icon(crop),
            name: b.name(crop),
            next: plot.rotates() && step == plot.turn,
            off: !farm::in_season(content, world, crop),
            open: open == Some(step),
            lacks: None,
        })
        .collect();
    if all.len() < STEPS {
        steps.push(StepView {
            open: open.is_some_and(|o| usize::from(o) == all.len()),
            ..StepView::default()
        });
    }
    asks.push((item::AUTO, Command::Farm(FarmCmd::Auto { plot: at })));
    (steps, Some(b.button(label, !plot.auto, !plot.rotates())))
}

/// Marks the `steps` of `plot` whose seed lacks, `short` in words for each.
// check-text: not a data name, text keys and the view's words
fn mark_short(b: &Build<'_>, plot: &Plot, steps: &mut [StepView], short: &[(ItemId, String)]) {
    for (step, crop) in steps.iter_mut().zip(plot.steps()) {
        let plant = b.crop(crop).plant;
        let own = short.iter().find(|(item, _)| *item == plant);
        step.lacks = own.map(|own| {
            let words = [("seed", &own.1 as _)];
            b.text.ctx().text_with("farm.seed_missing", &words)
        });
    }
}

/// What there is to know of `plot`, the `n`th of its kind; `step` is the one
/// the list of crops is open for.
// check-text: not a data name, text keys and the view's words
fn plot_detail(
    b: &Build<'_>,
    (at, n): (u8, usize),
    plot: &Plot,
    step: Option<u8>,
    asks: &mut Vec<(u32, Command)>,
) -> PlotDetail {
    let (sim, text) = (b.sim, b.text);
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
    let crop = b.crop_of(plot);
    let facts = plot_facts(b, plot);
    let mut buttons = plot_buttons(b, (at, plot), step, asks);
    let wants = farm::wants(content, world, plot);
    let why = wants.err();
    let lack = why.as_ref().and_then(|why| need::lack(sim, why, text));
    let mut trouble = why.map(|why| match why {
        Refusal::BankFull => text.get("farm.trouble_room"),
        Refusal::NoInputs(item) => {
            let name = b.item(item);
            let need = crop.map_or(0, |c| b.crop(c).seed);
            ctx.text_with("farm.trouble_seed", &[("n", &need), ("item", &name)])
        }
        why => refusal_text(sim, &why, text),
    });
    let (mut seed, mut trouble_short) = (None, None);
    let mut of_step: Vec<(ItemId, String)> = Vec::new();
    let lacks = step.is_none().then(|| seeds_to_buy(sim, plot));
    let lacks = lacks.unwrap_or_default();
    if !lacks.is_empty() {
        let copper = lacks.iter().map(|l| l.price).sum();
        let can = |l: &Lack| shuyi::core::TurnRules::check(sim, &l.buy).is_ok();
        let enabled = copper <= world.coins.0 && lacks.iter().all(can);
        // It waits for it, or could go on without.
        let lit = enabled && trouble.is_some();
        seed = Some(copper);
        let missing = lacks.iter().map(|l| {
            let words = [("n", &l.units as _), ("item", &b.item(l.item) as _)];
            ctx.text_with("farm.seed_of", &words)
        });
        let missing: Vec<String> = missing.collect();
        let words = [("seed", &missing.join(", ") as _)];
        trouble = Some(ctx.text_with("farm.seed_missing", &words));
        let all: u32 = lacks.iter().map(|l| l.units).sum();
        let words = [("n", &all as _), ("crops", &lacks.len() as _)];
        trouble_short = Some(ctx.text_with("farm.seed_missing_all", &words));
        of_step = lacks.iter().map(|l| l.item).zip(missing).collect();
        // First: it is what the plot waits for.
        buttons.insert(0, (item::BUY, b.button("farm.buy", enabled, lit)));
        asks.extend(lacks.into_iter().map(|l| (item::BUY, l.buy)));
    }
    let next = farm::to_sow(content, world, plot).filter(|_| !plot.garden);
    // Another goes in the place of the one planned.
    let planned = plot.plan.filter(|_| next != plot.plan);
    let next = next.filter(|_| grows.is_some() || planned.is_some());
    let (mut steps, auto) = steps(b, (at, plot), step, asks);
    mark_short(b, plot, &mut steps, &of_step);
    let before = plot.grows.map(|g| g.crop).or(plot.last);
    let follows = |crop| rotation::order(content, before, crop) == Order::Next;
    PlotDetail {
        about: if crop.is_some() {
            format!("{number} · {status}")
        } else {
            status
        },
        name: crop.map_or(number, |crop| b.name(crop)),
        book: crop.map(Entry::Crop),
        picture: b.picture(plot),
        growth: grows.map(|g| farm::growth(g, world.now)),
        facts,
        next: next.map(|crop| {
            let name = b.name(crop);
            let words = match planned.map(|planned| b.name(planned)) {
                Some(planned) => {
                    let words = [("crop", &name as _), ("planned", &planned as _)];
                    ctx.text_with("farm.next_for", &words)
                }
                None if follows(crop) => {
                    let words = [("crop", &name as _), ("n", &b.turned() as _)];
                    ctx.text_with("farm.next_more", &words)
                }
                None => ctx.text_with("farm.next", &[("crop", &name)]),
            };
            (b.icon(crop), words)
        }),
        steps,
        together: {
            let all = farm::plots(content, world);
            let own = all.iter().filter(|p| rotation::shares(p, plot));
            own.count() > 1
        },
        auto,
        trouble,
        trouble_short,
        seed,
        lack,
        needs: Vec::new(),
        buttons,
    }
}

/// `steps` without their order: a rotation is the same wherever it stands.
fn sorted(mut steps: Vec<CropId>) -> Vec<CropId> {
    steps.sort_unstable();
    steps
}

/// Whether some other plot could be sown as `plot`, at `at`, is and isn't to be.
fn elsewhere(b: &Build<'_>, at: u8, plot: &Plot) -> bool {
    let own_steps = (plot.auto, sorted(plot.steps()));
    let plots = farm::plots(b.content(), &b.sim.world);
    let others = (0u8..).zip(plots.iter()).filter(|(n, _)| *n != at);
    let mut own = others.map(|(_, p)| p).filter(|p| p.garden == plot.garden);
    let now = b.sim.world.now;
    own.any(|p| {
        // A rotation given to all goes on at one step in all.
        let behind = rotation::shares(p, plot) && !rotation::in_step(p, plot, now);
        let other = (p.auto, sorted(p.steps())) != own_steps;
        behind || other && !(plot.garden && p.grows.is_some())
    })
}

/// Seed that lacks, and its purchase.
struct Lack {
    /// What is sown.
    item: ItemId,
    /// How many units.
    units: u32,
    /// What they cost, in copper.
    price: u64,
    /// Buys them.
    buy: Command,
}

/// The seed that lacks for all `plot` is sown with this season, and for every
/// field that shares a rotation made by hand; none where no shop sells it. With
/// too few coins for all of that, only what they are sown with next.
fn seeds_to_buy(sim: &Sim, plot: &Plot) -> Vec<Lack> {
    let (content, world) = (&*sim.content, &sim.world);
    if plot.rotates() && !plot.auto {
        let of = |due| {
            let short = rotation::short(content, world, plot, due).into_iter();
            let short = short.map(|(crop, n)| (crop, u32::try_from(n).unwrap_or(u32::MAX)));
            short.filter_map(|(crop, n)| offer_of(sim, crop, n))
        };
        let all: Vec<Lack> = of(false).collect();
        let can = all.iter().map(|l| l.price).sum::<u64>() <= world.coins.0;
        let due: Vec<Lack> = of(true).filter(|_| !can).collect();
        return if due.is_empty() { all } else { due };
    }
    if !plot.rotates() {
        let empty = plot.plan.filter(|_| plot.grows.is_none());
        return empty
            .and_then(|crop| seed_to_buy(sim, crop, false))
            .into_iter()
            .collect();
    }
    let mut all: Vec<CropId> = Vec::new();
    for step in plot.steps() {
        let crop = rotation::stands_for(content, world, plot, step);
        let grows = plot.grows.is_some_and(|g| g.crop == crop);
        if !grows && plot.kept(crop).is_none() && !all.contains(&crop) {
            all.push(crop);
        }
    }
    all.into_iter()
        .filter_map(|crop| seed_to_buy(sim, crop, true))
        .collect()
}

/// The purchase of the seed that lacks for every empty plot to be sown with
/// `crop`, for one at least if `later`, and its price; none when nothing lacks
/// or no shop sells it.
fn seed_to_buy(sim: &Sim, crop: CropId, later: bool) -> Option<Lack> {
    let (content, world) = (&*sim.content, &sim.world);
    let def = content.crops.get(crop);
    let plots = farm::plots(content, world);
    let own = |plot: &&Plot| {
        let next = plot.plan.map(|plan| {
            if plot.rotates() {
                rotation::stands_for(content, world, plot, plan)
            } else {
                plan
            }
        });
        plot.garden == def.garden && next == Some(crop)
    };
    let mut waits = 0u32;
    let mut nursery = world.farm.nursery.iter().filter(|p| p.crop == crop).count();
    for plot in plots.iter().filter(own).filter(|p| p.grows.is_none()) {
        let kept = plot.kept(crop).is_some();
        if plot.garden && nursery > 0 {
            nursery -= 1;
        } else if !kept {
            waits += def.seed;
        }
    }
    if later {
        waits = waits.max(def.seed);
    }
    // What a sowing takes is of one stack: the largest plain one counts.
    let plain = world.bank.stacks_of(def.plant);
    let plain = plain.filter(|(key, s)| key.is_plain() && !s.locked);
    let held = plain.map(|(_, s)| s.count).max().unwrap_or(0);
    let lacks = waits.saturating_sub(u32::try_from(held).unwrap_or(u32::MAX));
    (lacks > 0).then(|| offer_of(sim, crop, lacks))?
}

/// Where `units` of the seed of `crop` are bought, if a shop sells it.
fn offer_of(sim: &Sim, crop: CropId, units: u32) -> Option<Lack> {
    use rules::content::kinds::shop::Give;
    let (content, world) = (&*sim.content, &sim.world);
    let item = content.crops.get(crop).plant;
    content.shops.iter().find_map(|(shop, s)| {
        let mut offers = (0u16..).zip(&s.offers);
        let sells = |o: &rules::content::kinds::shop::Offer| {
            matches!(o.give, Give::Item { item: sold, .. } if sold == item)
                && sim.first_unmet(&o.requires).is_none()
        };
        let (offer, row) = offers.find(|(_, o)| sells(o))?;
        let bought = world.shops.count(shop, offer);
        // The seed may come so many at a time.
        let count = units.div_ceil(row.pack.max(1));
        Some(Lack {
            item,
            units,
            price: total_price(row, bought, count).0,
            buy: Command::Shop(ShopCmd::Buy { shop, offer, count }),
        })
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
    let needs = more.inputs.iter().map(|input| {
        let (want, need, held) = asked(b, input);
        need::counted(sim, want, (held, need.into()), text, fmt)
    });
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
        picture: Picture {
            garden,
            season: b.season().id().to_owned(),
            ..Picture::default()
        },
        facts,
        needs: needs.collect(),
        lack: can
            .as_ref()
            .err()
            .and_then(|why| need::lack(sim, why, text)),
        trouble: can.as_ref().err().map(|why| match why {
            Refusal::NotEnoughCoins { .. } => text.get("shop.need"),
            why => refusal_text(sim, why, text),
        }),
        buttons: vec![(item::CLEAR, b.button(key, can.is_ok(), true))],
        ..PlotDetail::default()
    }
}

/// What `input` wants, how many it takes and how many are held.
fn asked(b: &Build<'_>, input: &Input) -> (Want, u32, u64) {
    let want = Want::of_input(input, Taker::Plot);
    match *input {
        Input::Item { item, count, .. } => (want, count, free(&b.sim.world.bank, item)),
        Input::Tag { count, .. } => (want, count, want.held(b.sim, Pick::Best)),
    }
}

/// How many plain units of `item` work may take: none of a locked stack.
fn free(bank: &Bank, item: ItemId) -> u64 {
    let stacks = bank.stacks_of(item);
    let free = stacks.filter(|(key, s)| key.is_plain() && !s.locked);
    free.map(|(_, s)| s.count).sum()
}

/// The seed of `crop` for `plot`, and where it is had.
fn seed_need(b: &Build<'_>, plot: &Plot, crop: CropId) -> NeedView {
    let short = farm::seed(b.content(), &b.sim.world, plot, crop).is_none();
    let plant = b.crop(crop).plant;
    need::plain(b.sim, Want::Item(plant), short, b.text)
}

/// The crops that can grow in `plot`, the `n`th of its kind, for `step` of what
/// it is sown with in turn.
// check-text: not a data name, text keys and the view's words
fn crops(b: &Build<'_>, plot: &Plot, (n, step): (usize, usize)) -> ChooseView {
    let (sim, text, fmt) = (b.sim, b.text, b.fmt);
    let (content, world) = (b.content(), &sim.world);
    let ctx = text.ctx();
    let mut rows: Vec<(CropId, &CropDef)> = content
        .crops
        .iter()
        .filter(|(_, c)| c.garden == plot.garden)
        .collect();
    rows.sort_by_key(|(id, c)| (c.level, *id));
    // What comes before the step: what grows or grew here for the first of one.
    let all = plot.steps();
    let before = match step.checked_sub(1) {
        Some(before) => all.get(before).copied(),
        None => all.last().copied().filter(|_| all.len() > 1),
    };
    let last = before.or(plot.grows.map(|g| g.crop)).or(plot.last);
    let ground = Plot { last, ..*plot };
    let limit = b.limit(plot.garden);
    let next = last.and_then(|last| rotation::after(content, last));
    let next = next.filter(|_| !plot.garden);
    let row = |(id, c): (CropId, &CropDef)| {
        let locked = farm::grown(content, world, id).err();
        let held = free(&world.bank, c.plant);
        let grow = farm::grows_for(content, world, id);
        let soil = rotation::soil_after(content, &ground, id, limit);
        let moved = i64::from(soil.0) - i64::from(plot.soil.0);
        CropRow {
            id: id.0,
            crop: c.id.clone(),
            icon: b.icon(id).with_book(Some(Entry::Crop(id))),
            name: b.name(id),
            grows: fmt.duration_steps(grow.0),
            held: fmt.count(i64::try_from(held).unwrap_or(i64::MAX)),
            enough: farm::seed(content, world, plot, id).is_some(),
            seed: locked.is_none().then(|| seed_need(b, plot, id)),
            dishes: match dishes(content, c.item) {
                0 => String::new(),
                n => n.to_string(),
            },
            family: if plot.garden {
                String::new()
            } else {
                b.family(id)
            },
            seasons: Season::ALL.map(|s| c.seasons.contains(&s)),
            in_season: farm::in_season(content, world, id),
            soil: (!plot.garden).then(|| {
                // A hundredth of a point at least.
                if moved.unsigned_abs() < 100 {
                    return ("0".to_owned(), None);
                }
                let by = fmt.ql(u32::try_from(moved.unsigned_abs()).unwrap_or(0));
                let sign = if moved > 0 { '+' } else { '-' };
                (format!("{sign}{by}"), Some(moved > 0))
            }),
            locked: locked.map(|why| refusal_text(sim, &why, text)),
            picked: all.get(step) == Some(&id),
        }
    };
    let plot_name = b.number(plot.garden, n, true);
    let key = if plot.garden {
        "farm.plant_in"
    } else {
        "farm.sow_in"
    };
    let wheel = content.tuning.farm.wheel.iter().enumerate();
    let wheel = wheel.filter(|_| !plot.garden);
    let wheel = wheel.map(|(at, f)| (text.get(&format!("family.{}", f.id)), next == Some(at)));
    let wheel: Vec<(String, bool)> = wheel.collect();
    let best = wheel.iter().find(|(_, next)| *next).map(|(name, _)| name);
    let tip = match best {
        _ if plot.garden => String::new(),
        Some(name) => {
            let words = [("family", &name as _), ("n", &b.turned() as _)];
            ctx.text_with("farm.best_next", &words)
        }
        None => ctx.text_with("farm.best_order", &[("n", &b.turned())]),
    };
    ChooseView {
        title: ctx.text_with(key, &[("plot", &plot_name)]),
        wheel,
        tip,
        season: Season::ALL
            .iter()
            .position(|s| *s == b.season())
            .and_then(|at| u8::try_from(at).ok())
            .unwrap_or(0),
        step: u8::try_from(step).unwrap_or(0),
        heads: [
            text.get("farm.head_grows"),
            text.get("farm.head_held"),
            text.get("farm.head_dishes"),
            text.get("farm.head_seasons"),
            if plot.garden {
                String::new()
            } else {
                text.get("farm.head_soil")
            },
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
    let compost_tag = content.tuning.farm.compost.map(|(tag, _)| tag);
    let compost_want = compost_tag.map(|tag| Want::Tag(tag, Taker::Compost));
    let held = compost_want.map_or(0, |want| want.held(sim, Pick::Best));
    let compost_need = compost_want.map(|want| {
        let need = need::plain(sim, want, held == 0, text);
        need.leads().then_some(need)
    });
    let held = fmt.count(i64::try_from(held).unwrap_or(i64::MAX));
    let key = match (runs.is_some(), garden) {
        (true, _) => "pages.stop",
        (false, false) => "action.work_fields",
        (false, true) => "action.work_garden",
    };
    let goes = action.is_some_and(|a| can(a, Until::Forever));
    FarmFoot {
        then: None,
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
        compost_need: compost_need.flatten(),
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
            let (plot, crop) = (tile.plot, Some(CropId(row.id)));
            let step = choose.step;
            Intent::Run(Command::Farm(if view.garden {
                FarmCmd::Plan { plot, crop }
            } else {
                FarmCmd::Step { plot, step, crop }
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
            open(ui, 0);
        }
        return intents;
    }
    if view.step_at(hit.item).is_some() {
        let step = u8::try_from(hit.item - item::STEP).unwrap_or(0);
        if view.choose.as_ref().is_some_and(|c| c.step == step) {
            close(ui);
        } else {
            open(ui, step);
        }
        return intents;
    }
    let pressed = buttons(view)
        .filter(|(_, b)| b.enabled)
        .any(|(item, _)| item == hit.item);
    let asks = view.asks.iter().filter(|(item, _)| *item == hit.item);
    for (_, command) in asks.filter(|_| pressed) {
        if [item::LEAVE, item::AUTO].contains(&hit.item) {
            close(ui);
        }
        let sure = view.sure.clone().filter(|_| hit.item == item::DIG);
        intents.push(match sure {
            Some([title, question, yes, no]) => {
                Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
                    title,
                    question,
                    facts: Vec::new(),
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
    let auto = view.detail.auto.iter().map(|b| (item::AUTO, b));
    own.map(|(item, b)| (*item, b)).chain(auto).chain([
        (item::ROUND, &foot.round),
        (item::WORK, &foot.work),
        (item::COMPOST, &foot.compost),
    ])
}

/// Shows the list of crops, for `step` of the rotation.
fn open(ui: &mut UiState, step: u8) {
    ui.farm.choosing = true;
    ui.farm.step = step;
    ui.scrolls.remove(&ui.page);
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
        item::BUY if view.detail.together => "hint.farm_buy_all",
        item::BUY => "hint.farm_buy",
        item::CLEAR => "hint.farm_clear",
        item::LEAVE => "hint.farm_leave",
        item::COMPOST => "hint.farm_compost",
        item::AUTO if matches!(view.detail.auto, Some(ButtonView { enabled: false, .. })) => {
            "hint.farm_auto_on"
        }
        item::AUTO => "hint.farm_auto",
        _ => return None,
    })
}
