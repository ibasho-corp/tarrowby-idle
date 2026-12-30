//! Where a thing is had (ticket 0615): the one place that decides it, for
//! every page, the kitchen's hints, the report of a time away and the
//! notices.
//!
//! Each thing's givers are the content's (`Content::givers`). They are
//! ranked: work that is open and done for the thing itself, then a crop, a
//! walk that finds it, the shop, a foe that drops it; then work that waits
//! for a level; and only when nothing else gives it, what turns it up by
//! chance. Among the same kind the one that gives most an hour comes first.
//! So a rock shard comes from mining, not from a field that turns one up now
//! and then.

use rules::content::givers::{Giver, Gives, ONE};
use rules::content::kinds::action::{ActionKind, Req};
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::ids::{ActionId, AreaId, CropId, ItemId};
use rules::refusal::Refusal;
use rules::units::{Chance, mul_div};
use rules::{Pts, Sim, Steps};

use super::{Place, camps, hunt, kitchen, plainest, shop, tabs};
use crate::shell::intent::PageRef;
use crate::view::sidebar;

/// How sure a way to a thing is, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// A shop that gives it for nothing.
    Free,
    /// Work that is open and is done for it.
    Work,
    /// A crop that can be sown, or a tree of the grove.
    Grown,
    /// A walk or a cast that is open and finds it often.
    Walk,
    /// A shop that sells it now.
    Sold,
    /// A foe that drops it often, in a place that is open.
    Foe,
    /// Any of those but a walk that waits for a level.
    Later,
    /// A walk that finds it often and waits for a level.
    LaterWalk,
    /// Something open that turns it up now and then.
    Chance,
    /// A walk made to find it, which does now and then and waits for a level.
    LaterRare,
    /// A great beast, a casket, a camp's chest.
    Prize,
    /// What turns it up now and then and waits for a level.
    LaterChance,
}

/// A thing one success in ten brings, or fewer, is found by chance.
const RARE: u64 = ONE / 10;

/// A way to a thing: how sure it is, and how good it is beside others as
/// sure: how many it gives an hour, or while it waits how low its level is.
type Way = (Rank, u64);

/// How good a way that waits for `reqs` is beside others: the lower the
/// level, the better, and one that a station must be built for comes after
/// those that only wait for a level.
fn soon(sim: &Sim, reqs: &[Req]) -> u64 {
    let levels = reqs.iter().filter_map(|req| match req {
        Req::Skill(_, level) => Some(*level),
        _ => None,
    });
    let highest = levels.max().unwrap_or(Pts::ZERO);
    let built = |req: &Req| !matches!(req, Req::Station(p) if !sim.has_station(*p));
    if reqs.iter().all(built) {
        early(highest)
    } else {
        u64::from(Pts::MAX.0.saturating_sub(highest.0))
    }
}

/// The same for one that waits for `level` alone.
const fn early(level: Pts) -> u64 {
    // Over all that wait for a station.
    (Pts::MAX.0 as u64 + 1) + Pts::MAX.0.saturating_sub(level.0) as u64
}

/// Where to get one of `items`, by the ranks above: the plainest of them,
/// where it can be had now, as who needs any log fells a birch.
pub fn source(sim: &Sim, items: &[ItemId]) -> Option<Place> {
    let plain = plainest(&sim.content, items).filter(|_| items.len() > 1);
    let now = plain.and_then(|item| best(sim, &[item], |rank| rank < Rank::Later));
    now.or_else(|| best(sim, items, |_| true))
}

/// Where to cook something to eat: a dish whose recipe is known and whose
/// level is reached, one there is all for first, then the one that heals most.
/// What it takes leads on from there.
pub fn meal(sim: &Sim) -> Option<Place> {
    let content = &sim.content;
    let dishes = content.actions.iter().filter_map(|(id, def)| {
        // What is cooked, not what is picked.
        let known = !def.inputs.is_empty()
            && sim.unlocked(id)
            && rules::kitchen::knows(content, &sim.world, id);
        let out = def.outputs.first().filter(|_| known)?;
        let food = content.items.get(out.item).food.as_ref()?;
        let ready = sim.plan(id, None).is_ok_and(|plan| plan.missing.is_empty());
        let place = place_of_work(sim, id)?;
        Some(((ready, food.protein, std::cmp::Reverse(id)), place))
    });
    let best = dishes.max_by(|(a, _), (b, _)| a.cmp(b));
    best.map(|(_, place)| place)
}

