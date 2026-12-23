//! What wear comes to with the game's own content (ticket 0231): how little a
//! night's use takes, and that everything worn can be brought back.

use std::sync::Arc;

use rules::combat::FightCmd;
use rules::content::kinds::action::Input;
use rules::content::kinds::shop::Give;
use rules::settings::SettingCmd;
use rules::state::{Activity, ImproveStep, Rarity, Until};
use rules::{Command, Content, InstanceId, Pts, Ql, Sim, improve};
use shuyi::core::TurnRules;

fn content() -> Arc<Content> {
    match game::content_files::build(&game::game().bundle()) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    }
}

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

/// A world on `content` whose trades are all at `skill`, with tools and as
/// much of every material as it could use at quality `goods`, and an item of
/// `id` at quality `from`.
fn at(
    content: &Arc<Content>,
    seed: u64,
    (skill, goods): (u32, u32),
    id: &str,
    from: u32,
) -> (Sim, InstanceId) {
    let mut sim = Sim::new(content.clone(), seed);
    for name in ["smithing", "blacksmithing", "carpentry"] {
        let (id, _) = there(content.skills.find(name));
        sim.world.skills[usize::from(id.0)] = Pts::points(skill);
    }
    sim.world.bank.slots = 900;
    for held in sim.world.bank.instances.values_mut() {
        (held.ql, held.best) = (ql(goods), ql(goods));
    }
    for (_, profile) in content.improve.iter() {
        let steps = profile.steps.iter().filter_map(|s| match s.uses {
            ImproveStep::Material(tag) => Some(tag),
            ImproveStep::Tool(_) => None,
        });
        for tag in steps.chain([profile.restore]) {
            let item = content.items_with_tag[&tag][0];
            sim.world.bank.stacks.retain(|key, _| key.item != item);
            sim.world.bank.put(item, Rarity::Common, 90_000, ql(goods));
        }
    }
    let thing = InstanceId(sim.world.next_instance);
    let (item, _) = there(content.items.find(id));
    sim.world.grant(content, item, 1, ql(from));
    (sim, thing)
}

/// Every tool, weapon and shield, the crude ones too, has a craft that brings
/// it back to its best, with something to be had without a fight.
#[test]
fn everything_that_wears_can_be_brought_back() {
    let content = content();
    let made = content.actions.iter().flat_map(|(_, d)| d.gives(&content));
    let sold = content.shops.iter().flat_map(|(_, s)| &s.offers);
    let sold = sold.filter_map(|o| match o.give {
        Give::Item { item, .. } => Some(item),
        _ => None,
    });
    let had: Vec<_> = made.chain(sold).collect();
    let mut n = 0;
    for (item, def) in content.items.iter() {
        if def.tool.is_none() && def.equip.is_none() {
            assert!(def.improve.is_none(), "{} never wears", def.id);
            continue;
        }
        n += 1;
        assert!(improve::action_for(&content, item).is_some(), "{}", def.id);
        let tag = there(improve::restores(&content, item));
        let fits = |item: &rules::ItemId| content.items.get(*item).tags.contains(&tag);
        assert!(had.iter().any(fits), "{}", def.id);
    }
    assert!(n > 25, "{n}");
}

/// The bound of `docs/design/quality.md` §6: a night of twelve hours with
/// nothing keeping gear up takes a tenth of a thing's quality at most,
/// whatever the work, and the same away as live.
#[test]
fn a_night_away_takes_a_tenth_of_a_things_quality_at_most() {
    const NIGHT: u32 = 12 * 3_600;
    let content = content();
    let steps = NIGHT * 60;
    let mut nights = Vec::new();
    for (action, def) in content.actions.iter() {
        // One action of each kind of tool, and the quickest.
        let Some(tool) = &def.tool else { continue };
        nights.push((tool.kind, def.min_time, action));
    }
    nights.sort_unstable();
    nights.dedup_by_key(|(kind, ..)| *kind);
    assert!(nights.len() > 8, "{nights:?}");
    let off = Command::Setting(SettingCmd::Upkeep(false));
    let lost = |sim: &Sim| {
        for held in sim.world.bank.instances.values() {
            assert!(held.ql.0 >= held.best.0 * 9 / 10, "{held:?}");
        }
        let all = sim.world.bank.instances.values();
        all.map(|i| i.lost().0).max().unwrap_or(0)
    };
    for goods in [5, 100] {
        for &(kind, _, action) in &nights {
            let id = &content.actions.get(action).id;
            let mut tools = content.items.iter();
            let tool = tools.find(|(_, i)| i.tool.as_ref().is_some_and(|t| t.kind == kind));
            let (_, tool) = there(tool);
            let (mut sim, _) = at(&content, 3, (90, goods), &tool.id, goods);
            // Skilled enough for the work, with all it takes.
            for level in &mut sim.world.skills {
                *level = Pts::points(90);
            }
            sim.world.kitchen.learned.insert(action);
            stock(&mut sim, action, goods);
            done(sim.apply(&off));
            let start = Command::Start {
                action,
                target: None,
                until: Until::Forever,
            };
            let started = sim.apply(&start);
            assert!(started.is_ok(), "{id}: {started:?}");
            let mut away = sim.clone();
            done(sim.apply(&Command::Advance { steps }));
            done(away.apply(&Command::Away {
                seconds: NIGHT.into(),
            }));
            done(away.apply(&Command::CatchUp { steps }));
            assert_eq!(away.hash(), sim.hash(), "{id}");
            assert!(matches!(sim.world.activity, Activity::Working(_)), "{id}");
            assert!(lost(&sim) > 0, "{id}");
        }
        // A fight wears a sword and a shield, death too.
        let (mut sim, _) = at(&content, 3, (90, goods), "hatchet", goods);
        for level in &mut sim.world.skills {
            *level = Pts::points(90);
        }
        done(sim.apply(&off));
        done(sim.apply(&Command::Fight(FightCmd::Engage {
            area: rules::AreaId(0),
            creature: None,
        })));
        done(sim.apply(&Command::Advance { steps }));
        assert!(lost(&sim) > 0);
    }
}

/// Room and plenty of what `action` takes, and of nothing it makes too much.
fn stock(sim: &mut Sim, action: rules::ActionId, goods: u32) {
    let content = sim.content.clone();
    sim.world.bank.slots = u16::MAX;
    for input in &content.actions.get(action).inputs {
        let item = match input {
            Input::Item { item, .. } => *item,
            Input::Tag { tag, .. } => {
                let mut of = content.items_with_tag[tag].iter();
                *there(of.find(|&&i| content.items.get(i).stack))
            }
        };
        if content.items.get(item).stack {
            let bank = &mut sim.world.bank;
            bank.put(item, Rarity::Common, 9_000_000, ql(goods));
        } else {
            sim.world.grant(&content, item, 9_000, ql(goods));
        }
    }
}
