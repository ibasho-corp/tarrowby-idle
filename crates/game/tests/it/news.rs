//! What opens is told of (ticket 0392): a toast a click on which goes there, a
//! line of the log and of the away report, marks on the menu and the tab until
//! the player looks; and what is closed says what opens it.

use game::session::run::Run;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::news::JOBS;
use game::shell::toasts::Part;
use game::skin::widget;
use game::view::sidebar::SidebarRow;
use game::view::{ModalBody, PageView, ShellView};
use rules::cheat::CheatCmd;
use rules::event::Discard;
use rules::state::Until;
use rules::{Command, Pts};

use super::{H, click_hit, in_the_world};

fn shell(h: &H) -> &Shell {
    let shell = h.screen::<Shell>();
    shell.unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

fn there<T>(it: Option<T>) -> T {
    it.unwrap_or_else(|| panic!("it isn't there"))
}

fn view(h: &H) -> ShellView {
    shell(h).view().clone()
}

fn run(h: &mut H, command: &Command) {
    let shell = there(h.screen_mut::<Shell>());
    let done = shell.session_mut().sim.apply_to(command, &mut Discard);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
}

/// Sets skill `id` to `level`.
fn learn(h: &mut H, id: &str, level: u32) {
    let (skill, _) = there(shell(h).session().sim.content.skills.find(id));
    let to = Pts::points(level);
    run(h, &Command::Cheat(CheatCmd::SetSkill { skill, to }));
}

/// `n` jobs of action `id` done.
fn work(h: &mut H, id: &str, n: u32) {
    let (action, _) = there(shell(h).session().sim.content.actions.find(id));
    let start = Command::Start {
        action,
        target: None,
        until: Until::Count(n),
    };
    run(h, &start);
    run(h, &Command::Advance { steps: 3_600 * n });
}

/// The private files' trades are there: the public ones have no Forestry.
fn has_trades(h: &H) -> bool {
    let sim = &shell(h).session().sim;
    sim.content.actions.find("coppice_hazel").is_some()
}

fn row(h: &H, id: &str) -> Option<SidebarRow> {
    let rows = view(h).sidebar.rows;
    rows.into_iter().find(|r| r.id == id)
}

/// The names of what the toasts showing say opened.
fn told(h: &H) -> Vec<String> {
    let shown = &shell(h).ui().toasts.shown;
    let opened = shown.iter().filter_map(|t| match &t.part {
        Part::Opened(all) => Some(all.iter().map(|o| o.name.clone())),
        _ => None,
    });
    opened.flatten().collect()
}

/// No guide: its goal is on Woodcutting at first.
fn alone() -> H {
    let mut h = in_the_world();
    let shell = there(h.screen_mut::<Shell>());
    shell.ui_mut().guide.kept.away = true;
    h
}

#[test]
fn a_new_world_says_nothing_of_what_it_has() {
    let mut h = in_the_world();
    h.wait(3.0);
    assert!(told(&h).is_empty(), "{:?}", told(&h));
    assert!(view(&h).sidebar.rows.iter().all(|r| r.mark.is_empty()));
}

#[test]
fn forestry_is_told_of_after_the_first_logs_and_a_click_goes_to_its_tab() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    work(&mut h, "fell_birch", JOBS - 1);
    h.wait(1.0);
    assert_eq!(told(&h).len(), 0);
    work(&mut h, "fell_birch", 1);
    h.wait(1.0);
    assert_eq!(told(&h), ["Forestry"]);
    let v = view(&h);
    let toast = v.toasts.iter().position(|t| !t.lines.is_empty()).unwrap();
    assert_eq!(v.toasts[toast].text, "New skill: Forestry");
    assert_eq!(v.toasts[toast].lines[0], "Woodcutting > Forestry");
    // The menu's row and the tab are marked until the tab is looked at.
    assert_eq!(row(&h, "woodcutting").unwrap().mark, "New");
    let tab = v.page.tabs().iter().find(|t| t.id == "woodland").unwrap();
    assert_eq!(tab.mark, "New");
    click_hit(&mut h, widget::TOAST, u32::try_from(toast).unwrap());
    let v = view(&h);
    assert!(
        v.page
            .tabs()
            .iter()
            .any(|t| t.id == "woodland" && t.current)
    );
    assert!(v.page.tabs().iter().all(|t| t.mark.is_empty()));
    assert_eq!(row(&h, "woodcutting").unwrap().mark, "");
    // Told once, and in the log.
    h.wait(12.0);
    assert_eq!(told(&h).len(), 0);
    let log = &shell(&h).ui().toasts.log;
    let lines = log.iter().filter(|e| matches!(e.part, Part::Opened(_)));
    assert_eq!(lines.count(), 1);
}

