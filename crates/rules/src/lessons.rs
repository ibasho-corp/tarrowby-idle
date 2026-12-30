//! Lessons (`docs/design/economy.md` §6, ticket 0698): coins for more of one
//! skill gained, for good.
//!
//! A shop's `lessons` ([`LessonsDef`]) makes an offer of every skill that can
//! rise ([`can_rise`]), in the menu's order. What was learned is counted by
//! skill, not by the offer's place, so a skill added, moved or renamed later
//! changes nobody's lessons.
//!
//! A lesson counts wherever its skill rises (`gain::award`): its own work, a
//! child's share, a fight, medicine, a beast at one's side; not in the shares
//! that skill gives on to its parent, a tool's skill and the characteristics.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::action::{ActionKind, Req};
use crate::content::kinds::item::ItemDef;
use crate::content::kinds::shop::{Give, LessonsDef, Offer};
use crate::ids::{SkillId, Table};
use crate::save::dto::{Loader, SavePart};
use crate::shop::total_price;
use crate::state::World;
use crate::units::{Coins, Mult, Pts, mul_div};

/// The rule that refuses a lesson when all are learned, or the skill is at its
/// most and has no use for one.
pub const REFUSED_NO_MORE: &str = "refused.no_more_lessons";

/// The lessons learned.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lessons {
    /// How many of each skill.
    pub learned: BTreeMap<SkillId, u32>,
}

impl Lessons {
    /// How many of `skill`.
    #[must_use]
    pub fn count(&self, skill: SkillId) -> u32 {
        self.learned.get(&skill).copied().unwrap_or(0)
    }
}

/// The share `n` lessons add to the skill gained.
#[must_use]
pub fn share_of(def: &LessonsDef, n: u32) -> Mult {
    Mult(def.gain.0.saturating_mul(n.min(def.most.into())))
}

/// The share its lessons add to all `skill` gains.
#[must_use]
pub fn share(content: &Content, world: &World, skill: SkillId) -> Mult {
    let n = world.lessons.count(skill);
    content
        .lessons
        .as_ref()
        .map_or(Mult::ZERO, |def| share_of(def, n))
}

/// `points` of `skill` an hour, or any such count, with its lessons.
#[must_use]
pub fn with(content: &Content, world: &World, skill: SkillId, points: u128) -> u128 {
    let one = u128::from(Mult::SCALE);
    points * (one + u128::from(share(content, world, skill).0)) / one
}

/// [`with`] of points.
pub(crate) fn hourly(content: &Content, world: &World, skill: SkillId, points: Pts) -> Pts {
    let by = with(content, world, skill, points.0.into());
    Pts(u32::try_from(by).unwrap_or(u32::MAX))
}

/// What a gain of `by` at `now` comes to with lessons that add `share`.
///
/// A swing of a strong character gains one or two of the smallest points there
/// are, so a share of each would be nothing. `now` is read as what was gained
/// without lessons times what they multiply by, and the gain goes on from
/// there: many small gains come to the same as one large one.
pub(crate) fn more(now: Pts, by: Pts, share: Mult) -> Pts {
    if share == Mult::ZERO || by == Pts::ZERO {
        return by;
    }
    let one = u64::from(Mult::SCALE);
    let whole = one + u64::from(share.0);
    let bare = (u64::from(now.0) * one).div_ceil(whole);
    let then = mul_div(bare + u64::from(by.0), whole, one);
    let by = then.saturating_sub(now.0.into()).max(by.0.into());
    Pts(u32::try_from(by).unwrap_or(u32::MAX))
}

/// `skills` and the parents their gains go on to.
#[must_use]
pub fn and_parents(content: &Content, skills: impl Iterator<Item = SkillId>) -> BTreeSet<SkillId> {
    let mut all = BTreeSet::new();
    for skill in skills {
        // Up to its root; a parent already in has its own in too.
        let mut at = Some(skill);
        while let Some(skill) = at.filter(|&skill| all.insert(skill)) {
            at = content.skills.get(skill).parent;
        }
    }
    all
}