/// Where to make the finest of `items` that can be made now: the one whose recipe
/// asks for the highest level. Of weapons, `alike` those of the skill the one in
/// hand has, where one is.
pub fn finest(sim: &Sim, items: &[ItemId], alike: bool) -> Option<Place> {
    let (content, world) = (&sim.content, &sim.world);
    let skill = |item: ItemId| {
        let equip = content.items.get(item).equip.as_ref()?;
        Some(equip.weapon.as_ref()?.skill)
    };
    let held = rules::gear::weapon(content, world).filter(|_| alike);
    let held = held.and_then(|(id, _)| skill(world.bank.instances.get(&id)?.item));
    let makes = content.actions.iter().filter_map(|(id, def)| {
        let out = def.outputs.first()?.item;
        let same = held.is_none() || skill(out) == held;
        if def.kind != ActionKind::Make || !same || !items.contains(&out) || !sim.unlocked(id) {
            return None;
        }
        let levels = def.requires.iter().filter_map(|req| match req {
            Req::Skill(_, level) => Some(*level),
            _ => None,
        });
        let place = place_of_work(sim, id)?;
        Some(((levels.max(), std::cmp::Reverse(id)), place))
    });
    let best = makes.max_by(|(a, _), (b, _)| a.cmp(b));
    best.map(|(_, place)| place)
}

/// The best of the ways to `items` whose rank `will_do`.
fn best(sim: &Sim, items: &[ItemId], will_do: impl Fn(Rank) -> bool) -> Option<Place> {
    let givers = &sim.content.givers;
    let all = items.iter().flat_map(|item| {
        let own = givers.get(item).into_iter().flatten();
        own.map(move |gives| (*item, gives))
    });
    let mut ways: Vec<(Way, ItemId, Giver)> = all
        .filter_map(|(item, gives)| Some((way(sim, gives)?, item, gives.by)))
        .filter(|((rank, _), ..)| will_do(*rank))
        .collect();
    // The surest, then the most an hour; the content's order beyond that.
    ways.sort_by_key(|((rank, much), ..)| (*rank, std::cmp::Reverse(*much)));
    ways.into_iter()
        .find_map(|(_, item, by)| place_of(sim, item, by))
}

/// How sure `gives` is in `sim`'s world; none for what isn't in it.
fn way(sim: &Sim, gives: &Gives) -> Option<Way> {
    let content = &sim.content;
    let often = gives.milli >= RARE;
    let of = |open: bool, sure: Rank| match (often, open) {
        (true, true) => sure,
        (true, false) => Rank::Later,
        (false, true) => Rank::Chance,
        (false, false) => Rank::LaterChance,
    };
    Some(match gives.by {
        Giver::Work { action, own } => {
            let def = content.actions.get(action);
            // What is cut from a corpse never had comes from a fight.
            if def.kind == ActionKind::Butcher && !rules::butchery::met(sim, action) {
                return None;
            }
            if !own {
                // By chance it is told apart by how much it gives, no more.
                let open = sim.unlocked(action);
                let rank = if open {
                    Rank::Chance
                } else {
                    Rank::LaterChance
                };
                return Some((rank, gives.milli));
            }
            let plan = sim.plan(action, None).ok()?;
            let shut = |why: &Refusal| matches!(why, Refusal::Locked(_) | Refusal::NoAnimal(_));
            let open = sim.unlocked(action) && !plan.missing.iter().any(shut);
            let rank = match (def.only_finds(), open, often) {
                (false, ..) => of(open, Rank::Work),
                (true, true, _) => of(open, Rank::Walk),
                (true, false, true) => Rank::LaterWalk,
                (true, false, false) => Rank::LaterRare,
            };
            let hour = Steps::PER_SECOND * 3_600 / u64::from(plan.steps).max(1);
            let much = mul_div(gives.milli, u64::from(plan.chance.0), Chance::ONE.0.into());
            let much = if open {
                much * hour
            } else {
                soon(sim, &def.requires)
            };
            (rank, much)
        }
        Giver::Tree(_) => {
            let round = rules::grove::round(content);
            (of(round.is_some_and(|a| sim.unlocked(a)), Rank::Grown), 0)
        }
        Giver::Crop(crop) => {
            let def = content.crops.get(crop);
            let level = def.level;
            // The ground it grows in is open too.
            let work = rules::farm::work_of(content, def.garden);
            let open = work.is_some_and(|a| sim.unlocked(a))
                && rules::farm::grown(content, &sim.world, crop).is_ok();
            (of(open, Rank::Grown), early(level))
        }
        Giver::Offer(shop, n) => {
            let offer = &content.shops.get(shop).offers[usize::from(n)];
            let open = sim.first_unmet(&offer.requires).is_none();
            let rank = match (shop::shown(sim, offer), shop::is_free(offer)) {
                // A free tool there is one of: the shop shows it no more.
                (false, _) => Rank::LaterChance,
                (true, true) => of(open, Rank::Free),
                (true, false) => of(open, Rank::Sold),
            };
            (rank, soon(sim, &offer.requires))
        }
        Giver::Foe(area, foe) => {
            let def = content.areas.get(area);
            let open = sim.first_unmet(&def.requires).is_none();
            let all: u64 = def.foes.iter().map(|(_, w)| u64::from(*w)).sum();
            let own = def.foes.iter().find(|(c, _)| *c == foe);
            let own = own.map_or(0, |(_, w)| u64::from(*w));
            let much = if open {
                mul_div(gives.milli, own, all.max(1))
            } else {
                soon(sim, &def.requires)
            };
            (of(open, Rank::Foe), much)
        }
        Giver::Beast(..) | Giver::Casket(_) => (Rank::Prize, gives.milli),
    })
}