#[test]
fn the_guide_is_done_with_a_page_before_its_other_skills_are_told_of() {
    let mut h = in_the_world();
    if !has_trades(&h) {
        return;
    }
    h.wait(0.1);
    let shown = shell(&h).ui().guide.page();
    assert_eq!(shown, Some("woodcutting"));
    // More than enough, but for the guide.
    let shell_ = h.screen_mut::<Shell>().unwrap();
    let sim = &mut shell_.session_mut().sim;
    let (pine, _) = sim.content.actions.find("fell_pine").unwrap();
    sim.world.familiarity.insert(pine, 20);
    h.wait(1.0);
    assert_eq!(told(&h).len(), 0);
    work(&mut h, "fell_birch", 6);
    h.wait(3.0);
    assert_eq!(told(&h), ["Forestry"]);
}

/// Joinery is Carpentry work: its tab opens with a level, not with a skill.
#[test]
fn a_tab_that_opens_later_than_its_skill_is_marked_until_it_is_looked_at() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    h.wait(1.0);
    let known = shell(&h).ui().news.text();
    assert!(!known.contains("tab.carpentry.joinery"), "{known}");
    learn(&mut h, "carpentry", 8);
    h.wait(1.0);
    assert!(told(&h).iter().all(|name| name != "Joinery"));
    assert_eq!(row(&h, "carpentry").unwrap().mark, "New");
    there(h.screen_mut::<Shell>()).ui_mut().page = PageRef::Page("carpentry".to_owned());
    h.wait(0.1);
    // Upgrading opened with it: each keeps its mark until it is looked at.
    let marked = |h: &H| {
        let tabs = view(h).page.tabs().to_vec();
        let new = tabs
            .into_iter()
            .enumerate()
            .filter(|(_, t)| t.mark == "New");
        new.map(|(n, t)| (u32::try_from(n).unwrap(), t.id))
            .collect::<Vec<_>>()
    };
    let new = marked(&h);
    let ids: Vec<&str> = new.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["joinery", "improve"]);
    click_hit(&mut h, widget::TAB, new[0].0);
    h.wait(0.1);
    assert_eq!(marked(&h), [new[1].clone()]);
    assert_eq!(row(&h, "carpentry").unwrap().mark, "New");
    click_hit(&mut h, widget::TAB, new[1].0);
    h.wait(0.1);
    assert_eq!(marked(&h).len(), 0);
    assert_eq!(row(&h, "carpentry").unwrap().mark, "");
    // A save of 0.6.0 knows no tabs: those open there are no news.
    let sim = &shell(&h).session().sim;
    let old = game::shell::news::News::read("page.carpentry,skill.carpentry;", sim);
    assert!(old.text().contains("tab.carpentry.joinery"));
    assert!(old.text().ends_with(';'), "{}", old.text());
}

/// Stone cutting was a skill of the Masonry page (ticket 0696). Who knew only
/// that one is not told of Masonry as something new.
#[test]
fn a_skill_known_by_its_old_name_is_no_news() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    learn(&mut h, "mining", 7);
    learn(&mut h, "digging", 5);
    let sim = &shell(&h).session().sim;
    let read = |text: &str| game::shell::news::News::read(text, sim).text();
    let known = read("page.masonry,skill.stone_cutting;");
    assert!(known.contains("skill.masonry"), "{known}");
    assert!(!known.contains("skill.stone_cutting"), "{known}");
    assert!(known.contains("tab.masonry.stone_cutting"), "{known}");
    assert!(known.ends_with(';'), "{known}");
    // Baking, of the Cooking page (ticket 0705).
    let baker = read("page.cooking,skill.baking;");
    assert!(baker.contains("skill.cooking"), "{baker}");
    assert!(!baker.contains("skill.baking"), "{baker}");
    assert!(baker.ends_with(';'), "{baker}");
    let fresh = read("page.masonry,skill.stone_cutting;skill.stone_cutting");
    assert!(fresh.ends_with(";skill.masonry"), "{fresh}");
}

