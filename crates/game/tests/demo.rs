//! The slice played as a player plays it (ticket 0601): one world, from
//! New game to Continue the next day, by clicks on what the frame shows,
//! with a wall clock the test moves. A test program of its own, because
//! the clock is the whole process's ([`clock::install`]).
//!
//! What a click lands on is read from the frame's hits, and what came of
//! it from the shell's view and world.

use std::sync::atomic::Ordering;

use game::clock::{self, FixedClock, WallClock};
use game::pages::bank::{BankView, SlotView};
use game::pages::cards::CardView;
use game::pages::shop::BUY;
use game::pages::workbench::RecipeDetail;
use game::session::saves;
use game::shell::Shell;
use game::shell::modal::hit;
use game::shell::pause::{PauseChoice, PauseMenu};
use game::shell::scroll::{Bar, Part, item as arrow};
use game::skin::widget;
use game::title::Title;
use game::view::header::{MENU, STOP};
use game::view::sidebar::RowKind;
use game::view::{ModalBody, PageView, ShellView};
use rules::state::Activity;
use rules::units::Ql;
use rules::{Holding, Sim, bundle};
use shuyi::prelude::test::Harness;
use shuyi::ui::frame::WidgetKey;
use shuyi::ui::profiles::{ProfileId, ProfileStore};

/// The game in the Harness.
type H = Harness<game::Data>;

/// The wall clock of this program: every test reads this one, so there is
/// one test.
static CLOCK: FixedClock = FixedClock(std::sync::atomic::AtomicU64::new(1_800_000_000_000));

/// [`CLOCK`], as the game takes it.
#[derive(Debug)]
struct Wall;

impl WallClock for Wall {
    fn now_ms(&self) -> u64 {
        CLOCK.0.load(Ordering::Relaxed)
    }
}

/// `found`, or a panic saying there is no `what`.
fn some<T>(found: Option<T>, what: &str) -> T {
    found.unwrap_or_else(|| panic!("no {what}"))
}

/// The place of a row, as a hit's item.
fn item(place: Option<usize>, what: &str) -> u32 {
    some(place.and_then(|n| u32::try_from(n).ok()), what)
}

/// The world, seen through its frames.
struct Player {
    h: H,
}

impl Player {
    /// The shell.
    fn shell(&self) -> &Shell {
        let shell = self.h.screen::<Shell>();
        shell.unwrap_or_else(|| panic!("no shell: {:?}", self.h.screens()))
    }

    /// What the frame shows.
    fn view(&self) -> &ShellView {
        self.shell().view()
    }

    /// The world.
    fn sim(&self) -> &Sim {
        &self.shell().session().sim
    }

    /// How many of item `id` are held.
    fn held(&self, id: &str) -> u64 {
        let sim = self.sim();
        let item = sim.content.items.names.get(id);
        let item = item.unwrap_or_else(|| panic!("no item {id}"));
        let bank = &sim.world.bank;
        let stacks = bank.stacks.iter().filter(|(k, _)| k.item == item);
        let single = bank.instances.values().filter(|i| i.item == item).count();
        stacks.map(|(_, s)| s.count).sum::<u64>() + single as u64
    }

    /// The whole coins and irons held, in irons.
    fn coins(&self) -> u64 {
        self.sim().world.coins.0
    }

    /// Clicks `on`'s `item`, where the frame shows it.
    fn click(&mut self, on: WidgetKey, item: u32) {
        let (x, y) = self.place(on, item);
        self.h.click(x, y);
    }

    /// The middle of the topmost hit of `on`'s `item`.
    fn place(&self, on: WidgetKey, item: u32) -> (i32, i32) {
        let hits = self.h.game().buffer().hits().iter();
        let hit = hits.rev().find(|h| h.widget == on && h.item == item);
        let hit = hit.unwrap_or_else(|| panic!("no {on:?} {item} to click"));
        (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2)
    }

    /// `seconds` of the wall clock go by, a frame a second.
    fn wait(&mut self, seconds: u32) {
        for _ in 0..seconds {
            CLOCK.advance(1_000);
            self.h.steps(1);
        }
    }

