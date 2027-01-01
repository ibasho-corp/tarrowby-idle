//! What holds on every page of the game, new ones and new content included
//! (tickets 0615 to 0619): whatever is needed leads to where it is had, that
//! is the place a player would name, nothing asks before what costs and loses
//! nothing, and no text says what the heading over it says.
//!
//! The pages are walked, not listed: each state the gallery's cheats make,
//! each page of the menu, each tab, each recipe, and what a click on each
//! thing there shows.
//!
//! `cargo test -p tarrowby-idle --test links sources -- --nocapture` prints
//! where every item is had, for a new game, one half way and one at level 100.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows the table of sources and what was walked"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use game::Data;
use game::pages::need::{self, Gear, Want};
use game::pages::source::source;
use game::pages::{self, homestead, kitchen, ranch};
use game::session::Session;
use game::shell::intent::{Intent, ModalOpen, PageRef, page_pointer, page_view};
use game::shell::layout::Head;
use game::shell::state::UiState;
use game::shell::toasts::Toasts;
use game::shell::{Shell, asks, cheats, guide};
use game::skin::measure::Measure;
use game::skin::{self, Look, widget};
use game::text::Text;
use game::view::sidebar::{Standing, listed, standing};
use game::view::{HoverRef, PageView, ShellView};
use rules::allow::Taker;
use rules::combat::{REFUSED_NO_WEAPON, STOPPED_NO_WEAPON};
use rules::content::givers::{Giver, ONE};
use rules::content::kinds::action::{ActionKind, Req};
use rules::content::kinds::page::PageLayout;
use rules::event::{Event, StopReason};
use rules::farm::FarmEvent;
use rules::hunt::uniques::Here;
use rules::medicine::MedicineEvent;
use rules::refusal::Refusal;
use rules::shop::ShopCmd;
use rules::units::Coins;
use rules::{Command, Content, ItemId, Pts, Ql, Sim};
use serde_json::Value;
use shuyi::prelude::{Cell, Ctx, GlyphBuffer, Rect};
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;

/// The game, with nothing under way.
fn game() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// A world whose every skill is at `level`.
fn at(content: &Arc<Content>, level: u32) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    for skill in &mut sim.world.skills {
        *skill = (*skill).max(Pts::points(level));
    }
    sim
}

/// The same with `n` of everything that stacks, and one of the rest.
fn stocked(content: &Arc<Content>, level: u32, n: u32) -> Sim {
    let mut sim = at(content, level);
    sim.world.coins = Coins(100_000_000);
    sim.world.bank.slots = 10_000;
    for (item, def) in content.items.iter() {
        let n = if def.stack { n } else { 1 };
        sim.world.grant(content, item, n, Ql(30 * Ql::SCALE));
    }
    sim
}

/// The cheats that show no page another doesn't: time that passes, luck to come,
/// what only fights read, and a list of made-up recipes.
const SAME: [&str; 13] = [
    cheats::AWAY_1H,
    cheats::AWAY_3D,
    cheats::LONG_LIST,
    cheats::LUCKY,
    cheats::LUCKY_MASTERWORK,
    cheats::LUCKY_FABLED,
    cheats::PET_SOON,
    cheats::PETS_SOME,
    cheats::RESTED,
    cheats::SKILL_50,
    cheats::KING,
    cheats::ROADS_ALL,
    cheats::HOARD,
];

/// The cheats whose world is looked at with an empty bank too.
const EMPTIED: [&str; 7] = [
    cheats::HOMESTEAD,
    cheats::RANCH,
    cheats::FARM,
    cheats::CLOTH,
    cheats::GROVE,
    cheats::ROADS_HALF,
    cheats::HUNTER,
];

/// The states every page is looked at in, each by its name.
fn worlds(content: &Arc<Content>) -> Vec<(String, Sim)> {
    let mut all = vec![
        ("new".to_owned(), at(content, 1)),
        ("level 30".to_owned(), at(content, 30)),
        ("level 100".to_owned(), at(content, 100)),
        ("a few of each".to_owned(), stocked(content, 40, 1)),
        ("much of each".to_owned(), stocked(content, 100, 5_000)),
    ];
    for id in cheats::ALL {
        if SAME.contains(&id) {
            continue;
        }
        let mut session = Session::new_game(content.clone(), 1);
        cheats::run(&mut session, id);
        // The same with everything used up: pens with no hay, fires with no fuel.
        if EMPTIED.contains(&id) {
            let mut bare = session.sim.clone();
            bare.world.bank.stacks.clear();
            all.push((format!("{id}, used up"), bare));
        }
        all.push((id.to_owned(), session.sim));
    }
    // A save of one's own, for a look at it: its path.
    if let Ok(path) = std::env::var("TARROWBY_SAVE") {
        let save = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let loaded = Session::load(content.clone(), &save, None);
        let (session, _) = loaded.unwrap_or_else(|e| panic!("{path}: {e:?}"));
        all.insert(0, ("the save".to_owned(), session.sim));
    }
    all
}

/// The pages of `sim`'s menu.
fn menu(sim: &Sim) -> Vec<PageRef> {
    let own = sim.content.pages.iter();
    let own = own.filter(|(_, page)| listed(sim, page));
    let own = own.map(|(_, page)| PageRef::Page(page.id.clone()));
    let fixed = PageRef::FIXED.into_iter();
    let fixed = fixed.filter(|page| standing(sim, page) != Standing::Empty);
    own.chain(fixed).collect()
}

/// A page as the player sees it: its view, and what a click reaches on it.
struct Seen {
    /// The id of the page.
    on: String,
    page: PageView,
    hits: Vec<Hit>,
}