/// Stone cutting is Masonry work on a tab of its own (ticket 0696): it opens with the
/// stone, is marked until it is looked at, and has the chisel at the page's head.
#[test]
fn the_stone_cutting_tab_of_masonry_opens_with_the_stone() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    learn(&mut h, "digging", 5);
    h.wait(1.0);
    there(h.screen_mut::<Shell>()).ui_mut().page = PageRef::Page("masonry".to_owned());
    h.wait(0.1);
    let cut = |h: &H| {
        let v = view(h);
        let mut tabs = v.page.tabs().iter().enumerate();
        let (n, tab) = there(tabs.find(|(_, t)| t.id == "stone_cutting"));
        (
            u32::try_from(n).unwrap(),
            tab.closed.clone(),
            tab.mark.clone(),
        )
    };
    assert_eq!(cut(&h).1.as_deref(), Some("Opens at Mining 7"));
    learn(&mut h, "mining", 7);
    h.wait(1.0);
    let (n, closed, mark) = cut(&h);
    assert_eq!((closed, mark.as_str()), (None, "New"));
    click_hit(&mut h, widget::TAB, n);
    h.wait(0.1);
    assert_eq!(cut(&h).2, "");
    let head = view(&h).header;
    assert_eq!(head.title, "Masonry");
    let tool = there(head.tool);
    assert!(format!("{tool:?}").contains("chisel"), "{tool:?}");
}

/// Herb picking was a skill of the Foraging page (ticket 0714): it is no news under the
/// name of Foraging, and its tab has the sickle at the page's head, the other none.
#[test]
fn the_herbs_tab_is_foraging_with_a_sickle() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    let sim = &shell(&h).session().sim;
    let read = game::shell::news::News::read("page.foraging,skill.herb_picking;", sim);
    let known = read.text();
    assert!(known.contains("skill.foraging"), "{known}");
    assert!(!known.contains("herb_picking"), "{known}");
    assert!(known.ends_with(';'), "{known}");
    learn(&mut h, "foraging", 5);
    there(h.screen_mut::<Shell>()).ui_mut().page = PageRef::Page("foraging".to_owned());
    h.wait(0.1);
    for (n, id, sickle) in [(1, "herbs", true), (0, "forage", false)] {
        click_hit(&mut h, widget::TAB, n);
        h.wait(0.1);
        let v = view(&h);
        let tab = there(v.page.tabs().get(n as usize));
        assert_eq!((&*tab.id, &tab.closed), (id, &None));
        assert_eq!(v.header.title, "Foraging");
        let tool = format!("{:?}", v.header.tool);
        assert_eq!(tool.contains("sickle"), sickle, "{id}: {tool}");
    }
}

#[test]
fn a_page_that_opens_is_marked_and_what_opens_at_once_is_one_toast() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    assert!(row(&h, "tailoring").unwrap().locked.is_some());
    learn(&mut h, "foraging", 5);
    h.wait(1.0);
    assert_eq!(told(&h), ["Tailoring"]);
    let tailoring = row(&h, "tailoring").unwrap();
    assert_eq!(tailoring.mark, "New");
    learn(&mut h, "foraging", 6);
    learn(&mut h, "carpentry", 10);
    learn(&mut h, "digging", 5);
    h.wait(1.0);
    let v = view(&h);
    let all = v.toasts.iter().filter(|t| !t.lines.is_empty());
    let all: Vec<&str> = all.map(|t| t.text.as_str()).collect();
    assert!(all.iter().any(|t| t.starts_with("New: ")), "{all:?}");
    // The place of a page is its own.
    h.screen_mut::<Shell>().unwrap().ui_mut().page = PageRef::Page("tailoring".to_owned());
    h.wait(0.1);
    assert_eq!(row(&h, "tailoring").unwrap().mark, "");
    assert_eq!(row(&h, "alchemy").unwrap().mark, "New");
}