    /// Waits until `done`, at most `most` seconds.
    fn until(&mut self, what: &str, most: u32, done: impl Fn(&Player) -> bool) {
        for _ in 0..most {
            if done(self) {
                return;
            }
            self.wait(1);
        }
        let header = &self.view().header;
        panic!(
            "{what}: not in {most}s; {:?} {:?}",
            header.active, header.idle
        );
    }

    /// Opens a page by its row of the sidebar.
    fn open(&mut self, page: &str) {
        let rows = &self.view().sidebar.rows;
        let is = |r: &game::view::sidebar::SidebarRow| r.id == page && r.kind != RowKind::Group;
        let row = item(rows.iter().position(is), page);
        // Under the guide's note the list scrolls.
        for part in [Part::Down, Part::Up] {
            for _ in 0..40 {
                let hits = self.h.game().buffer().hits();
                let seen = |on, i| hits.iter().any(|h| h.widget == on && h.item == i);
                let arrow = arrow(Bar::Sidebar, part);
                if seen(widget::SIDEBAR, row) || !seen(widget::SCROLL, arrow) {
                    break;
                }
                // Its frames take their time.
                CLOCK.advance(50);
                self.click(widget::SCROLL, arrow);
            }
        }
        self.click(widget::SIDEBAR, row);
        assert_eq!(self.view().header.page, page);
    }

    /// Starts the card of `action` on `page`.
    fn gather(&mut self, page: &str, action: &str) {
        self.open(page);
        let PageView::Cards(cards) = &self.view().page else {
            panic!("{page} has no cards")
        };
        let card = cards.cards.iter().position(|c| c.action == action);
        // A vein found at the rock is mined by itself.
        let mines = |c: &CardView| c.active && c.action.starts_with("mine_");
        if action == "mine_rock" && cards.cards.iter().any(mines) {
            return;
        }
        // A click on the one running would stop it.
        if !cards.cards[some(card, action)].active {
            self.click(widget::CARD, item(card, action));
        }
        let active = self.view().header.active.as_ref();
        let active = active.unwrap_or_else(|| panic!("{action} didn't start"));
        assert_eq!(active.action.as_deref(), Some(action));
    }

    /// The recipe picked on the workbench shown.
    fn recipe(&self) -> &RecipeDetail {
        let PageView::Workbench(bench) = &self.view().page else {
            panic!("no workbench")
        };
        some(bench.detail.as_deref(), "recipe picked")
    }

    /// Picks `action` on tab `tab` of the workbench `page`, and starts it;
    /// or says what it lacks, as its sheet does.
    fn craft(&mut self, page: &str, tab: u32, action: &str) -> Option<String> {
        self.open(page);
        self.click(widget::TAB, tab);
        let PageView::Workbench(bench) = &self.view().page else {
            panic!("{page} has no workbench")
        };
        let row = bench.recipes.iter().position(|r| r.action == action);
        self.click(widget::RECIPE, item(row, action));
        assert_eq!(self.recipe().action, action);
        if !self.recipe().active {
            self.click(widget::BUTTON, 0);
        }
        if self.recipe().active {
            return None;
        }
        let lacks = self.recipe().inputs.iter().find(|line| line.missing);
        let lacks = lacks.unwrap_or_else(|| panic!("{action} didn't start, and lacks nothing"));
        Some(lacks.item.icon.id.clone())
    }

    /// The bank shown.
    fn bank(&self) -> &BankView {
        let PageView::Bank(bank) = &self.view().page else {
            panic!("not the bank")
        };
        bank
    }

    /// Chooses `choice` in the game's menu.
    fn menu(&mut self, choice: PauseChoice) {
        self.click(widget::HEADER, MENU);
        let choices = PauseMenu::choices(&self.h.ctx().platform);
        let row = choices.iter().position(|c| *c == choice);
        self.click(widget::MODAL, item(row, "such choice"));
    }

    /// Clicks the title's row that says the text of `key`.
    fn title(&mut self, key: &'static str) {
        let title = some(self.h.screen::<Title>(), "title");
        let view = title.view(self.h.ctx());
        let words = self.h.ctx().text(key);
        let row = view.labels.iter().position(|l| l == words);
        self.click(view.menu.widget, item(row, words));
    }
}