/// The skills something in the content raises: work, a tool, a weapon, a
/// shield, a fight; and the parents of those.
#[must_use]
pub fn can_rise(content: &Content) -> BTreeSet<SkillId> {
    let items = || content.items.iter().map(|(_, def)| def);
    let tools = items().filter_map(|def| def.tool.as_ref()?.skill);
    let weapons = items().filter_map(ItemDef::fights_with);
    let works = content.actions.iter().map(|(_, def)| def);
    // Enchanting has no work yet.
    let works = works.filter(|def| def.kind != ActionKind::Enchant);
    let own = works.map(|def| def.skill).chain(tools).chain(weapons);
    and_parents(content, own.chain(content.tuning.combat.fighting))
}

/// Fills the shop that teaches with its offers, one of each skill that can
/// rise, in the menu's order.
pub(crate) fn offers(content: &mut Content) {
    let teaches = content
        .shops
        .iter()
        .find_map(|(id, s)| Some((id, s.lessons.clone()?)));
    let Some((shop, def)) = teaches else {
        return;
    };
    let mut skills: Vec<SkillId> = can_rise(content).into_iter().collect();
    skills.sort_by_key(|&skill| {
        let page = content.skills.get(skill).page.map(|p| content.pages.get(p));
        page.map_or((u16::MAX, u16::MAX, 0, skill), |page| {
            let host = page.hosts.iter().position(|&s| s == skill);
            let group = content.groups.get(page.group).sort;
            (group, page.sort, host.unwrap_or(usize::MAX), skill)
        })
    });
    let offers: Vec<Offer> = skills.into_iter().map(|s| offer(&def, s)).collect();
    let shops = content.shops.iter().map(|(id, own)| {
        let mut own = own.clone();
        if id == shop {
            own.offers.clone_from(&offers);
        }
        (own.id.clone(), own)
    });
    content.shops = Table::new(shops.collect::<Vec<_>>());
    content.lessons = Some(def);
}

/// The offer of `skill`'s lessons.
fn offer(def: &LessonsDef, skill: SkillId) -> Offer {
    Offer {
        give: Give::Lesson(skill),
        price: def.price,
        pack: 1,
        growth: def.growth,
        limit: Some(def.most),
        requires: vec![Req::Skill(skill, def.level)],
    }
}

impl SavePart for Lessons {
    type Dto = BTreeMap<String, u32>;

    fn to_dto(&self, content: &Content) -> Self::Dto {
        let name = |skill: &SkillId| content.skills.names.name(*skill).to_owned();
        self.learned.iter().map(|(s, n)| (name(s), *n)).collect()
    }

    /// Of two skills that are one now the higher count stays, and the other's
    /// price is paid back; so is that of a skill the content says was cut
    /// (`was.<id>`, with no other in its place).
    fn from_dto(dto: Self::Dto, load: &mut Loader<'_>) -> Lessons {
        let mut lessons = Lessons::default();
        for (name, n) in dto {
            let own = load.skill(&name);
            let cut = own.is_none() && load.cut(&name);
            let back = if let Some(skill) = own {
                let have = lessons.learned.entry(skill).or_default();
                let fewer = n.min(*have);
                *have = n.max(*have);
                fewer
            } else if cut && load.content.lessons.is_some() {
                n
            } else {
                load.orphan(format!("lesson:{name}"), &n);
                continue;
            };
            if let Some(def) = &load.content.lessons {
                // Every skill's lessons cost the same.
                let one = offer(def, own.unwrap_or_default());
                let paid = total_price(&one, 0, back.min(def.most.into()));
                let back = &mut load.notes.lessons;
                *back = Coins(back.0.saturating_add(paid.0));
            }
        }
        lessons
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thousand gains of any size come to the whole share, to the point:
    /// one of the smallest at a time, or many at once.
    #[test]
    fn small_gains_lose_nothing_to_rounding() {
        for share in (0..=2_000).step_by(200) {
            for by in [1, 2, 3, 7, 49, 50, 333, 9_001] {
                for start in [Pts::points(50), Pts(61_234_567)] {
                    let mut now = start;
                    for _ in 0..1_000 {
                        now.0 += more(now, Pts(by), Mult(share)).0;
                    }
                    let want = u64::from(by) * 1_000 * u64::from(10_000 + share) / 10_000;
                    let got = u64::from(now.0 - start.0);
                    assert!(got.abs_diff(want) <= 1, "{share} {by}: {got}, {want}");
                }
            }
        }
        assert_eq!(more(Pts::points(50), Pts::ZERO, Mult(2_000)), Pts::ZERO);
    }
}