/// Paints the page `ui` shows of `sim`'s world.
fn see(ctx: &Ctx<Data>, sim: &Sim, ui: &UiState) -> Seen {
    let text = Text::over(ctx, &sim.content.text);
    let page = page_view(&ui.page, &text, sim, ui);
    let layout = Shell::layout(ctx, Head::of(&page));
    let look = Look::of(ctx);
    let measure = Measure::new(look.letters(), layout.page.cell);
    let scroll = skin::glyph::scroll::window(&page, ui.scroll(), &layout, measure);
    let view = ShellView {
        page,
        scroll,
        ..ShellView::default()
    };
    let ground = look.ink(skin::Ink::Ground);
    let skin = skin::of(&ctx.game);
    let inside = layout.page.px();
    let within = |hit: &&Hit| {
        let (x, y) = (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2);
        inside.contains(x, y)
    };
    // Scrolled from its top to its end: all of a list is seen.
    let mut hits: Vec<Hit> = Vec::new();
    let mut view = view;
    loop {
        let mut buf = GlyphBuffer::with_spec(ctx.console, Cell::new(' ', ground, ground));
        skin::glyph::shell::paint(skin.as_ref(), &view, &layout, &look, &mut buf);
        for hit in buf.hits().iter().filter(within) {
            let same = |h: &Hit| (h.widget, h.item) == (hit.widget, hit.item);
            if !hits.iter().any(same) {
                hits.push(*hit);
            }
        }
        let scroll = &mut view.scroll;
        if scroll.first >= scroll.last_first() {
            break;
        }
        scroll.first = (scroll.first + scroll.shown.max(1)).min(scroll.last_first());
    }
    Seen {
        on: ui.page.id().to_owned(),
        hits,
        page: view.page,
    }
}

/// A click on `hit`.
fn click(hit: Hit) -> PointerInput {
    let mut pointer = PointerInput::at(hit.rect.x + 1, hit.rect.y + 1);
    pointer.over = Some(hit);
    pointer.clicked = Some(hit);
    pointer.released = true;
    pointer
}

/// Every look at a page of `sim`'s world: each page, each tab, and what each
/// click there shows, two deep. Tells `tell` of each, with where it is.
fn walk(ctx: &Ctx<Data>, (name, sim): (&str, &Sim), mut tell: impl FnMut(&str, &UiState, &Seen)) {
    /// The most looks at one tab.
    const MOST: usize = 16;
    for page in menu(sim) {
        for tab in 0..12 {
            let mut ui = UiState::on(page.clone());
            ui.tabs.insert(page.clone(), tab);
            let first = see(ctx, sim, &ui);
            let named = match &first.page {
                PageView::Shop(view) => view.tabs.len(),
                PageView::Kitchen(view) => view.tabs.len(),
                PageView::Workbench(view) if view.to_find.is_some() => view.tabs.len(),
                view => view.tabs().len(),
            };
            if usize::from(tab) >= named.max(1) {
                break;
            }
            let at = format!("{name}: {}, tab {tab}", page.id());
            let mut seen = vec![ui.clone()];
            let mut next = vec![(ui, 0)];
            while let Some((ui, deep)) = next.pop() {
                let look = see(ctx, sim, &ui);
                tell(&at, &ui, &look);
                if deep == 2 {
                    continue;
                }
                for &hit in &look.hits {
                    if hit.widget == widget::TAB || seen.len() >= MOST {
                        continue;
                    }
                    let mut to = ui.clone();
                    page_pointer(&look.page, &mut to, &click(hit));
                    to.hover = None;
                    if !seen.contains(&to) {
                        seen.push(to.clone());
                        next.push((to, deep + 1));
                    }
                }
            }
        }
    }
}

/// Every recipe of `sim`'s workbenches, picked.
fn recipes(ctx: &Ctx<Data>, sim: &Sim, mut tell: impl FnMut(&str, &UiState, &Seen)) {
    for (_, page) in sim.content.pages.iter() {
        if !listed(sim, page) {
            continue;
        }
        for (tab, (_, actions)) in (0u8..).zip(pages::tabs(sim, page)) {
            for action in actions {
                let id = &sim.content.actions.get(action).id;
                let place = pages::Place {
                    page: page.id.clone(),
                    tab,
                    action: id.clone(),
                };
                let mut ui = UiState::on(PageRef::Bank);
                guide::go_to(&mut ui, sim, &place);
                let look = see(ctx, sim, &ui);
                tell(&format!("{}: {id}", page.id), &ui, &look);
            }
        }
    }
}

/// Every object and every text of `view`, with the path to it.
fn each<'v>(view: &'v Value, path: &str, tell: &mut impl FnMut(&str, &'v Value)) {
    tell(path, view);
    match view {
        Value::Object(all) => {
            for (key, value) in all {
                each(value, &format!("{path}/{key}"), tell);
            }
        }
        Value::Array(all) => {
            for value in all {
                each(value, &format!("{path}/*"), tell);
            }
        }
        _ => {}
    }
}

/// Every want of `content`: its id, and its hit's item.
fn wants(content: &Content) -> BTreeMap<String, Want> {
    let ids = |n: usize| 0..u16::try_from(n).unwrap_or(u16::MAX);
    let items = content.items.iter().map(|(id, _)| Want::Item(id));
    let tags = content.items_with_tag.keys();
    let tags = tags.map(|&tag| Want::Tag(tag, Taker::Any));
    let tools = content.items.iter();
    let tools = tools.filter_map(|(_, def)| Some(Want::Tool(def.tool.as_ref()?.kind)));
    let stations = content.projects.iter().map(|(id, _)| Want::Station(id));
    let skills = content.skills.iter().map(|(id, _)| Want::Skill(id));
    let cures = ids(3).filter_map(|n| Want::from_hit((5 << 16) + u32::from(n)));
    let all = items.chain(tags).chain(tools).chain(stations);
    let all = all.chain(skills).chain(cures);
    let fires = content.projects.iter().map(|(id, _)| id);
    let fires = fires.filter(|&p| rules::fires::needs(content, p));
    let all = all.chain(fires.map(Want::Fuel));
    let better = [Gear::Armor, Gear::Weapon, Gear::Shield].map(Want::Better);
    let all = all.chain([Want::Food, Want::Weapon]).chain(better);
    all.map(|want| (want.id(content), want)).collect()
}