/// How to get more of an item.
#[derive(Clone, Copy)]
enum From {
    /// A card of a page.
    Card(&'static str, &'static str),
    /// A recipe of a page's tab.
    Bench(&'static str, u32, &'static str),
}

/// Where each thing of the slice's first chain comes from.
const SOURCES: [(&str, From); 9] = [
    ("log_birch", From::Card("woodcutting", "fell_birch")),
    ("ore_iron", From::Card("mining", "mine_rock")),
    ("lump_iron", From::Bench("smithing", 0, "smelt_iron")),
    ("nails", From::Bench("smithing", 1, "smith_nails")),
    (
        "hammer_head",
        From::Bench("smithing", 2, "smith_hammer_head"),
    ),
    ("shaft", From::Bench("carpentry", 0, "carve_shaft")),
    (
        "plank_birch",
        From::Bench("carpentry", 0, "saw_plank_birch"),
    ),
    (
        "small_crate",
        From::Bench("carpentry", 0, "make_small_crate"),
    ),
    ("hammer", From::Bench("smithing", 2, "assemble_hammer")),
];

/// Works until `count` of `id` are held; what the work runs out of, the
/// header says, and the player fetches a few of.
fn get(p: &mut Player, id: &str, count: u64) {
    for _ in 0..40 {
        if p.held(id) >= count {
            return;
        }
        let from = SOURCES.iter().find(|(item, _)| *item == id);
        let (_, from) = from.unwrap_or_else(|| panic!("no source of {id}"));
        let lacks = match *from {
            From::Card(page, action) => {
                p.gather(page, action);
                None
            }
            From::Bench(page, tab, action) => p.craft(page, tab, action),
        };
        if let Some(icon) = lacks {
            let lacks = icon.strip_prefix("item.").unwrap_or(&icon).to_owned();
            get(p, &lacks, 6);
            continue;
        }
        // A recipe that ends goes back to the last gathering.
        let went_back = |p: &Player| {
            let active = p.view().header.active.as_ref();
            let doing = active.and_then(|a| a.action.as_deref());
            matches!(*from, From::Bench(_, _, action) if doing.is_some_and(|a| a != action))
        };
        p.until(id, 3_600, |p| {
            p.held(id) >= count || p.view().header.active.is_none() || went_back(p)
        });
        if p.held(id) >= count {
            return;
        }
        if went_back(p) {
            assert!(!p.view().toasts.is_empty(), "nothing says so");
            // Its sheet says what it lacks.
            continue;
        }
        let said = p.view().header.stopped.clone();
        let said = said.unwrap_or_else(|| panic!("{id}: stopped, and nothing says why"));
        let missing = SOURCES.iter().find(|(item, _)| {
            let name = &p.sim().content.text[&format!("item.{item}")];
            // Some recipes take any plank, or any log or fuel.
            let any = match *item {
                "plank_birch" => said.contains("plank"),
                "log_birch" => said.contains("log") || said.contains("fuel"),
                _ => false,
            };
            any || said.contains(&name.to_lowercase())
        });
        let (missing, _) = missing.unwrap_or_else(|| panic!("{id}: {said}"));
        get(p, missing, 6);
    }
    panic!("never {count} {id}");
}

/// Makes a hammer from the ground up, then crates enough for a bundle.
fn make_a_hammer_and_a_crate(p: &mut Player) {
    p.gather("woodcutting", "fell_birch");
    // What is made shows as it is made.
    p.until("a log", 60, |p| p.held("log_birch") > 10);
    assert!(!p.view().toasts.is_empty(), "nothing says so");
    get(p, "log_birch", 40);
    get(p, "ore_iron", 12);
    get(p, "lump_iron", 6);
    get(p, "hammer_head", 1);
    get(p, "shaft", 1);
    let hammers = p.held("hammer");
    get(p, "hammer", hammers + 1);
    let carpentry = |p: &Player| {
        let skill = p.sim().content.skills.names.get("carpentry");
        p.sim().world.skill(some(skill, "carpentry")).whole()
    };
    let mut planks = 12;
    while carpentry(p) < 5 {
        get(p, "plank_birch", planks);
        planks += 6;
    }
    get(p, "nails", 8);
    // A bundle of a beginner's crates is about ten.
    get(p, "small_crate", 12);
    p.gather("woodcutting", "fell_birch");
    p.click(widget::HEADER, STOP);
    let header = &p.view().header;
    assert_eq!((&header.active, &header.stopped), (&None, &None));
}

