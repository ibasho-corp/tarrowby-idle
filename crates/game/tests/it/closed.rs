//! Nothing is hidden for want of a level (ticket 0424): a page that has
//! something in this version is in the menu from the start, with a padlock
//! until it opens, and opens on a body that says what gets there; and the same
//! for the shops, the den, the ores and the corpses.

use game::pages::closed::ClosedView;
use game::session::run::Run;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::sidebar::{RowKind, SidebarRow, Standing, listed, standing};
use game::view::{PageView, ShellView};
use rules::cheat::CheatCmd;
use rules::event::Discard;
use rules::state::{Activity, Until};
use rules::{Command, Pts, Sim};

use super::{H, click_hit, hit_px, in_the_world, show_row};

fn shell(h: &H) -> &Shell {
    let shell = h.screen::<Shell>();
    shell.unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

fn view(h: &H) -> ShellView {
    shell(h).view().clone()
}

fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

fn there<T>(it: Option<T>) -> T {
    it.unwrap_or_else(|| panic!("it isn't there"))
}

/// The private files' trades are there.
fn has_trades(h: &H) -> bool {
    sim(h).content.actions.find("coppice_hazel").is_some()
}

/// Sets skill `id` to `level`.
fn learn(h: &mut H, id: &str, level: u32) {
    let (skill, _) = there(sim(h).content.skills.find(id));
    let to = Pts::points(level);
    let shell = there(h.screen_mut::<Shell>());
    let set = Command::Cheat(CheatCmd::SetSkill { skill, to });
    let done = shell.session_mut().sim.apply_to(&set, &mut Discard);
    done.unwrap_or_else(|why| panic!("{id}: {why:?}"));
}

/// The place of the menu's row of page `id`.
fn place(h: &H, id: &str) -> Option<u32> {
    let rows = view(h).sidebar.rows;
    let at = rows
        .iter()
        .position(|r| r.id == id && r.kind != RowKind::Group);
    at.and_then(|at| u32::try_from(at).ok())
}

fn row(h: &H, id: &str) -> Option<SidebarRow> {
    let rows = view(h).sidebar.rows;
    rows.into_iter()
        .find(|r| r.id == id && r.kind != RowKind::Group)
}

/// Clicks the header of group `id`.
fn click_group(h: &mut H, id: &str) {
    let rows = view(h).sidebar.rows;
    let at = rows
        .iter()
        .position(|r| r.id == id && r.kind == RowKind::Group);
    let at = there(at.and_then(|at| u32::try_from(at).ok()));
    click_hit(h, widget::SIDEBAR, at);
}

/// Clicks the row of page `id`, its group opened first if it is shut.
fn open(h: &mut H, id: &str) {
    if place(h, id).is_none() {
        let content = &sim(h).content;
        let (_, page) = there(content.pages.find(id));
        let group = content.groups.get(page.group).id.clone();
        click_group(h, &group);
    }
    let at = place(h, id).unwrap_or_else(|| panic!("no page {id}"));
    click_hit(h, widget::SIDEBAR, at);
    assert_eq!(view(h).header.page, id);
}

fn closed(h: &H) -> ClosedView {
    match view(h).page {
        PageView::Closed(view) => *view,
        other => panic!("not a locked page: {other:?}"),
    }
}

/// How each page stands in a new game, all of them. A page missing here fails
/// the test below: say which of the three it is, so that none is left out of
/// the menu unseen.
const PAGES: [(&str, Standing); 38] = {
    use Standing::{Empty, Locked, Open};
    [
        ("alchemy", Locked),
        ("archaeology", Empty),
        ("archery", Locked),
        ("arms", Open),
        ("bank", Open),
        ("bowcraft", Locked),
        ("butchery", Locked),
        ("carpentry", Open),
        ("character", Open),
        ("collection", Locked),
        ("combat", Open),
        ("cooking", Open),
        ("digging", Open),
        ("farming", Locked),
        ("firemaking", Locked),
        ("fishing", Open),
        ("foraging", Open),
        ("gear", Open),
        ("ghost_hunting", Empty),
        ("homestead", Locked),
        ("log", Open),
        ("masonry", Locked),
        ("meditation", Empty),
        ("mining", Open),
        ("pantry", Open),
        ("pottery", Locked),
        ("ranch", Locked),
        ("roadbuilding", Locked),
        ("settings", Open),
        ("shop", Open),
        ("shrine", Empty),
        ("smithing", Open),
        ("storytelling", Empty),
        ("tailoring", Locked),
        ("thievery", Empty),
        ("tools", Open),
        ("wayfaring", Empty),
        ("woodcutting", Open),
    ]
};

/// The game's pages, by id.
fn all_pages(sim: &Sim) -> Vec<String> {
    let own = sim.content.pages.iter().map(|(_, p)| p.id.clone());
    let fixed = PageRef::FIXED.iter().map(|p| p.id().to_owned());
    let mut all: Vec<String> = own.chain(fixed).collect();
    all.sort();
    all
}

/// The pages that have a padlock in a new game.
fn locked() -> impl Iterator<Item = &'static str> {
    let locked = PAGES.iter().filter(|(_, s)| *s == Standing::Locked);
    locked.map(|(id, _)| *id)
}