/// What says that something lacks, in words, and what that is.
fn lacks(sim: &Sim, text: &Text<'_>) -> BTreeMap<String, Want> {
    let content = &sim.content;
    let mut out = BTreeMap::new();
    for want in wants(content).into_values() {
        let why = match want {
            Want::Item(item) => Refusal::NoInputs(item),
            Want::Tag(tag, _) => Refusal::NoneOf(tag),
            Want::Tool(kind) => Refusal::NoTool(kind),
            Want::Station(p) => Refusal::NoStation(p),
            Want::Weapon => Refusal::Rule(REFUSED_NO_WEAPON),
            Want::Skill(_)
            | Want::Cure(_)
            | Want::Food
            | Want::Better(_)
            | Want::Thing(_)
            | Want::Bundle(_)
            | Want::Kit(_)
            | Want::Pick(..)
            | Want::OneOf(_)
            | Want::Fuel(_) => {
                continue;
            }
        };
        out.insert(pages::refusal_text(sim, &why, text), want);
    }
    if let Some(log) = rules::fires::basic(content) {
        let (why, want) = (Refusal::NoFuel(log, None), Want::Tag(log, Taker::Any));
        out.insert(pages::refusal_text(sim, &why, text), want);
    }
    // Each level something of the game asks for.
    for level in 1..=100 {
        for (skill, _) in content.skills.iter() {
            let why = Refusal::Locked(Req::Skill(skill, Pts::points(level)));
            out.insert(pages::refusal_text(sim, &why, text), Want::Skill(skill));
        }
    }
    out
}

/// Where a text says what lacks without a link of its own, and why it may.
const TOLD: [(&str, &str); 7] = [
    // A click on the row shows the thing, and its sheet leads on.
    ("Workbench/recipes/*/note", "a row of the list"),
    ("Loads/rows/*/note", "a row of the list"),
    ("Homestead/trays/*/note", "a row of the list"),
    ("Plots/tiles/*/status", "a tile of the grid"),
    // The page is shut: its ways are buttons that lead there.
    (
        "Closed/works/*/needs",
        "what waits on a page with a padlock",
    ),
    // The same button's line, whose link is the vessel itself.
    ("Kitchen/vessels/*/note", "beside its own link"),
    ("Kitchen/vessels/*/why", "beside its own link"),
];