/// The place where `by` gives `item`, if the menu has it.
fn place_of(sim: &Sim, item: ItemId, by: Giver) -> Option<Place> {
    let content = &sim.content;
    match by {
        Giver::Work { action, .. } => place_of_work(sim, action),
        Giver::Tree(_) => grove(sim),
        Giver::Crop(crop) => field(sim, crop),
        Giver::Offer(shop, n) => {
            // One the shop doesn't show now (a free tool there is one of) is
            // no thing to point at.
            let offer = &content.shops.get(shop).offers[usize::from(n)];
            let shown = shop::shown(sim, offer).then(|| content.items.get(item).id.clone());
            Some(Place {
                page: PageRef::Shop.id().to_owned(),
                tab: shop::tab_of(sim, shop)?,
                action: shown.unwrap_or_default(),
            })
        }
        Giver::Foe(area, _) => fights(sim, area),
        Giver::Beast(..) => hunt::page(content),
        Giver::Casket(casket) if rules::hunt::camps::is_chest(content, casket) => {
            camps::place(content)
        }
        Giver::Casket(_) => laid_out(sim, PageLayout::Treasure),
    }
}

/// The first page and tab the menu has where `action` is listed; a dish not
/// found yet is on the tab where dishes are found.
pub fn place_of_work(sim: &Sim, action: ActionId) -> Option<Place> {
    let content = &sim.content;
    let def = content.actions.get(action);
    let mut pages = content.pages.iter().map(|(_, page)| page);
    pages.find_map(|page| {
        if !page.hosts.contains(&def.skill) || !sidebar::listed(sim, page) {
            return None;
        }
        if !rules::kitchen::knows(content, &sim.world, action) {
            return Some(Place {
                page: page.id.clone(),
                tab: kitchen::tab(sim, page)?,
                ..Place::default()
            });
        }
        let tabs = tabs(sim, page);
        let tab = tabs.iter().position(|(_, all)| all.contains(&action))?;
        Some(Place {
            page: page.id.clone(),
            tab: u8::try_from(tab).ok()?,
            action: def.id.clone(),
        })
    })
}

/// The tab laid out as `layout`, on the first page the menu has with one.
fn laid_out(sim: &Sim, layout: PageLayout) -> Option<Place> {
    let of = |page: &PageDef| {
        let tabs = tabs(sim, page);
        let own = |t: Option<usize>| page.tabs.get(t?)?.layout;
        let at = tabs.iter().position(|(t, _)| own(*t) == Some(layout))?;
        u8::try_from(at).ok()
    };
    let mut pages = sim.content.pages.iter().map(|(_, page)| page);
    pages.find_map(|page| {
        let tab = of(page).filter(|_| sidebar::listed(sim, page))?;
        Some(Place {
            page: page.id.clone(),
            tab,
            ..Place::default()
        })
    })
}

/// The grove, its round picked.
fn grove(sim: &Sim) -> Option<Place> {
    let round = rules::grove::round(&sim.content)?;
    Some(Place {
        action: sim.content.actions.get(round).id.clone(),
        ..laid_out(sim, PageLayout::Grove)?
    })
}

/// The tab of the farm's page where `crop` is grown.
pub fn field(sim: &Sim, crop: CropId) -> Option<Place> {
    let garden = sim.content.crops.get(crop).garden;
    place_of_work(sim, rules::farm::work_of(&sim.content, garden)?)
}

/// The page of the fights, `area` picked.
pub fn fights(sim: &Sim, area: AreaId) -> Option<Place> {
    let mut pages = sim.content.pages.iter().map(|(_, page)| page);
    let page = pages.find(|page| page.layout == PageLayout::Combat)?;
    sidebar::listed(sim, page).then(|| Place {
        page: page.id.clone(),
        action: sim.content.areas.get(area).id.clone(),
        ..Place::default()
    })
}