#[test]
fn every_page_is_open_locked_or_empty_and_none_is_left_out_unseen() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    let is: Vec<(String, Standing)> = all_pages(sim(&h))
        .into_iter()
        .map(|id| (id.clone(), standing(sim(&h), &PageRef::from_id(&id))))
        .collect();
    let named: Vec<(String, Standing)> = PAGES.map(|(id, s)| (id.to_owned(), s)).to_vec();
    assert_eq!(is, named);
    // The menu has all but the empty ones, each with a padlock or without.
    for group in ["refining", "husbandry"] {
        click_group(&mut h, group);
    }
    for (id, standing) in PAGES {
        let row = row(&h, id);
        assert_eq!(row.is_none(), standing == Standing::Empty, "{id}");
        let lock = row.is_some_and(|r| r.locked.is_some());
        assert_eq!(lock, standing == Standing::Locked, "{id}");
    }
}

#[test]
fn an_empty_page_has_no_work_at_any_level() {
    let h = in_the_world();
    let mut sim = Sim::new(sim(&h).content.clone(), 1);
    let before: Vec<bool> = {
        let pages = sim.content.pages.iter();
        pages.map(|(_, p)| listed(&sim, p)).collect()
    };
    sim.world.skills.fill(Pts::points(100));
    for ((_, page), was) in sim.content.pages.iter().zip(before) {
        assert_eq!(listed(&sim, page), was, "{}", page.id);
        let at = standing(&sim, &PageRef::Page(page.id.clone()));
        assert_ne!(at, Standing::Locked, "{}", page.id);
    }
}

#[test]
fn a_locked_page_says_what_opens_it_and_its_button_goes_there() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    let roads = row(&h, "roadbuilding").expect("Roadbuilding is in the menu");
    assert_eq!(roads.locked.as_deref(), Some("Opens at Digging 5"));
    // The pointer on it says so.
    let at = place(&h, "roadbuilding").unwrap();
    let (x, y) = hit_px(&h, widget::SIDEBAR, at).expect("in sight");
    h.point(x, y);
    h.steps(2);
    assert_eq!(view(&h).hint, "Opens at Digging 5");
    h.click(x, y);
    let page = closed(&h);
    assert_eq!(page.name, "Roadbuilding");
    assert_eq!(page.about, "Lay roads that make work faster for good.");
    assert_eq!(page.opens, "Opens at Digging 5");
    assert_eq!(page.ways.len(), 1);
    assert_eq!(page.ways[0].words, "Digging 5. You are at 1.00.");
    assert_eq!(page.ways[0].button.label, "Go to Digging");
    assert_eq!(page.works[0].needs, "Needs Digging 5");
    click_hit(&mut h, widget::BUTTON, 0);
    assert_eq!(view(&h).header.page, "digging");
    assert!(matches!(view(&h).page, PageView::Cards(_)));
}