#[test]
fn what_was_told_is_in_the_save_and_an_old_save_is_told_nothing() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    learn(&mut h, "foraging", 6);
    h.wait(1.0);
    let shell_ = h.screen_mut::<Shell>().unwrap();
    let write = shell_.prepare_save(None, Run::Open);
    let content = shell_.session().sim.content.clone();
    let load = |text: &str| {
        let loaded = game::session::Session::load(content.clone(), text, None);
        let (session, _) = loaded.unwrap_or_else(|e| panic!("{e:?}"));
        Shell::new(session)
    };
    let back = load(&write.text);
    assert_eq!(back.ui().news.text(), shell_.ui().news.text());
    assert!(back.ui().news.text().contains("page.alchemy"));
    // A save from before: all that is open is known.
    let file = rules::save::SaveFile::read(&write.text).unwrap().0;
    let old = rules::save::SaveFile {
        opened: String::new(),
        ..file
    };
    let old = load(&old.to_text());
    let ctx = h.ctx();
    let sim = &old.session().sim;
    let text = game::text::Text::over(ctx, &sim.content.text);
    let mut news = old.ui().news.clone();
    assert_eq!(news.look(sim, None, &text), []);
}

#[test]
fn the_away_report_lists_what_opened() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    learn(&mut h, "foraging", 4);
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    let (skill, _) = sim.content.skills.find("foraging").unwrap();
    sim.world.skills[usize::from(skill.0)] = Pts(4_990_000);
    let mut herbs = sim.content.actions_of_skill[&skill].iter().copied();
    let herb = |a| sim.content.actions.get(a).tab.as_deref() == Some("herbs");
    let action = herbs.find(|&a| herb(a) && sim.unlocked(a)).unwrap();
    let until = Until::Forever;
    let start = Command::Start {
        action,
        target: None,
        until,
    };
    run(&mut h, &start);
    run(&mut h, &Command::Away { seconds: 3_600 });
    h.wait(5.0);
    let v = view(&h);
    let Some(ModalBody::Away(away)) = v.modal.map(|m| m.body) else {
        panic!("no report");
    };
    let opened = away.sections.iter().find(|s| s.id == "opened").unwrap();
    assert!(opened.rows.iter().any(|r| r.name == "Tailoring"));
    assert!(told(&h).is_empty(), "the report has the news");
    assert_eq!(row(&h, "tailoring").unwrap().mark, "New");
}

#[test]
fn what_is_closed_says_what_opens_it() {
    let mut h = alone();
    if !has_trades(&h) {
        return;
    }
    let shell_ = h.screen_mut::<Shell>().unwrap();
    shell_.ui_mut().page = PageRef::Page("carpentry".to_owned());
    h.wait(0.1);
    let v = view(&h);
    let tabs = v.page.tabs();
    let joinery = tabs.iter().position(|t| t.id == "joinery").unwrap();
    assert_eq!(
        tabs[joinery].closed.as_deref(),
        Some("Opens at Carpentry 8")
    );
    // The pointer on it says so.
    let (x, y) = super::hit_px(&h, widget::TAB, u32::try_from(joinery).unwrap()).unwrap();
    h.point(x, y);
    h.wait(0.1);
    assert_eq!(view(&h).hint, "Opens at Carpentry 8");
    // The tree has every skill there is work for, and what opens it.
    let shell_ = h.screen_mut::<Shell>().unwrap();
    let page = PageRef::Page("character".to_owned());
    shell_.ui_mut().page = page.clone();
    shell_.ui_mut().tabs.insert(page, 1);
    h.wait(0.1);
    let PageView::Character(tree) = view(&h).page else {
        panic!("no tree");
    };
    let game::pages::character::CharacterBody::Tree(rows) = tree.body else {
        panic!("no tree");
    };
    let opens = |id: &str| rows.iter().find(|r| r.id == id).unwrap().opens.clone();
    assert_eq!(opens("bowcraft").as_deref(), Some("Opens at Carpentry 10"));
    let healing = "Opens at Foraging 9 and Alchemy 3";
    assert_eq!(opens("healing").as_deref(), Some(healing));
    assert_eq!(opens("carpentry"), None);
    // Every skill that can be worked at all is open or says what opens it.
    let sim = &shell(&h).session().sim;
    for row in &rows {
        let (id, _) = sim.content.skills.find(&row.id).unwrap();
        let Some(work) = sim.content.actions_of_skill.get(&id) else {
            continue;
        };
        let open = work.iter().any(|&a| sim.unlocked(a));
        assert!(open || row.opens.is_some(), "{}", row.id);
    }
}

