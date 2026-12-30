//! Lessons (ticket 0698): what they cost, what they give wherever a skill
//! rises, and that a save never loses one.

use std::sync::Arc;

use rules::content::fixtures::TINY;
use rules::content::kinds::shop::Give;
use rules::content::{Content, ContentFile};
use rules::fed::{self, From};
use rules::save::{self, LoadNotes, SaveFile, SaveMeta};
use rules::shop::{ShopCmd, bought, left, price_at, total_price};
use rules::state::Until;
use rules::units::{Coins, Mult, Pts, Ql};
use rules::work::gain;
use rules::{Command, Refusal, ShopId, Sim, SkillId, lessons};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const SCHOOL: &str = r#"(
    shops: [(id: "school", sort: 5, lessons: (price: "500.00c", growth: "135%", most: 10, level: "50", gain: "2%"))],
    text: { "shop.school": "School" },
)"#;

/// What all ten of a skill cost.
const ALL: u64 = 27_299;

fn content_of(tiny: &str) -> Arc<Content> {
    let files = [("tiny.ron", tiny), ("school.ron", SCHOOL)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

fn content() -> Arc<Content> {
    content_of(TINY)
}

fn there<T>(it: Option<T>) -> T {
    it.unwrap_or_else(|| panic!("it isn't there"))
}

fn skill(content: &Content, id: &str) -> SkillId {
    let found = content.skills.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// A world with every skill at `level` and `coins`.
fn at(content: &Arc<Content>, level: u32, coins: u64) -> Sim {
    let mut sim = Sim::new(content.clone(), 5);
    sim.world.skills.fill(Pts::points(level));
    sim.world.coins = Coins(coins);
    sim
}

/// The offer of `id`'s lessons.
fn place(content: &Content, id: &str) -> (ShopId, u16) {
    let (shop, def) = there(content.shops.find("school"));
    let own = skill(content, id);
    let mut offers = def.offers.iter();
    let at = there(offers.position(|o| o.give == Give::Lesson(own)));
    (shop, there(u16::try_from(at).ok()))
}

fn learn(sim: &mut Sim, id: &str, count: u32) -> Result<(), Refusal> {
    let (shop, offer) = place(&sim.content, id);
    let buy = ShopCmd::Buy { shop, offer, count };
    sim.apply(&Command::Shop(buy)).map(|_| ())
}

fn run(sim: &mut Sim, command: &Command) {
    sim.apply(command)
        .unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
}

fn start(sim: &mut Sim, id: &str) {
    let (action, _) = there(sim.content.actions.find(id));
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    run(sim, &start);
}

#[test]
fn every_skill_that_can_rise_has_ten_at_a_growing_price() {
    let content = content();
    let (shop, def) = content.shops.find("school").unwrap();
    let own: Vec<_> = def.offers.iter().map(|o| o.give.clone()).collect();
    let can = lessons::can_rise(&content);
    assert_eq!(own.len(), can.len());
    assert!(can.iter().all(|&s| own.contains(&Give::Lesson(s))));
    let mut sim = at(&content, 50, ALL);
    let (_, n) = place(&content, "carpentry");
    let offer = &def.offers[usize::from(n)];
    let first: Vec<u64> = (0..4).map(|n| price_at(offer, n).0).collect();
    assert_eq!(first, [50_000, 67_500, 91_125, 123_018]);
    assert_eq!(total_price(offer, 0, 10), Coins(ALL));
    for n in 0..10 {
        assert_eq!(bought(&sim.world, shop, n16(&content), offer), n);
        assert_eq!(learn(&mut sim, "carpentry", 1), Ok(()));
    }
    assert_eq!(sim.world.coins, Coins(0));
    let own = skill(&content, "carpentry");
    assert_eq!(lessons::share(&content, &sim.world, own), Mult(2_000));
    assert_eq!(sim.world.lessons.learned.len(), 1, "of no other skill");
    sim.world.coins = Coins(u64::MAX);
    let no_more = Err(Refusal::Rule(lessons::REFUSED_NO_MORE));
    assert_eq!(learn(&mut sim, "carpentry", 1), no_more);
}

/// The place of carpentry's.
fn n16(content: &Content) -> u16 {
    place(content, "carpentry").1
}

#[test]
fn a_lesson_waits_for_its_level_and_its_price_and_a_finished_skill_has_none() {
    let content = content();
    let mut young = at(&content, 100, ALL);
    let own = skill(&content, "carpentry");
    young.world.skills[usize::from(own.0)] = Pts(Pts::points(50).0 - 1);
    let hash = young.hash();
    let why = learn(&mut young, "carpentry", 1);
    assert!(matches!(why, Err(Refusal::Locked(_))), "{why:?}");
    let mut poor = at(&content, 50, ALL - 1);
    let need = Coins(ALL);
    let why = learn(&mut poor, "carpentry", 10);
    assert_eq!(why, Err(Refusal::NotEnoughCoins { need }));
    assert_eq!(poor.world.coins, Coins(ALL - 1));
    let mut done = at(&content, 100, ALL);
    let why = learn(&mut done, "carpentry", 1);
    assert_eq!(why, Err(Refusal::Rule(lessons::REFUSED_NO_MORE)));
    let (_, def) = content.shops.find("school").unwrap();
    assert_eq!(left(&done.world, &def.offers[0], 3), Some(0));
    assert_eq!(young.hash(), hash, "a refusal changes nothing");
}

/// What each skill gained in ten minutes of `begin`, with `n` lessons in every
/// skill. The levels are set back each second, to weigh like with like.
fn gained(n: u32, level: u32, begin: impl Fn(&mut Sim)) -> Vec<u64> {
    let content = content();
    let mut sim = at(&content, level, 0);
    let skills = sim.world.skills.clone();
    let all = content.skills.iter().map(|(id, _)| (id, n));
    sim.world.lessons.learned.extend(all.filter(|_| n > 0));
    begin(&mut sim);
    let mut sums = vec![0; skills.len()];
    for _ in 0..600 {
        run(&mut sim, &Command::Advance { steps: 60 });
        for (sum, (now, was)) in sums.iter_mut().zip(sim.world.skills.iter().zip(&skills)) {
            *sum += u64::from(now.0 - was.0);
        }
        sim.world.skills.clone_from(&skills);
    }
    sums
}

#[test]
fn work_and_fights_bring_a_fifth_more_of_all_they_raise_with_ten() {
    let fight = |sim: &mut Sim| {
        let (area, _) = sim.content.areas.find("edge").unwrap();
        let creature = None;
        let engage = rules::combat::FightCmd::Engage { area, creature };
        run(sim, &Command::Fight(engage));
    };
    let fell = |sim: &mut Sim| start(sim, "fell_birch");
    // A child's share for its parent counts the parent's lessons.
    let saw = |sim: &mut Sim| {
        let (log, _) = sim.content.items.find("log_birch").unwrap();
        let content = sim.content.clone();
        sim.world.grant(&content, log, 10_000, Ql(50 * Ql::SCALE));
        start(sim, "saw_plank_birch");
    };
    let runs = [
        (1, gained(0, 51, fell), gained(10, 51, fell)),
        (2, gained(0, 51, saw), gained(10, 51, saw)),
        (2, gained(0, 51, fight), gained(10, 51, fight)),
    ];
    for (what, bare, taught) in runs {
        let raised = bare.iter().filter(|&&n| n > 0).count();
        assert_eq!(raised, what, "{bare:?}");
        for (bare, taught) in bare.iter().zip(&taught) {
            // Each second is rounded alone here, by a point at most.
            let want = bare * 12 / 10;
            assert!(taught.abs_diff(want) <= 600, "{what}: {taught}, {want}");
        }
    }
}

#[test]
fn what_is_told_is_what_is_paid() {
    let content = content();
    let own = skill(&content, "woodcutting");
    let mut sim = at(&content, 60, ALL);
    let (fell, _) = content.actions.find("fell_birch").unwrap();
    let bare = sim.plan(fell, None).unwrap();
    assert_eq!(fed::parts(&content, &sim.world, own), []);
    learn(&mut sim, "woodcutting", 7).unwrap();
    let plan = sim.plan(fell, None).unwrap();
    assert_eq!(plan.gain, bare.gain, "an attempt's own is as it was");
    let want = u64::from(bare.gain_per_hour.0) * 114 / 100;
    assert_eq!(u64::from(plan.gain_per_hour.0), want);
    let hourly = |s| gain::hourly(&content, &sim.world, &plan, s).0;
    assert_eq!(hourly(own), plan.gain_per_hour.0);
    assert_eq!(
        fed::parts(&content, &sim.world, own),
        [(From::Lessons, 1_400)]
    );
    assert_eq!(fed::whole(&content, &sim.world, own), Mult(11_400));
    let other = skill(&content, "carpentry");
    assert_eq!(fed::whole(&content, &sim.world, other), Mult::ONE);
    // With Rested they multiply: 1.5 x 1.14.
    sim.world.buffs.rested = 1_000_000_000;
    assert_eq!(fed::whole(&content, &sim.world, own), Mult(17_100));
}

#[test]
fn away_counts_them_as_the_screen_does() {
    let content = content();
    let two_hours = |away: bool| {
        let mut sim = at(&content, 50, 4 * ALL);
        learn(&mut sim, "woodcutting", 10).unwrap();
        learn(&mut sim, "hatchet", 3).unwrap();
        start(&mut sim, "fell_birch");
        if away {
            run(&mut sim, &Command::Away { seconds: 7_200 });
            while sim.world.away.is_some() {
                run(&mut sim, &Command::CatchUp { steps: 36_000 });
            }
        } else {
            for _ in 0..720 {
                run(&mut sim, &Command::Advance { steps: 600 });
            }
        }
        sim.world.skills
    };
    assert_eq!(two_hours(true), two_hours(false));
}

fn text_of(sim: &Sim) -> String {
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    save::to_text(sim, &made, &SaveMeta::default())
}

fn load(content: &Arc<Content>, text: &str) -> (Sim, SaveMeta, LoadNotes) {
    save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn a_save_keeps_them_and_one_without_any_is_as_it_was() {
    let content = content();
    let mut sim = at(&content, 50, ALL);
    let old = text_of(&sim);
    assert!(!old.contains("lessons"), "nothing new in an old save");
    assert_eq!(load(&content, &old).0.world, sim.world);
    learn(&mut sim, "woodcutting", 4).unwrap();
    let (back, _, notes) = load(&content, &text_of(&sim));
    assert_eq!(back.world, sim.world);
    assert_eq!(notes, LoadNotes::default());
}

/// Two skills that became one: the higher count stays and the price of the
/// other is paid back, once. A skill that is not there keeps its lessons for the
/// build that has it again.
#[test]
fn a_joined_skill_keeps_the_most_and_pays_the_others_back() {
    let old = content();
    let rename = "renames: [(kind: Skill, from: \"joinery\", to: \"carpentry\")],\n    tuning: [";
    let new = content_of(&TINY.replacen("tuning: [", rename, 1));
    for (joinery, carpentry) in [(3, 7), (7, 3), (0, 7), (7, 0)] {
        let made = Made::new("tests", ContentHash(old.fingerprint));
        let sim = at(&old, 60, 1_000);
        let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
        for (name, n) in [
            ("joinery", joinery),
            ("carpentry", carpentry),
            ("juggling", 2),
        ] {
            file.world.lessons.insert(name.to_owned(), n);
        }
        let (sim, meta, notes) = load(&new, &file.to_text());
        let own = skill(&new, "carpentry");
        assert_eq!(sim.world.lessons.count(own), 7);
        let (shop, n) = place(&new, "carpentry");
        let offer = &new.shops.get(shop).offers[usize::from(n)];
        let paid = total_price(offer, 0, joinery.min(carpentry));
        assert_eq!(notes.lessons, paid);
        assert_eq!(sim.world.coins, Coins(1_000 + paid.0));
        assert_eq!(
            meta.orphans.get("lesson:juggling").map(String::as_str),
            Some("2")
        );
        let made = Made::new("tests", ContentHash(new.fingerprint));
        let (back, _, notes) = load(&new, &save::to_text(&sim, &made, &meta));
        assert_eq!(back.world, sim.world, "not paid twice");
        assert_eq!(notes.lessons, Coins(0));
        // The build that knows it has them again.
        let text = save::to_text(&sim, &made, &meta);
        let juggler = TINY
            .replace("carpentry", "juggling")
            .replace("Carpentry", "Juggling");
        let juggler = content_of(&juggler);
        let (back, ..) = load(&juggler, &text);
        let own = skill(&juggler, "juggling");
        assert_eq!(back.world.lessons.count(own), 2);
    }
}

/// A skill that was cut (ticket 0715): the price of its lessons is paid back once and nothing
/// of them is kept, also where an earlier build had set them aside.
#[test]
fn a_skill_that_was_cut_pays_its_lessons_back_once() {
    let old = content();
    let new = content_of(&TINY.replacen("text: {", "text: { \"was.juggling\": \"Juggling\",", 1));
    let (shop, n) = place(&new, "carpentry");
    let offer = &new.shops.get(shop).offers[usize::from(n)];
    let paid = total_price(offer, 0, 4);
    for set_aside in [false, true] {
        let made = Made::new("tests", ContentHash(old.fingerprint));
        let sim = at(&old, 60, 1_000);
        let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
        if set_aside {
            let row = ("lesson:juggling".to_owned(), "4".to_owned());
            file.orphans.extend([row]);
        } else {
            file.world.lessons.insert("juggling".to_owned(), 4);
        }
        let (sim, meta, notes) = load(&new, &file.to_text());
        assert_eq!(notes.lessons, paid);
        assert_eq!(sim.world.coins, Coins(1_000 + paid.0));
        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        let made = Made::new("tests", ContentHash(new.fingerprint));
        let (back, _, notes) = load(&new, &save::to_text(&sim, &made, &meta));
        assert_eq!(back.world, sim.world, "not paid twice");
        assert_eq!(notes.lessons, Coins(0));
    }
}