#[test]
fn every_locked_page_has_its_words_and_a_way_that_is_open() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    for id in locked() {
        open(&mut h, id);
        let page = closed(&h);
        assert!(!page.name.is_empty() && !page.icon.id.is_empty(), "{id}");
        assert!(page.about.ends_with('.'), "{id}: {:?}", page.about);
        assert!(page.opens.starts_with("Opens a"), "{id}: {}", page.opens);
        assert_eq!(row(&h, id).unwrap().locked, Some(page.opens.clone()));
        assert!(!page.ways.is_empty(), "{id}");
        assert!(
            page.works.iter().all(|w| !w.needs.is_empty()),
            "{id}: {page:?}"
        );
        assert!(id == "collection" || !page.works.is_empty(), "{id}");
        for way in &page.ways {
            assert!(way.done.0 < way.done.1, "{id}: {way:?}");
            let go = way.go.as_ref().unwrap_or_else(|| panic!("{id}: {way:?}"));
            let there = standing(sim(&h), &PageRef::from_id(&go.page));
            assert_eq!(there, Standing::Open, "{id}: {way:?}");
        }
        // No word of it is cut short, and none is left out.
        let words = h.game().buffer().texts();
        let cut = words.iter().find(|run| run.text.ends_with('…'));
        assert_eq!(cut.map(|run| run.text.clone()), None, "{id}");
        for work in &page.works {
            assert!(words.iter().any(|run| run.text == work.name), "{work:?}");
        }
        for way in 0..page.ways.len() {
            let item = u32::try_from(way).unwrap();
            assert!(hit_px(&h, widget::BUTTON, item).is_some(), "{id} {way}");
        }
    }
}

#[test]
fn nothing_starts_from_a_locked_page() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    for id in locked() {
        open(&mut h, id);
        let hits = h.game().buffer().hits().to_vec();
        let shell_own = [
            widget::SIDEBAR,
            widget::SCROLL,
            widget::HEADER,
            widget::GUIDE,
        ];
        for hit in hits.iter().filter(|hit| !shell_own.contains(&hit.widget)) {
            open(&mut h, id);
            let r = hit.rect;
            h.click(r.x + r.w / 2, r.y + r.h / 2);
            h.steps(2);
            let now = &sim(&h).world.activity;
            assert!(matches!(now, Activity::Idle), "{id}: {hit:?} {now:?}");
        }
        // The rules refuse all of it as well.
        let content = sim(&h).content.clone();
        let Some((_, page)) = content.pages.find(id) else {
            continue;
        };
        for (action, def) in content.actions.iter() {
            if game::pages::is_work_of(page, def) {
                let start = Command::Start {
                    action,
                    target: None,
                    until: Until::Forever,
                };
                let ran = shuyi::core::TurnRules::check(sim(&h), &start);
                assert!(ran.is_err(), "{}", def.id);
            }
        }
    }
}

#[test]
fn a_page_that_opens_loses_its_padlock_and_says_new() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    open(&mut h, "roadbuilding");
    learn(&mut h, "digging", 5);
    h.wait(1.0);
    // Its own body is there at once, and it was looked at.
    assert!(matches!(view(&h).page, PageView::Roads(_)));
    assert_eq!(row(&h, "roadbuilding").unwrap().locked, None);
    // Masonry opened with it, in a group that was shut for its padlocks.
    let masonry = row(&h, "masonry").expect("its group opened");
    assert_eq!((masonry.locked, masonry.mark.as_str()), (None, "New"));
    assert!(row(&h, "firemaking").unwrap().locked.is_some());
    let toasts = view(&h).toasts;
    assert!(toasts.iter().any(|t| t.text.starts_with("New")));
}