#[test]
fn what_opens_is_told_in_a_line_that_fits_its_toast() {
    let h = in_the_world();
    let content = &shell(&h).session().sim.content;
    let mut told = 0;
    for (id, def) in content.skills.iter() {
        let about = content.text.get(&format!("skill.{}.about", def.id));
        if !content.actions_of_skill.contains_key(&id) {
            continue;
        }
        let about = about.unwrap_or_else(|| panic!("{} says nothing", def.id));
        assert!(about.len() <= 48, "{}: {about}", def.id);
        told += 1;
    }
    let pages = content.pages.iter();
    for (_, page) in pages {
        let about = content.text.get(&format!("page.{}.about", page.id));
        assert!(about.is_none_or(|a| a.len() <= 48), "{}", page.id);
    }
    assert!(told >= 5, "{told}");
}

/// A great beast that turned up while the game runs: its toast stays until it is
/// read, a click on it goes to the beasts' tab, and Combat is marked until then.
#[test]
fn a_great_beast_is_told_of_until_it_is_looked_at() {
    let mut h = alone();
    learn(&mut h, "fighting", 30);
    h.wait(1.0);
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    let next = sim.world.hunt.uniques.next_at;
    if next.0 == 0 {
        // The public files have no great beast.
        return;
    }
    sim.world.hunt.uniques.next_at = sim.world.now.plus(60);
    let beast = |h: &H| {
        let mut toasts = view(h).toasts.into_iter();
        toasts.position(|t| t.text.starts_with("Great beast: "))
    };
    assert_eq!(beast(&h), None);
    h.wait(2.0);
    assert!(beast(&h).is_some());
    h.wait(30.0);
    let at = beast(&h).expect("it stays");
    let here = view(&h).toasts[at].lines[0].clone();
    assert!(["Wildwood", "The Fen"].contains(&here.as_str()), "{here}");
    // The group of that name comes before the page.
    let mark = |h: &H| {
        let rows = view(h).sidebar.rows;
        there(rows.into_iter().rfind(|r| r.id == "combat")).mark
    };
    assert_eq!(mark(&h), "New");
    click_hit(&mut h, widget::TOAST, u32::try_from(at).unwrap());
    h.wait(0.1);
    let v = view(&h);
    let PageView::Beasts(page) = &v.page else {
        panic!("not there");
    };
    assert_eq!(there(page.here.as_ref()).place, here);
    assert_eq!(beast(&h), None);
    assert_eq!(mark(&h), "");
    // The log has it, once.
    let log = &shell(&h).ui().toasts.log;
    let lines = log.iter().filter(|e| matches!(e.part, Part::Beast(..)));
    assert_eq!(lines.count(), 1);
    // One the player comes upon alone leaves no toast behind either.
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    sim.world.hunt.uniques.here = None;
    sim.world.hunt.uniques.next_at = sim.world.now.plus(1);
    h.wait(2.0);
    assert_eq!(beast(&h), None, "it is looked at already");
    // One that is gone unread takes its toast with it.
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.ui_mut().page = PageRef::Bank;
    let sim = &mut shell.session_mut().sim;
    sim.world.hunt.uniques.here = None;
    sim.world.hunt.uniques.next_at = sim.world.now.plus(1);
    h.wait(2.0);
    assert!(beast(&h).is_some());
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    sim.world.now = sim.world.now.plus(80 * 216_000);
    h.wait(1.0);
    assert_eq!(beast(&h), None);
    assert_eq!(mark(&h), "");
}

/// The away report says that one turned up, and how long it stays.
#[test]
fn the_away_report_tells_of_a_great_beast() {
    let mut h = alone();
    learn(&mut h, "fighting", 30);
    h.wait(0.1);
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    if sim.world.hunt.uniques.next_at.0 == 0 {
        return;
    }
    sim.world.hunt.uniques.next_at = sim.world.now.plus(3_600);
    run(&mut h, &Command::Away { seconds: 3_600 });
    h.wait(5.0);
    let Some(ModalBody::Away(away)) = view(&h).modal.map(|m| m.body) else {
        panic!("no report");
    };
    let line = away.summary.iter().find(|l| l.contains("Grey Matriarch"));
    let line = line.unwrap_or_else(|| panic!("{:?}", away.summary));
    assert!(line.ends_with("for about 3 days."), "{line}");
    // Fields nobody has touched want no seed.
    let seed = away.summary.iter().find(|l| l.contains("seed"));
    assert_eq!(seed, None);
}