/// Sells the crates in a bundle, as one pays less than a copper, and buys bank slots.
fn sell_and_buy(p: &mut Player) {
    p.open("bank");
    let slot_of = |p: &Player, id: &str| {
        let slots = &p.bank().slots;
        let at = slots.iter().position(|s| s.icon.id == format!("item.{id}"));
        item(at, id)
    };
    let before = p.coins();
    let (x, y) = p.place(widget::SLOT, slot_of(p, "small_crate"));
    p.h.right_click(x, y);
    assert!(p.bank().menu.is_some());
    let (of, _) = some(p.sim().content.items.find("small_crate"), "crate");
    let one = p.sim().world.bank.instances.of(of).next();
    let what = Holding::Instance(some(one, "a crate").0);
    let offer = some(bundle::offer(p.sim(), what), "an offer");
    assert!(offer.most() > 0, "{offer:?}");
    // Turn into bundle asks how many, all of them at first.
    p.click(widget::MODAL, 0);
    p.click(widget::MODAL, 5);
    assert_eq!(p.held("small_crate"), offer.loose % offer.size);
    let made = p.sim().world.bank.bundled(offer.key);
    assert_eq!(made, (offer.most(), offer.most() * offer.size));
    let packed = |s: &SlotView| s.bundles.is_some();
    let at = p.bank().slots.iter().position(packed);
    p.click(widget::SLOT, item(at, "the bundles"));
    // Sell all.
    p.click(widget::BUTTON, 2);
    assert_eq!(p.held("small_crate"), offer.loose % offer.size);
    let paid = p.coins() - before;
    assert!(paid > 0, "a crate is worth something");
    let sold = p.coins();
    p.open("shop");
    let PageView::Shop(shop) = &p.view().page else {
        panic!("not the shop")
    };
    let offer = shop.offers.iter().position(|o| o.icon.id == "page.bank");
    let price = shop.offers.iter().find(|o| o.icon.id == "page.bank");
    let price = price.map_or(0, |o| o.copper);
    let slots = p.sim().world.bank.slots;
    p.click(widget::OFFER, item(offer, "bank slots"));
    p.click(widget::MODAL, u32::from(BUY));
    assert_eq!(p.sim().world.bank.slots, slots + 8);
    assert_eq!(p.coins(), sold - price);
}