#[test]
fn a_group_of_padlocks_is_folded_with_its_count_until_it_is_opened() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    let group = |h: &H, id: &str| {
        let rows = view(h).sidebar.rows;
        let row = rows
            .into_iter()
            .find(|r| r.id == id && r.kind == RowKind::Group);
        row.unwrap_or_else(|| panic!("no group {id}"))
    };
    let refining = group(&h, "refining");
    assert_eq!((refining.open, refining.shut), (Some(false), Some(3)));
    assert_eq!(group(&h, "husbandry").shut, Some(2));
    // One with a page that is open is not.
    assert_eq!(group(&h, "crafting").open, Some(true));
    // A click opens it, another folds it again, and it is kept so.
    click_group(&mut h, "refining");
    assert_eq!(group(&h, "refining").open, Some(true));
    assert!(row(&h, "pottery").is_some());
    let kept = game::shell::prefs::Prefs::of(shell(&h).ui());
    assert_eq!(kept.unfolded, ["refining"]);
    click_group(&mut h, "refining");
    assert_eq!(group(&h, "refining").shut, Some(3));
    // The player's own fold has no padlock on it.
    click_group(&mut h, "gathering");
    assert_eq!(group(&h, "gathering").shut, None);
}

#[test]
fn a_new_players_goals_are_all_in_sight() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    h.steps(2);
    // The rows the first chain leads to need no scrolling.
    for id in ["mining", "smithing", "carpentry", "bank"] {
        let at = place(&h, id).unwrap();
        assert!(hit_px(&h, widget::SIDEBAR, at).is_some(), "{id}");
    }
    // A later goal's row is scrolled to: the fights are further down.
    let at = place(&h, "combat").unwrap();
    assert!(hit_px(&h, widget::SIDEBAR, at).is_none());
    let fight = game::shell::guide::goals().position(|goal| goal.id == "fight");
    let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
    ui.guide.kept.chain = 2;
    ui.guide.at = fight;
    h.steps(3);
    assert_eq!(shell(&h).ui().guide.at, fight);
    assert!(hit_px(&h, widget::SIDEBAR, at).is_some());
}

#[test]
fn the_whole_menu_is_reached_with_every_group_open() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    for group in ["refining", "husbandry"] {
        click_group(&mut h, group);
    }
    let rows = view(&h).sidebar.rows;
    let pages = rows.iter().filter(|r| r.kind != RowKind::Group).count();
    let there = PAGES.iter().filter(|(_, s)| *s != Standing::Empty);
    assert_eq!(pages, there.count());
    for at in 0..rows.len() {
        let at = u32::try_from(at).unwrap();
        show_row(&mut h, at);
        assert!(hit_px(&h, widget::SIDEBAR, at).is_some(), "row {at}");
    }
}

#[test]
fn a_save_from_before_has_the_padlocks_and_no_false_news() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    learn(&mut h, "digging", 5);
    h.wait(1.0);
    let shell_ = h.screen_mut::<Shell>().unwrap();
    let text = shell_.prepare_save(None, Run::Open).text;
    let content = shell_.session().sim.content.clone();
    let file = rules::save::SaveFile::read(&text).unwrap().0;
    // As early demo 16 wrote it: Gear was no page yet, so it was not known.
    assert!(!file.opened.contains("page.gear"));
    for opened in [file.opened.clone(), String::new()] {
        let old = rules::save::SaveFile {
            opened,
            ..file.clone()
        };
        let loaded = game::session::Session::load(content.clone(), &old.to_text(), None);
        let (session, _) = loaded.unwrap_or_else(|e| panic!("{e:?}"));
        *h.screen_mut::<Shell>().unwrap() = Shell::new(session);
        h.wait(2.0);
        assert_eq!(view(&h).toasts, [], "nothing opened by itself");
        assert_eq!(row(&h, "roadbuilding").unwrap().locked, None);
        assert_eq!(row(&h, "gear").unwrap().mark, "");
        let tailoring = row(&h, "tailoring").unwrap();
        let opens = "Opens at Fighting 3 or Herb picking 5";
        assert_eq!(tailoring.locked.as_deref(), Some(opens));
    }
}