/// Whether `words` count what is held of what is needed (`2 of 24`).
fn counts(words: &str) -> bool {
    let number = |w: &str| {
        let digits = w.trim_end_matches(['K', 'M', 'B', 'T']);
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    matches!(words.split(' ').collect::<Vec<_>>()[..], [a, "of", b] if number(a) && number(b))
}

/// Whether `words` say that there is none of something: a page may say so in
/// words of its own, but beside a way to some.
fn none_left(words: &str) -> bool {
    const SAYS: [&str; 6] = [
        "You have no ",
        "You have none",
        "None left",
        "No seed",
        "Only 0 ",
        "You have 0",
    ];
    let none = words.starts_with("No ") && words.contains(" left");
    none || SAYS.iter().any(|start| words.starts_with(start)) || words.ends_with(": 0")
}

/// What says so of nothing to get, and why.
const NONE_OF: [(&str, &str); 9] = [
    (
        "Pens/sheet/buttons/*/hint",
        "a button's hint: the line over the pens has the link",
    ),
    ("Loads/rows/*/note", "a row of the list"),
    ("Combat/kills", "a count of what was done"),
    ("Sheet/next_title", "a count of skills"),
    ("Gear/none", "what is worn is for the player to choose"),
    ("Plots/tiles/*/status", "a tile of the grid"),
    ("Pens/sheet/lines/*", "an animal is no material"),
    ("Bag/wounds", "the wounds"),
    ("Workbench/recipes/*/note", "a row of the list"),
];

/// Whether the part of `view` that has the text at `path` shows a need too, or
/// has a link of its own (`go`: the kitchen's, to another of a kind than those in
/// the pot).
fn beside_need(view: &Value, path: &str) -> bool {
    let Some((parent, _)) = path.rsplit_once('/') else {
        return false;
    };
    let mut found = false;
    each(view, "", &mut |at, value| {
        if at == parent && !found {
            found = value.get("go").is_some_and(|go| !go.is_null());
            each(value, "", &mut |_, inner| {
                found |= inner.get("want").is_some();
            });
        }
    });
    found
}

/// The counts that are of nothing to get.
const COUNTS: [&str; 6] = [
    "Treasure/trail/steps/*/count",
    "Pens/homes/*/count",
    "Workbench/detail/project/title",
    "Workbench/detail/project/parts/*/text",
    "Homestead/detail/next/words",
    "Gear/sums/*/value",
];

/// Whether `path` ends as one of `all` does.
fn ends(path: &str, mut all: impl Iterator<Item = &'static str>) -> bool {
    all.any(|end| path.ends_with(end))
}

/// What is wrong with the needs of `look`.
fn wrong(
    sim: &Sim,
    look: &Seen,
    (wants, lacks): (&BTreeMap<String, Want>, &BTreeMap<String, Want>),
) -> Vec<String> {
    let on = look.on.as_str();
    let view = serde_json::to_value(&look.page).unwrap_or_else(|e| panic!("{e}"));
    let mut out = Vec::new();
    let mut shown = BTreeSet::new();
    let mut texts = Vec::new();
    each(&view, "", &mut |path, value| {
        if let Some(want) = value.get("want").and_then(Value::as_str) {
            shown.insert(want.to_owned());
            // A name the texts lack shows as its key.
            let name = value["name"].as_str().unwrap_or_default();
            if name.is_empty() || name == want {
                out.push(format!("{want} has no name"));
            }
            if value["source"].is_null() && !NO_SOURCE.contains(&want) {
                out.push(format!("{want} has no way to its source ({path})"));
            }
        }
        if let Some(words) = value.as_str() {
            texts.push((path.to_owned(), words));
        }
    });
    // Any of a kind has a hit for each that takes it.
    let hits = look.hits.iter().filter(|hit| hit.widget == widget::NEED);
    let hits: BTreeSet<String> = hits
        .filter_map(|hit| Some(Want::from_hit(hit.item)?.id(&sim.content)))
        .collect();
    for want in &shown {
        let Some(it) = wants.get(want) else {
            out.push(format!("{want} is nothing that can be wanted"));
            continue;
        };
        let leads = need::go(sim, it.hit()).is_some();
        if leads && !hits.contains(want) {
            out.push(format!(
                "{want} is told of, but a click on it leads nowhere"
            ));
        }
    }
    for (path, words) in texts {
        let told = TOLD.iter().map(|(end, _)| *end);
        if let Some(want) = lacks.get(words).filter(|_| !ends(&path, told)) {
            let id = want.id(&sim.content);
            let leads = want.source(sim).is_some_and(|place| {
                // A level this page's own work raises is beside that work.
                !matches!(want, Want::Skill(_)) || place.page != on
            });
            if leads && !shown.contains(&id) {
                out.push(format!("\"{words}\" has no link to {id} ({path})"));
            }
        }
        let known = NONE_OF.iter().map(|(end, _)| *end);
        if none_left(words) && !ends(&path, known) && !beside_need(&view, &path) {
            out.push(format!("\"{words}\" has no way to some ({path})"));
        }
        if counts(words) && !ends(&path, COUNTS.into_iter()) {
            let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
            let of_need = view_at(&view, &path, words);
            if !of_need {
                out.push(format!(
                    "\"{words}\" counts something with no link ({parent})"
                ));
            }
        }
    }
    out
}

/// Whether the text `words` at `path` of `view` is a need's own.
fn view_at(view: &Value, path: &str, words: &str) -> bool {
    let Some((parent, key)) = path.rsplit_once('/') else {
        return false;
    };
    let mut own = false;
    each(view, "", &mut |at, value| {
        let same = at == parent && value.get(key).and_then(Value::as_str) == Some(words);
        own |= same && value.get("want").is_some();
    });
    own
}

/// What nothing in the game gives, and why it is still there.
const NO_SOURCE: [&str; 1] = [
    // An old thing some saves have. Nothing asks for it.
    "item.whetstone",
];

#[test]
fn whatever_is_needed_leads_to_where_it_is_had() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let wants = wants(&content);
    let mut bad: BTreeMap<String, String> = BTreeMap::new();
    let (mut looks, mut needs) = (0usize, 0usize);
    let mut check = |sim: &Sim, lacks: &BTreeMap<String, Want>, at: &str, look: &Seen| {
        looks += 1;
        needs += look
            .hits
            .iter()
            .filter(|h| h.widget == widget::NEED)
            .count();
        for why in wrong(sim, look, (&wants, lacks)) {
            bad.entry(why).or_insert_with(|| at.to_owned());
        }
    };
    for (n, (name, sim)) in worlds(&content).into_iter().enumerate() {
        let text = Text::over(&ctx, &content.text);
        let lacks = lacks(&sim, &text);
        walk(&ctx, (&name, &sim), |at, _, look| {
            check(&sim, &lacks, at, look);
        });
        // The first few are the bare and the full worlds, or a save.
        if n < 5 {
            recipes(&ctx, &sim, |at, _, look| check(&sim, &lacks, at, look));
        }
    }
    println!("{looks} looks at the pages, {needs} links to what is needed");
    assert!(needs > 1_000, "{needs}");
    let bad: Vec<String> = bad.iter().map(|(why, at)| format!("{at}: {why}")).collect();
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_link_goes_to_a_page_that_has_the_thing() {
    let ctx = game();
    let content = ctx.game.own.clone();
    for sim in [1, 30, 100].map(|level| at(&content, level)) {
        for (id, want) in wants(&content) {
            let Some(Intent::Go(place)) = need::go(&sim, want.hit()) else {
                continue;
            };
            let mut ui = UiState::on(PageRef::Bank);
            guide::go_to(&mut ui, &sim, &place);
            assert_eq!(ui.page.id(), place.page, "{id}");
            assert_ne!(standing(&sim, &ui.page), Standing::Empty, "{id}");
            if standing(&sim, &ui.page) == Standing::Locked || place.action.is_empty() {
                continue;
            }
            let look = see(&ctx, &sim, &ui);
            // What it leads to is picked, or lit in the page's grid.
            let there = match &look.page {
                PageView::Workbench(view) => {
                    let detail = view.detail.as_ref();
                    detail.is_some_and(|d| d.action == place.action)
                }
                PageView::Cards(_) | PageView::Shop(_) => look.page.find(&place.action).is_some(),
                PageView::Homestead(view) => {
                    let mut trays = view.trays.iter();
                    trays.any(|tray| tray.selected && tray.id == place.action)
                }
                PageView::Combat(view) => {
                    let mut path = view.path.iter();
                    path.any(|spot| spot.shown && spot.id == place.action)
                }
                _ => true,
            };
            assert!(there, "{id}: {place:?}");
        }
    }
}

/// How `item` is had by work done for it that the menu has, with its actions.
fn own_work(sim: &Sim, item: ItemId) -> Vec<String> {
    let content = &sim.content;
    let all = content.givers.get(&item).into_iter().flatten();
    let own = all.filter_map(|gives| match gives.by {
        Giver::Work { action, own: true } if gives.milli >= ONE / 10 => {
            let def = content.actions.get(action);
            let place = pages::source::place_of_work(sim, action)?;
            let corpse = def.kind == ActionKind::Butcher && !rules::butchery::met(sim, action);
            (!corpse).then_some(place.action)
        }
        _ => None,
    });
    own.collect()
}

#[test]
fn sources_are_what_a_player_would_name() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let sims = [1, 40, 100].map(|level| at(&content, level));
    let mut bad = Vec::new();
    for (id, def) in content.items.iter() {
        let mut row = Vec::new();
        for (sim, level) in sims.iter().zip([1, 40, 100]) {
            let place = source(sim, &[id]);
            row.push(place.as_ref().map_or_else(
                || "nowhere".to_owned(),
                |p| format!("{}/{}/{}", p.page, p.tab, p.action),
            ));
            let Some(place) = place else {
                let known = NO_SOURCE.contains(&format!("item.{}", def.id).as_str());
                // Some of the work that gives a thing is in the private files.
                if !known && game::has_private_files() {
                    bad.push(format!("{} at {level}: nowhere", def.id));
                }
                continue;
            };
            // Work named is work done for it, wherever some is.
            let own = own_work(sim, id);
            let work = content.actions.find(&place.action);
            if let Some((action, _)) = work.filter(|_| !own.is_empty()) {
                let chance = content.givers[&id].iter().any(|gives| {
                    let by = matches!(gives.by, Giver::Work { action: a, .. } if a == action);
                    let own = matches!(gives.by, Giver::Work { own: true, .. });
                    by && (!own || gives.milli < ONE / 10)
                });
                if chance {
                    bad.push(format!(
                        "{} at {level}: {} turns it up by chance, {own:?} is for it",
                        def.id, place.action
                    ));
                }
            }
        }
        println!("{:28} {}", def.id, row.join(" | "));
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
    // Nothing asks for what nothing gives.
    for id in NO_SOURCE {
        let found = content.items.find(id.trim_start_matches("item."));
        if found.is_none() && !game::has_private_files() {
            continue;
        }
        let (item, _) = found.unwrap_or_else(|| panic!("{id}"));
        let mut actions = content.actions.iter();
        assert!(!actions.any(|(_, a)| a.uses_up(&content, item)), "{id}");
    }
    // The one that was wrong.
    if content.actions.find("mine_rock").is_some() {
        let (shard, _) = content.items.find("rock_shard").unwrap();
        for sim in &sims {
            let place = source(sim, &[shard]).unwrap();
            assert_eq!(
                (&*place.page, &*place.action),
                ("mining", "mine_rock"),
                "{place:?}"
            );
        }
    }
}

/// What patients pay in is had by healing: of those who can be treated, all are work done
/// for it, whatever they take (ticket 0770).
#[test]
fn what_patients_pay_in_leads_to_them() {
    let ctx = game();
    let content = ctx.game.own.clone();
    for id in [
        "carved_button",
        "wooden_comb",
        "pewter_mug",
        "silver_thimble",
    ] {
        let Some((item, _)) = content.items.find(id) else {
            assert!(!game::has_private_files(), "no {id}");
            return;
        };
        for level in [1, 40, 100] {
            let place = source(&at(&content, level), &[item]).unwrap();
            assert_eq!(place.page, "alchemy", "{id} at {level}: {place:?}");
            assert!(place.action.starts_with("see_"), "{place:?}");
        }
        let all = content.givers[&item].iter();
        let own = |gives: &&rules::content::givers::Gives| {
            matches!(gives.by, Giver::Work { own: true, .. })
        };
        assert_eq!(all.clone().filter(own).count(), all.count(), "{id}");
    }
}

/// A world whose every station holds a load begun a while ago.
fn burning(content: &Arc<Content>) -> Sim {
    use rules::projects::ProjectCmd;
    let mut sim = stocked(content, 100, 5_000);
    for (project, _) in content.projects.iter() {
        sim.world.projects.built.insert(project, Ql(50 * Ql::SCALE));
    }
    for (action, _) in content.actions.iter() {
        let load = ProjectCmd::Load { action, units: 1 };
        let _ = sim.apply_to(&Command::Project(load), &mut rules::event::Discard);
    }
    let time = Command::Advance { steps: 7_200 };
    let passed = sim.apply_to(&time, &mut rules::event::Discard);
    assert_eq!(passed, Ok(()));
    let loads = sim.world.projects.rooms.values();
    let loads = loads.flat_map(|r| r.loads.iter().flatten()).count();
    let burns = content.actions.iter();
    let burns = burns.filter(|(_, a)| a.kind == ActionKind::Burn).count();
    assert!(loads > 0 || burns == 0);
    sim
}

#[test]
fn what_costs_and_loses_nothing_is_done_at_once() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut worlds = worlds(&content);
    // A meal and a draught at work, which another would take the place of.
    let mut fed = stocked(&content, 100, 50);
    let mut foods = content.items.iter().filter(|(_, d)| d.food.is_some());
    if let Some((food, _)) = foods.next() {
        let food = rules::state::StackKey::common(food);
        let eat = Command::Body(rules::body::BodyCmd::Eat { food });
        fed.apply_to(&eat, &mut rules::event::Discard).unwrap();
    }
    if let Some((drink, _)) = content.items.iter().find(|(_, d)| d.draught.is_some()) {
        let key = rules::state::StackKey::common(drink);
        let drink = Command::Draught(rules::draughts::DraughtCmd::Drink(key));
        fed.apply_to(&drink, &mut rules::event::Discard).unwrap();
    }
    worlds.push(("fed".to_owned(), fed));
    worlds.push(("burning".to_owned(), burning(&content)));
    let mut bad = BTreeSet::new();
    let (mut asked, mut done) = (0, 0);
    for (name, sim) in &worlds {
        walk(&ctx, (name, sim), |at, ui, look| {
            for &hit in &look.hits {
                let mut to = ui.clone();
                for intent in page_pointer(&look.page, &mut to, &click(hit)) {
                    match intent {
                        Intent::Modal(ModalOpen::Confirm(open)) => {
                            asked += 1;
                            let Intent::Run(command) = &open.then else {
                                bad.insert(format!("{at} asks, and no rule says why"));
                                continue;
                            };
                            if asks::loss(sim, command).is_none() {
                                bad.insert(format!("{at} asks for nothing: {command:?}"));
                            }
                        }
                        Intent::Run(command) => {
                            done += 1;
                            // The ranch asks on its own sheet.
                            let part = ui.ranch.mode == ranch::Mode::Part;
                            if asks::loss(sim, &command).is_some() && !part {
                                bad.insert(format!("{at} doesn't ask: {command:?}"));
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
    }
    println!("{asked} questions, {done} things done at once");
    assert!(asked > 0 && done > 0);
    let bad: Vec<String> = bad.into_iter().collect();
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn what_is_free_is_taken_with_one_click_and_what_costs_shows_its_price() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut free = 0;
    for mut sim in [at(&content, 1), at(&content, 100)] {
        sim.world.coins = Coins(1_000_000_000);
        // With no tool of its own, everything free is offered.
        sim.world.bank.instances.clear();
        let shops = content.shops.iter().count();
        for tab in 0..u8::try_from(shops).unwrap() {
            let mut ui = UiState::on(PageRef::Shop);
            ui.tabs.insert(PageRef::Shop, tab);
            let text = Text::over(&ctx, &content.text);
            let view = page_view(&ui.page, &text, &sim, &ui);
            let PageView::Shop(shop) = &view else {
                panic!("not the shop");
            };
            for (n, offer) in (0u32..).zip(&shop.offers) {
                if offer.locked {
                    continue;
                }
                let hit = Hit::new(Rect::new(0, 0, 1, 1), widget::OFFER, n);
                let mut to = ui.clone();
                let asks = page_pointer(&view, &mut to, &click(hit));
                if offer.copper > 0 {
                    assert!(asks.is_empty() && to.shop.pick.is_some(), "{}", offer.name);
                    continue;
                }
                free += 1;
                assert_eq!(to.shop.pick, None, "{} asks first", offer.name);
                let [Intent::Run(Command::Shop(buy @ ShopCmd::Buy { .. }))] = &asks[..] else {
                    panic!("{}: {asks:?}", offer.name);
                };
                // It is there at once, and said.
                let mut sim = sim.clone();
                let mut events = rules::event::VecSink::default();
                sim.apply_to(&Command::Shop(buy.clone()), &mut events)
                    .unwrap_or_else(|why| panic!("{}: {why:?}", offer.name));
                let mut told = Toasts::default();
                let fmt = game::fmt::Fmt::of(&ctx);
                told.events(&events.events, false, &sim, &text, &fmt);
                assert!(!told.views(&text, &fmt).is_empty(), "{}", offer.name);
            }
        }
    }
    assert!(free > 10, "{free}");
}

/// The words of `text` that say something, each without its ending.
fn stems(text: &str) -> Vec<String> {
    const SMALL: &str = " a an the of to in and or for it is with that you your on from as can be \
                         by its this at one are some over ";
    let lower = text.to_lowercase().replace("'s", "");
    let words = lower.split(|c: char| !c.is_ascii_alphabetic());
    let words = words.filter(|w| !w.is_empty() && !SMALL.contains(&format!(" {w} ")));
    words.map(stem).collect()
}

/// `word` without its ending.
fn stem(word: &str) -> String {
    if let Some(start) = word.strip_suffix("ies") {
        return format!("{start}y");
    }
    let ends = ["ed", "ing", "er", "es", "s", "e"];
    let start = ends.iter().find_map(|end| word.strip_suffix(end));
    start.unwrap_or(word).to_owned()
}

/// Words that add nothing to a name: how a dish is done, that a thing is kept
/// or left by whom its name says.
const NOTHING: &str = "milled pressed cooked baked boiled fried roasted stewed kept taken left \
                       dropped made whole piece small big old common warm hot pure pan pot fire \
                       shell kind plain";

/// Whether `line` says no more than `heading` does.
fn says_the_same(heading: &str, line: &str) -> bool {
    let known: BTreeSet<String> = stems(heading).into_iter().chain(stems(NOTHING)).collect();
    let line = stems(line);
    !line.is_empty() && line.iter().all(|word| known.contains(word))
}

/// The lines on a screen that stand under a heading of another name.
const UNDER: [(&str, &str); 13] = [
    ("loads.sure_title", "loads.sure"),
    ("leave.title", "leave.ask"),
    ("elsewhere.title", "elsewhere.body"),
    ("import.title", "import.ask"),
    ("storage_full.title", "storage_full.body"),
    ("draught.sure_title", "draught.sure"),
    ("wishbone.sure_title", "wishbone.sure"),
    ("bank.eat_title", "bank.eat_question"),
    ("farm.sure", "farm.sure_why"),
    ("farm.sure", "farm.sure_plan"),
    ("farm.sure", "farm.sure_bed"),
    ("pets.card_title", "pets.card_gives"),
    ("ranch.pair_with", "ranch.pair_about"),
];

#[test]
fn no_text_says_what_its_heading_says() {
    assert!(says_the_same("Fried mushrooms", "Mushrooms, fried."));
    assert!(says_the_same("Saltmaw's jaw", "Taken from Saltmaw."));
    assert!(says_the_same("Oak bark", "The bark of an oak."));
    assert!(!says_the_same("Flour", "Used for baking."));
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut add = |heading: &str, line: &str| {
        if let (Some(a), Some(b)) = (text.find(heading), text.find(line)) {
            pairs.push((a, b));
        }
    };
    for (heading, line) in UNDER {
        add(heading, line);
    }
    let game_text = include_str!("../files/en.ron");
    let own = game_text.lines().filter_map(|line| {
        let key = line.trim().strip_prefix('"')?;
        key.split_once('"').map(|(key, _)| key)
    });
    for key in own.chain(content.text.keys().map(String::as_str)) {
        for end in [".about", ".how", "_about", "_how"] {
            if let Some(heading) = key.strip_suffix(end) {
                add(heading, key);
                add(&format!("{heading}.kind"), key);
            }
        }
    }
    assert!(pairs.len() > 60, "{}", pairs.len());
    let mut bad = Vec::new();
    for (heading, lines) in &pairs {
        for line in lines.split_inclusive(". ") {
            if says_the_same(heading, line) {
                bad.push(format!("{heading}: {line}"));
            }
        }
    }
    // The private files have better words for some of the public ones.
    let good = bad.is_empty() || !game::has_private_files();
    assert!(good, "{}:\n{}", bad.len(), bad.join("\n"));
}

/// Focus is gone (ticket 0624): no text of the game names it.
#[test]
fn no_text_names_focus() {
    let ctx = game();
    let own = include_str!("../files/en.ron").lines();
    let named = own.filter(|line| !line.trim().starts_with("//"));
    let all = ctx.game.own.text.values().map(String::as_str).chain(named);
    let bad: Vec<_> = all
        .filter(|text| text.to_lowercase().contains("focus"))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn the_guide_put_away_is_had_again_where_the_player_is() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let text = Text::over(&ctx, &content.text);
    let mut sim = at(&content, 1);
    let mut ui = UiState::on(PageRef::Settings);
    ui.guide.tick(&sim, 1);
    let first = ui.guide.view(&sim, &text).unwrap().id;
    // Its close mark: a line in its place says where it went, for a while.
    ui.guide.close();
    let gone = ui.guide.view(&sim, &text).unwrap();
    assert_eq!(gone.id, guide::GONE);
    let settings = text.get("page.settings");
    assert!(gone.how.contains(&settings), "{gone:?}");
    ui.guide.tick(&sim, guide::GONE_TICKS);
    assert_eq!(ui.guide.view(&sim, &text), None);
    // The player goes on without it.
    let (fell, _) = content.actions.find("fell_birch").unwrap();
    sim.world.stats.completions = 6;
    sim.world.familiarity.insert(fell, 6);
    ui.guide.tick(&sim, 1);
    // The switch on the settings page brings it back, at the goal reached.
    let switch = |ui: &mut UiState| {
        let look = see(&ctx, &sim, ui);
        let on = HoverRef {
            widget: widget::BUTTON.0,
            item: pages::settings::GUIDE,
        };
        let hit = look.hits.iter().find(|hit| on.is(hit)).copied();
        let hit = hit.unwrap_or_else(|| panic!("no switch for the guide"));
        match page_pointer(&look.page, ui, &click(hit))[..] {
            [Intent::ShowGuide(on)] => ui.guide.show(on),
            ref other => panic!("{other:?}"),
        }
    };
    switch(&mut ui);
    ui.guide.tick(&sim, guide::DONE_TICKS);
    let again = ui.guide.view(&sim, &text).unwrap().id;
    assert!(again != first && again != guide::GONE, "{again}");
    switch(&mut ui);
    assert_eq!(ui.guide.view(&sim, &text), None, "put away by its switch");
}

/// The lists a view was built from are used by name.
#[test]
fn every_station_and_dish_has_a_page() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let sim = at(&content, 100);
    for (id, def) in content.projects.iter() {
        if homestead::work_of(&content, id).is_none() {
            continue;
        }
        let place = Want::Station(id).source(&sim).unwrap();
        assert_eq!(place.page, PageRef::Homestead.id(), "{}", def.id);
    }
    // A dish not found yet is on the tab where dishes are found.
    for &dish in &content.kitchen.hidden {
        let place = pages::source::place_of_work(&sim, dish).unwrap();
        let (_, page) = content.pages.find(&place.page).unwrap();
        assert_eq!(Some(place.tab), kitchen::tab(&sim, page));
    }
}

/// A notice says what there is no more of and leads to where it is had, as the
/// pages do.
#[test]
fn a_notice_of_what_is_out_leads_to_where_it_is_had() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let sim = at(&content, 30);
    let text = Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    let stopped = |why| Event::Stopped { why };
    let mut all = Vec::new();
    for want in wants(&content).into_values() {
        let event = match want {
            Want::Item(item) => stopped(StopReason::OutOfInputs(item)),
            Want::Tag(tag, _) => stopped(StopReason::OutOfAny(tag)),
            Want::Tool(kind) => stopped(StopReason::NoTool(kind)),
            Want::Weapon => stopped(StopReason::Rule(STOPPED_NO_WEAPON.into())),
            // Nothing stops for want of these.
            Want::Station(_)
            | Want::Skill(_)
            | Want::Cure(_)
            | Want::Food
            | Want::Better(_)
            | Want::Thing(_)
            | Want::Bundle(_)
            | Want::Kit(_)
            | Want::Pick(..)
            | Want::OneOf(_)
            | Want::Fuel(_) => continue,
        };
        all.push((want, event));
    }
    if let Some(log) = rules::fires::basic(&content) {
        let out = stopped(StopReason::OutOfFuel(log, None));
        all.push((Want::Tag(log, Taker::Any), out));
    }
    for (item, def) in content.items.iter() {
        if let Some(cure) = &def.cure {
            let kind = cure.kind;
            let out = MedicineEvent::Out { kind, item };
            all.push((Want::Item(item), Event::Medicine(out)));
        }
        if def.food.is_some() {
            all.push((Want::Food, Event::MealOver { item }));
        }
    }
    for (crop, def) in content.crops.iter() {
        let none = FarmEvent::NoSeed { plot: 0, crop };
        all.push((Want::Item(def.plant), Event::Farm(none)));
    }
    let mut led = 0;
    for (want, event) in all {
        let id = want.id(&content);
        let Some(place) = want.source(&sim) else {
            let item = id.replace("tool.", "item.");
            let known = NO_SOURCE.contains(&item.as_str());
            assert!(known || !game::has_private_files(), "{id}");
            continue;
        };
        let mut told = Toasts::default();
        told.events(&[event], false, &sim, &text, &fmt);
        let views = told.views(&text, &fmt);
        let [view] = &views[..] else {
            panic!("{id}: {views:?}");
        };
        // Its second line names the page, and a click goes there.
        assert_eq!(view.lines, [need::place_name(&place, &text)], "{id}");
        assert_eq!(told.goes(0), need::go(&sim, want.hit()), "{id}");
        led += 1;
    }
    assert!(led > 100 || !game::has_private_files(), "{led}");
}

/// A thing two walks will find once a level is reached is had where only the
/// level lacks, not where a boat must be built first.
#[test]
fn what_needs_a_station_first_is_named_after_what_needs_a_level() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let Some((reed, _)) = content.items.find("reed") else {
        return;
    };
    let place = source(&at(&content, 1), &[reed]).unwrap();
    assert_eq!(place.action, "forage_willow_bank");
}

/// What can be had now is never said to come from a page with a padlock.
#[test]
fn a_source_is_a_page_that_is_open_wherever_one_is() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut bad = Vec::new();
    for level in [1, 5, 20, 50] {
        // Mining and digging first, or fighting: most pages are shut.
        for first in ["", "mining", "fighting", "foraging"] {
            let mut sim = at(&content, 1);
            for (skill, def) in content.skills.iter() {
                if first.is_empty() || def.id == first {
                    sim.world.skills[usize::from(skill.0)] = Pts::points(level);
                }
            }
            for (id, want) in wants(&content) {
                let Some(place) = want.source(&sim) else {
                    continue;
                };
                if standing(&sim, &PageRef::from_id(&place.page)) == Standing::Open {
                    continue;
                }
                let given = |item: ItemId| {
                    let all = content.givers.get(&item).into_iter().flatten();
                    let mut open = all.filter(|gives| gives.milli >= ONE / 10);
                    open.any(|gives| match gives.by {
                        Giver::Work { action, own: true } => {
                            let def = content.actions.get(action);
                            let animal = sim.plan(action, None).is_ok_and(|plan| {
                                let gone = |r: &Refusal| matches!(r, Refusal::NoAnimal(_));
                                plan.missing.iter().any(gone)
                            });
                            def.kind != ActionKind::Butcher && sim.unlocked(action) && !animal
                        }
                        _ => false,
                    })
                };
                if want.items(&content).into_iter().any(given) {
                    bad.push(format!("{first} {level}: {id} from {place:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

/// Who has nothing to eat or to fight with is led to some, not to an empty
/// page.
#[test]
fn a_fighter_with_nothing_is_led_to_food_and_a_weapon() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut sim = at(&content, 1);
    sim.world.bank.instances.clear();
    sim.world.bank.stacks.clear();
    let page = content.pages.iter();
    let mut page = page.filter(|(_, p)| p.layout == PageLayout::Combat);
    let ui = UiState::on(PageRef::Page(page.next().unwrap().1.id.clone()));
    let look = see(&ctx, &sim, &ui);
    for want in [Want::Food, Want::Weapon] {
        let on = |hit: &Hit| (hit.widget, hit.item) == (widget::NEED, want.hit());
        assert!(look.hits.iter().any(on), "{want:?}");
        for level in [1, 20, 50, 100] {
            let place = want.source(&at(&content, level)).unwrap();
            println!("{want:?} at {level}: {place:?}");
            // Where some can be had now.
            let page = PageRef::from_id(&place.page);
            assert_eq!(
                standing(&at(&content, level), &page),
                Standing::Open,
                "{want:?}"
            );
        }
    }
}

/// What would help against a great beast is no advice alone: each thing named is a
/// link to a page that is open, whatever the beast and the fighter's level.
#[test]
fn what_would_help_against_a_great_beast_leads_to_where_it_is_had() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let mut pages = content.pages.iter();
    let page = pages.find(|(_, p)| p.layout == PageLayout::Combat);
    let page = PageRef::Page(page.unwrap().1.id.clone());
    let mut named = BTreeSet::new();
    for (area, def) in content.areas.iter() {
        for &(beast, from) in &def.beasts {
            let level = from.0 / Pts::SCALE;
            let mut sim = at(&content, level);
            // With nothing in hand worth the name.
            for thing in sim.world.bank.instances.values_mut() {
                (thing.ql, thing.best) = (Ql(Ql::SCALE), Ql(Ql::SCALE));
            }
            sim.world.hunt.uniques.here = Some(Here {
                creature: beast,
                area,
                leaves_at: sim.world.now.plus(1_000_000),
            });
            let mut ui = UiState::on(page.clone());
            ui.tabs.insert(page.clone(), 1);
            let look = see(&ctx, &sim, &ui);
            let PageView::Beasts(view) = &look.page else {
                panic!("no great beasts");
            };
            let here = view.here.as_ref().unwrap();
            assert!(!here.helps.is_empty(), "{}", here.id);
            for help in &here.helps {
                let place = help.source.as_ref();
                let place = place.unwrap_or_else(|| panic!("{}: {}", here.id, help.name));
                let to = PageRef::from_id(&place.page);
                assert_eq!(standing(&sim, &to), Standing::Open, "{}", help.name);
                let on = |hit: &Hit| (hit.widget, hit.item) == (widget::NEED, help.hit);
                assert!(look.hits.iter().any(on), "{}", help.name);
                named.insert(help.want.clone());
            }
        }
    }
    assert!(named.len() > 2 || !game::has_private_files(), "{named:?}");
}

/// A crop is grown: the stall that sells its seed is named only while it has
/// some and the farm is shut.
#[test]
fn a_crop_that_waits_is_the_farms() {
    let ctx = game();
    let content = ctx.game.own.clone();
    let Some((barley, _)) = content.items.find("barley") else {
        return;
    };
    let place = source(&at(&content, 1), &[barley]).unwrap();
    assert_eq!(place.page, "farming");
}