/// Kills a rat, steps back from the bear at the flee line and goes on by
/// itself, and falls to it when it stands over a player all but dead.
fn fight_flee_and_fall(p: &mut Player) {
    use game::pages::combat::target;
    p.open("combat");
    p.click(widget::CREATURE, target(0, 1));
    p.until("a kill", 600, |p| p.sim().world.stats.kills > 0);
    let rests = |p: &Player| matches!(&p.sim().world.activity, Activity::Fighting(f) if f.resting);
    let stands =
        |p: &Player| matches!(&p.sim().world.activity, Activity::Fighting(f) if f.foe.is_some());
    p.click(widget::CREATURE, target(0, 4));
    p.until("the bear wins", 900, rests);
    assert!(p.sim().world.body.wounds >= p.sim().content.tuning.combat.flee_at);
    let PageView::Combat(page) = &p.view().page else {
        panic!("not the fight")
    };
    let fight = some(page.fight.as_ref(), "fight");
    assert!(fight.rest.is_some(), "says how long it rests");
    // It heals by itself, and goes back in.
    p.until("healed", 900, stands);
    // No blow of the slice's foes reaches from the flee line to death, so
    // the wounds are put there by hand; a blow that misses is stepped back
    // from.
    let hurt = |p: &mut Player, wounds: Ql| {
        let shell = some(p.h.screen_mut::<Shell>(), "shell");
        shell.session_mut().sim.world.body.wounds = wounds;
    };
    let dead = |p: &Player| matches!(p.sim().world.activity, Activity::Dead { .. });
    let owned = |p: &Player| p.sim().world.bank.used(&p.sim().content);
    let had = owned(p);
    for _ in 0..20 {
        p.until("a foe", 900, stands);
        hurt(p, Ql(Ql::MAX.0 - 1));
        p.until("a blow", 120, |p| !stands(p));
        if dead(p) {
            break;
        }
        hurt(p, Ql::ZERO);
        p.click(widget::CREATURE, target(0, 4));
    }
    assert!(dead(p));
    let PageView::Combat(page) = &p.view().page else {
        panic!("not the fight")
    };
    assert!(page.dead.is_some() && !page.able, "{:?}", page.dead);
    p.click(widget::CREATURE, target(0, 1));
    assert!(dead(p), "nothing starts while out");
    p.until("up again", 70, |p| !dead(p));
    assert!(owned(p) >= had, "nothing is lost");
    // With 90 wounds, less what healed meanwhile: a fall is no quick way to heal.
    let wounds = p.sim().world.body.wounds;
    assert!((85..=90).contains(&(wounds.0 / Ql::SCALE)), "{wounds:?}");
    assert!(rests(p), "back in the fight, healing first");
    p.click(widget::BUTTON, game::pages::combat::FLEE);
    assert!(!rests(p));
}

/// The away report shown, closed by its Continue: its credited steps.
fn read_the_report(p: &mut Player) -> u64 {
    let modal = some(p.view().modal.as_ref(), "away report");
    let ModalBody::Away(away) = &modal.body else {
        panic!("{modal:?}")
    };
    let steps = away.simulated_steps;
    let made = away.sections.iter().find(|s| s.id == "got");
    assert!(made.is_some_and(|s| !s.rows.is_empty()), "{away:?}");
    p.click(widget::MODAL, 0);
    assert!(p.view().modal.is_none());
    steps
}

#[test]
fn a_player_plays_the_slice_leaves_quits_and_comes_back() {
    assert!(clock::install(Box::new(Wall)));
    let mut p = Player {
        h: game::game().harness(),
    };
    p.title("title.new_game");
    make_a_hammer_and_a_crate(&mut p);
    sell_and_buy(&mut p);
    fight_flee_and_fall(&mut p);

    // An hour with the window asleep: one frame, an hour later.
    let logs = p.held("log_birch");
    p.gather("woodcutting", "fell_birch");
    CLOCK.advance(3_600_000);
    p.h.steps(2);
    let credited = read_the_report(&mut p);
    // The frame before may have played a second ahead of the clock.
    assert!((3_599 * 60..=3_601 * 60).contains(&credited), "{credited}");
    assert!(p.held("log_birch") > logs + 100, "an hour of logs");

    // Save, by the menu, says so and stays; then quit.
    p.menu(PauseChoice::Save);
    let menu = p.h.screen::<PauseMenu>().expect("the menu stays");
    assert!(!menu.view(p.h.ctx()).failed);
    p.click(widget::MODAL, hit::CLOSE);
    p.menu(PauseChoice::Quit);
    assert!(p.h.quit_requested());
    let (at, coins) = (saves::head(&p.h.ctx().storage).unwrap(), p.coins());
    assert_eq!(at.doing.as_deref(), Some("fell_birch"));

    // The next evening, from the same disk.
    let disk = p.h.into_storage();
    CLOCK.advance(3 * 3_600_000);
    let mut h = game::game().harness();
    h.ctx_mut().storage = ProfileStore::new(disk, ProfileId::FIRST);
    h.steps(1);
    let mut p = Player { h };
    p.title("title.continue");
    p.h.steps(2);
    let credited = read_the_report(&mut p);
    assert!(
        (10_799 * 60..=10_801 * 60).contains(&credited),
        "{credited}"
    );
    assert_eq!(p.coins(), coins);
    assert!(p.sim().world.now.0 >= at.played_steps + credited);
    // And it goes on.
    p.wait(30);
    assert!(p.view().header.active.is_some());
}