#[test]
fn a_shop_and_a_tool_that_wait_are_there_with_a_padlock() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    open(&mut h, "shop");
    let shop = |h: &H| match view(h).page {
        PageView::Shop(view) => view,
        other => panic!("not the shop: {other:?}"),
    };
    let stall = shop(&h);
    let stall = stall.tabs.iter().position(|t| t.id == "seed_stall");
    let at = stall.expect("the seed stall is there");
    assert_eq!(
        shop(&h).tabs[at].closed.as_deref(),
        Some("Opens at Foraging 6")
    );
    // The spindle is free, and waits for its work.
    let offers = shop(&h).offers;
    let spindle = offers
        .iter()
        .position(|o| o.icon.id == "item.crude_spindle");
    let spindle = spindle.expect("the spindle is there");
    assert!(offers[spindle].locked && !offers[spindle].enabled);
    assert_eq!(
        offers[spindle].why.as_deref(),
        Some("Opens at Herb picking 9")
    );
    let first = offers.iter().position(|o| o.locked).unwrap();
    assert!(offers[first..].iter().all(|o| o.locked), "after the others");
    // Every seed is told of, and none can be bought.
    click_hit(&mut h, widget::TAB, u32::try_from(at).unwrap());
    let seeds = shop(&h).offers;
    assert!(seeds.len() > 40 && seeds.iter().all(|o| o.locked && !o.enabled));
    click_hit(&mut h, widget::OFFER, 0);
    assert_eq!(shop(&h).pick, None);
    learn(&mut h, "foraging", 6);
    h.steps(2);
    assert_eq!(shop(&h).tabs[at].closed, None);
    assert!(shop(&h).offers.iter().any(|o| !o.locked));
    assert!(shop(&h).offers.iter().any(|o| o.locked));
}

#[test]
fn the_den_the_ores_and_the_corpses_are_told_of_before_they_can_be_used() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    // Every ore, though most are far off.
    open(&mut h, "mining");
    let PageView::Cards(cards) = view(&h).page else {
        panic!("no cards")
    };
    let rock = cards.rock.expect("the rock");
    let content = sim(&h).content.clone();
    let face = content.actions.find("mine_rock").unwrap().0;
    let ores = rules::veins::ores(&content, face);
    assert_eq!(rock.ores.len(), ores.len());
    // Every corpse, though none was had.
    learn(&mut h, "fighting", 2);
    h.steps(2);
    open(&mut h, "butchery");
    let PageView::Workbench(bench) = view(&h).page else {
        panic!("no bench")
    };
    assert_eq!(bench.count, 13);
    assert!(bench.recipes.iter().all(|r| r.locked));
    // The den.
    learn(&mut h, "carpentry", 8);
    h.steps(2);
    open(&mut h, "ranch");
    let den = |h: &H| {
        let PageView::Pens(pens) = view(h).page else {
            panic!("no pens")
        };
        let den = pens.homes.into_iter().find(|home| home.title == "Den");
        den.expect("the den")
    };
    assert!(den(&h).locked);
    assert_eq!(den(&h).count, "Opens at Ranching 3");
    learn(&mut h, "ranching", 3);
    h.steps(2);
    assert!(!den(&h).locked);
}

