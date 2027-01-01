//! What the Almanac says of Rare things (ticket 0786): the page of all the ways to get
//! one, and what is told of a sure material (`rules::rarity::sure`) on its own page and
//! on that of the work that brings it.

use rules::content::givers::Share;
use rules::content::kinds::action::ActionDef;
use rules::content::kinds::page::PageLayout;
use rules::ids::{ActionId, ItemId};
use rules::rarity::{self, pass, place, sure};
use rules::refusal::Refusal;
use rules::units::Chance;
use rules::{grove, veins};

use super::{Entry, Gift, Index, Line, Page, Req, Row, Section, Told, Writer};
use crate::pages::bank::rarity_names;
use crate::pages::refusal_text;

/// Whether `item` has a place on the page of the ways to get a Rare thing.
fn is_way(content: &rules::Content, item: ItemId) -> bool {
    sure::is_sure(content, item) || pass::is_wishbone(content, item)
}

impl Writer<'_> {
    /// The page of the ways to get a Rare thing.
    pub(super) fn rare(&self, page: &mut Page) {
        let content = &*self.sim.content;
        let tuning = &content.tuning.rarity;
        let up_to = |chance: Chance| {
            let n = self.fmt.chance(chance.0);
            self.text.ctx().text_with("almanac.up_to", &[("n", &n)])
        };
        // A tool keeps the rarity of its one head (`pass::one_part`).
        let head = self.fmt.chance(Chance::ONE.0);
        for (key, value) in [
            ("almanac.rare_material", up_to(tuning.pass_material.0)),
            ("almanac.rare_part", up_to(tuning.pass_fitted.0)),
            ("almanac.rare_head", head),
        ] {
            page.facts.push(Told {
                label: self.text.get(key),
                value,
                copper: None,
            });
        }
        // The Character page has the same time.
        let system = super::index::laid_out(content, PageLayout::Character).map(Entry::System);
        let wait = self.time(rarity::average_wait(self.sim).0);
        let wait = self
            .text
            .ctx()
            .text_with("almanac.lucky_every", &[("time", &wait)]);
        let luck = system.map(|own| Row {
            name: self.text.get("almanac.lucky"),
            note: wait,
            ..self.row(own)
        });
        let names = rarity_names(self.text);
        let most = &names[place(tuning.raise_to).map_or(0, |n| n + 1)];
        let raises = self
            .text
            .ctx()
            .text_with("almanac.raises_rarity", &[("most", most)]);
        let always = self.text.get("almanac.always_rare");
        let items = content.items.names.ids().filter(|i| is_way(content, *i));
        let mut items: Vec<(bool, ItemId)> = items
            .map(|item| (pass::is_wishbone(content, item), item))
            .collect();
        items.sort_unstable();
        let items = items.into_iter().map(|(wishbone, item)| {
            let note = if wishbone { &raises } else { &always };
            (Entry::Item(item), String::new(), note.clone())
        });
        let mut ways = self.section("almanac.sources", items);
        ways.rows.splice(..0, luck);
        page.sections.push(ways);
        let own = system.map(|own| (own, String::new(), String::new()));
        page.left.push(self.section("almanac.systems", own));
    }

    /// The way to that page, from what has a place on it.
    pub(super) fn rare_line(&self, item: ItemId) -> Option<Line> {
        let way = is_way(&self.sim.content, item);
        way.then(|| (Entry::Rare, String::new(), String::new()))
    }

    /// On the page of the sure material `item`: the odds of each rarity.
    pub(super) fn sure_odds(&self, item: ItemId, page: &mut Page) {
        let content = &self.sim.content;
        if !sure::is_sure(content, item) {
            return;
        }
        // To the nearest tenth of a percent: the three are 100% together.
        let tenths = Chance::ONE.0 / 1_000;
        let odds = sure::odds(content, [Chance::ZERO; 3]);
        let odds = odds.map(|c| u64::from((c.0 + tenths / 2) / tenths) * 10);
        let names = rarity_names(self.text).into_iter().skip(1);
        let each = names.zip(self.fmt.shares(&odds)).map(|(tier, n)| {
            let words = [("tier", &tier as _), ("n", &n as _)];
            self.text.ctx().text_with("rare.odds", &words)
        });
        // In one line, as on the workbench: the prices under it need the room.
        page.facts.push(Told {
            label: self.text.get("almanac.odds"),
            value: each.collect::<Vec<_>>().join(", "),
            copper: None,
        });
    }

    /// On the same page: what one unit takes the place of, and the recipes that take it.
    pub(super) fn sure_for(&self, item: ItemId) -> [Section; 2] {
        let content = &*self.sim.content;
        let index = &self.of.index;
        let mut kinds: Vec<Entry> = Vec::new();
        for &tag in &content.items.get(item).sure_for {
            let kind = Entry::Kind(tag);
            // A kind no recipe asks for has no page: its items go by themselves.
            if index.into.contains_key(&kind) {
                kinds.push(kind);
            } else {
                let own = rules::allow::fits(content, tag).iter().copied();
                kinds.extend(own.map(Entry::Item));
            }
        }
        let kinds = kinds.into_iter().map(|e| (e, self.times(1), String::new()));
        let is_sure = sure::is_sure(content, item);
        let recipes = content.actions.iter().filter(|(_, def)| {
            let mut inputs = def.inputs.iter();
            is_sure
                && inputs.any(|input| sure::stands_for(content, item, input))
                && Index::is_work(def)
                && sure::makes_one(content, def)
        });
        let recipes = recipes.map(|(action, _)| {
            let made = self.made_at(Entry::Recipe(action));
            (made, String::new(), String::new())
        });
        let mut into = self.section("almanac.sure_into", recipes);
        self.group(&mut into);
        [self.section("almanac.replaces", kinds), into]
    }

    /// How often the work `by` brings `gift` of `item`, and how: a sure material in the
    /// words of its work and at the player's own level.
    pub(super) fn brought(&self, by: Entry, item: Entry, gift: &Gift) -> (String, String) {
        let content = &*self.sim.content;
        let plain = || (self.brings(gift.share), String::new());
        let (Entry::Recipe(action), Entry::Item(item)) = (by, item) else {
            return plain();
        };
        let def = content.actions.get(action);
        if let Some((signs, _)) = def.trail.filter(|(_, leaves)| *leaves == item) {
            let words = |key, n: &String| self.text.ctx().text_with(key, &[("n", n as _)]);
            let note = def.source_cap.map_or_default(|cap| {
                let ql = self.fmt.count((cap.0 / rules::Ql::SCALE).into());
                words("almanac.quality_up_to", &ql)
            });
            return (words("trail.end", &signs.to_string()), note);
        }
        if let Some(mine) = pure(content, def, item) {
            let now = veins::seam_odds(content, &self.sim.world, mine);
            let chance = now.unwrap_or_else(|| veins::first_seam(content, mine));
            let share = Share::of((1, 1), chance);
            return (self.brings(Some(share)), String::new());
        }
        if grove::clear_odds(content, action).is_some_and(|(clear, _)| clear == item) {
            let words = [("n", &u32::from(grove::CARE) as _)];
            let note = self.text.ctx().text_with("almanac.old_tree", &words);
            return (self.brings(gift.share), note);
        }
        plain()
    }

    /// Puts a padlock on what pure seams bring while the level is too low for any: on
    /// `section` of the page of a search, or of what it brings.
    pub(super) fn lock_pure(&self, section: &mut Section) {
        for row in &mut section.rows {
            let ((Entry::Recipe(action), Entry::Item(item))
            | (Entry::Item(item), Entry::Recipe(action))) = (self.on, row.leads)
            else {
                continue;
            };
            if let Some(locked) = self.waits_for_pure(action, item) {
                row.locked = locked;
            }
        }
    }

    fn waits_for_pure(&self, action: ActionId, item: ItemId) -> Option<String> {
        let content = &*self.sim.content;
        let def = content.actions.get(action);
        let mine = pure(content, def, item)?;
        if veins::seam_odds(content, &self.sim.world, mine).is_some() {
            return None;
        }
        let level = u8::try_from(content.tuning.seams.from).unwrap_or(u8::MAX);
        let req = Req::Skill(def.skill, rules::Pts::points(level.into()));
        Some(refusal_text(self.sim, &Refusal::Locked(req), self.text))
    }
}

/// The work in the veins that the search `def` finds, where `item` is what those of them
/// that are pure bring.
fn pure(content: &rules::Content, def: &ActionDef, item: ItemId) -> Option<ActionId> {
    let mine = def.seeks?;
    let brings = content.tuning.seams.item == Some(item) && veins::has_seams(content, mine);
    brings.then_some(mine)
}