/// Lessons (ticket 0698): their tab, its mark, and what each row says from the
/// first to the last.
#[test]
fn the_shop_tells_of_every_lesson_and_teaches_it_on_a_second_click() {
    let mut h = in_the_world();
    h.wait(0.2);
    let shop = |h: &H| match view(h).page {
        PageView::Shop(view) => view,
        other => panic!("not the shop: {other:?}"),
    };
    let coins = |h: &H| there(h.screen::<Shell>()).session().sim.world.coins.0;
    open(&mut h, "shop");
    let at = shop(&h).tabs.iter().position(|t| t.id == "lessons");
    let at = at.expect("lessons are there");
    let tab = |h: &H| shop(h).tabs[at].clone();
    let closed = Some("Opens at level 50 in any skill");
    assert_eq!(tab(&h).closed.as_deref(), closed);
    let at = u32::try_from(at).unwrap();
    click_hit(&mut h, widget::TAB, at);
    let all = shop(&h).offers;
    assert_eq!(all.len(), rules::lessons::can_rise(&sim(&h).content).len());
    let why = Some("Needs level 50");
    assert!(all.iter().all(|o| o.locked && o.why.as_deref() == why));
    click_hit(&mut h, widget::OFFER, 0);
    assert_eq!(shop(&h).pick, None);

    // One skill opens the tab: the menu and the tab are marked till it is seen.
    click_hit(&mut h, widget::TAB, 0);
    learn(&mut h, "mining", 50);
    h.wait(0.5);
    assert_eq!(tab(&h).closed, None);
    assert_eq!(tab(&h).mark, "New");
    assert_eq!(row(&h, "shop").unwrap().mark, "New");
    click_hit(&mut h, widget::TAB, at);
    assert_eq!(tab(&h).mark, "");
    assert_eq!(row(&h, "shop").unwrap().mark, "");
    let offers = shop(&h).offers;
    assert_eq!(offers[0].name, "Mining", "what is open is first");
    assert!(!offers[0].locked && offers[1..].iter().all(|o| o.locked));
    assert_eq!(offers[0].why.as_deref(), Some("Not enough coins"));
    // Other shops stay as they are, and nothing is new again.
    learn(&mut h, "carpentry", 50);
    h.wait(0.5);
    assert_eq!(row(&h, "shop").unwrap().mark, "");

    // The first click asks how many, the second pays.
    h.show_debug("cheat_lessons");
    h.steps(2);
    let has = coins(&h);
    click_hit(&mut h, widget::OFFER, 0);
    assert_eq!(coins(&h), has, "one click buys nothing");
    let pick = |h: &H| there(shop(h).pick);
    assert_eq!(pick(&h).max, 10);
    let says = |h: &H, by: &str| format!("{} skill rises {by} faster, for good.", pick(h).name);
    assert_eq!(pick(&h).about, says(&h, "2%"));
    // No amount beyond what is left, and what is picked says what it comes to.
    let counts = pick(&h).buttons[..3].to_vec();
    let counts: Vec<&str> = counts.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(counts, ["×1", "×10", ""]);
    click_hit(&mut h, widget::MODAL, 1);
    assert_eq!(pick(&h).about, says(&h, "20%"));
    click_hit(&mut h, widget::MODAL, 0);
    // The icon is the menu's.
    let offers = shop(&h).offers;
    for (name, page) in [("Woodcutting", "woodcutting"), ("Mining", "mining")] {
        let offer = offers.iter().find(|o| o.name == name).unwrap();
        assert_eq!(offer.icon, row(&h, page).unwrap().icon, "{name}");
    }
    click_hit(&mut h, widget::MODAL, u32::from(game::pages::shop::BUY));
    assert_eq!(coins(&h), has - 50_000);
    let first = shop(&h).offers[0].clone();
    assert_eq!(first.stock.as_deref(), Some("1 of 10 learned"));
    assert_eq!(first.copper, 67_500);
    let words = format!(
        "{} skill rises 2% faster. The next makes it 4%.",
        first.name
    );
    assert_eq!(first.about, words);
    h.show_debug("cheat_lessons_all");
    h.steps(2);
    let last = shop(&h).offers[0].clone();
    assert_eq!(last.about, format!("{} skill rises 20% faster.", last.name));
    assert_eq!(
        (last.copper, last.price.as_str()),
        (0, "Nothing more to learn")
    );
    assert!(last.done && !last.enabled);
}
