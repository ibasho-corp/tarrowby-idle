//! The Almanac's pages of anything but an item (ticket 0732): what a player
//! looks up of a skill, a creature, an animal, a crop, a place, a building, a
//! shop, a casket and a kind of material, taken from the content and from the
//! functions the game's own pages go by.

use rules::content::Content;
use rules::content::kinds::action::{ActionDef, Input, Req};
use rules::content::kinds::crop::CropDef;
use rules::content::kinds::page::PageLayout;
use rules::content::kinds::shop::{Give, Offer};
use rules::ids::{
    ActionId, AreaId, CasketId, CharId, CreatureId, CropId, PageId, ProjectId, ShopId, SkillId,
    SpeciesId,
};
use rules::ranch::work::is_for_kind;
use rules::units::{Mult, Pts, Ql};
use rules::{caskets, farm, fires, improve, lessons, shop};
use serde::Serialize;

use super::index::{self, Lives};
use super::{Entry, Index, Line, Need, Page, Role, Row, Section, Writer};
use crate::pages::{self, combat, food, homestead, hunt};

/// A fact on a page's left side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Told {
    /// What it is.
    pub label: String,
    /// It; empty where it is money.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub value: String,
    /// The same, in copper coins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copper: Option<u64>,
}

/// The most of a skill's next things a page names.
const NEXT: usize = 4;

/// Keeps what `offer`'s price grows by, once.
fn grows(all: &mut Vec<Mult>, offer: &Offer) {
    if offer.growth != Mult::ONE && !all.contains(&offer.growth) {
        all.push(offer.growth);
    }
}

/// Whether work of `def` can be done at `project`: at the station it names, any
/// grade of it, or one that takes it over.
fn done_at(content: &Content, def: &ActionDef, project: ProjectId) -> bool {
    let Some(named) = def.station else {
        return false;
    };
    let station = content.projects.get(project).station.as_ref();
    named == project || station.is_some_and(|s| s.of == named || s.serves(def))
}

fn plain(entry: Entry) -> Line {
    (entry, String::new(), String::new())
}

/// The page being written.
type Out<'p> = &'p mut Page;

fn money(page: Out<'_>, label: String, copper: u64) {
    page.facts.push(Told {
        label,
        value: String::new(),
        copper: Some(copper),
    });
}

impl Writer<'_> {
    fn told(&self, page: Out<'_>, key: &str, value: String) {
        page.facts.push(Told {
            label: self.text.get(key),
            value,
            copper: None,
        });
    }

    /// The fact whose label is `key` with `word` in the place `of`.
    fn told_of(&self, page: Out<'_>, (key, of, word): (&str, &str, &String), value: String) {
        page.facts.push(Told {
            label: self.text.ctx().text_with(key, &[(of, word as _)]),
            value,
            copper: None,
        });
    }

    /// `least` to `most`, once where they are the same.
    fn between(&self, least: u32, most: u32) -> String {
        let of = |n: u32| self.fmt.count(i64::from(n));
        self.range(of(least), &of(most))
    }

    fn range(&self, least: String, most: &String) -> String {
        if least == *most {
            return least;
        }
        // check-text: not player text, the names of the text's parts
        let words = [("least", &least as _), ("most", most as _)];
        self.text.ctx().text_with("combat.range", &words)
    }

    pub(super) fn time(&self, steps: u64) -> String {
        self.fmt.brief_steps(steps)
    }

    /// What `requires` asks for, as rows: a skill's level, a station, a thing.
    fn requires(&self, requires: &[Req]) -> Section {
        let line = |req: &Req| match req {
            Req::Skill(skill, level) => {
                Some((Entry::Skill(*skill), self.level(*level), String::new()))
            }
            Req::Station(p) => Some(plain(Entry::Project(*p))),
            Req::Item(item) => {
                let entry = Entry::Item(*item);
                // What a dish to discover opens is no hint at it.
                (!self.of.secret(self.sim, entry)).then(|| plain(entry))
            }
            _ => None,
        };
        self.section("almanac.requirements", requires.iter().filter_map(line))
    }

    /// The page of `entry`, which is no item.
    pub(super) fn other(&self, entry: Entry, page: Out<'_>) {
        match entry {
            Entry::Skill(skill) => self.skill(skill, page),
            Entry::Char(id) => self.characteristic(id, page),
            Entry::Recipe(action) => self.work(action, page),
            Entry::Project(project) => self.building(project, page),
            Entry::System(id) => self.system(id, page),
            Entry::Creature(foe) => self.creature(foe, page),
            Entry::Area(area) => self.place(area, page),
            Entry::Animal(species) => self.animal(species, page),
            Entry::Crop(crop) => self.crop(crop, page),
            Entry::Shop(shop) => self.shop(shop, page),
            Entry::Casket(casket) => self.casket(casket, page),
            Entry::Kind(_) | Entry::Tool(_) => self.kind(entry, page),
            Entry::Rare => self.rare(page),
            Entry::Item(_) => {}
        }
        let taken = self.of.index.into.get(&entry).into_iter().flatten();
        let taken: Vec<(Entry, Need)> = taken.map(|need| (entry, *need)).collect();
        page.sections.extend(self.taken(&taken, entry));
        if fires::basic(&self.sim.content).map(Entry::Kind) == Some(entry) {
            page.sections.push(self.fires());
        }
        // These two have said it in words of their own.
        if !matches!(
            entry,
            Entry::Creature(_)
                | Entry::Animal(_)
                | Entry::Shop(_)
                | Entry::Recipe(_)
                | Entry::Crop(_)
        ) {
            page.sections.push(self.gives(entry));
        }
        if !matches!(entry, Entry::Recipe(_) | Entry::Crop(_)) {
            page.sections.push(self.takes(entry));
        }
    }

    /// The work that can't be done without a fire, on the page of what such a fire
    /// burns.
    fn fires(&self) -> Section {
        let content = &self.sim.content;
        let all = content.actions.iter();
        let all = all.filter(|(_, def)| Index::is_work(def) && fires::asks(content, def));
        let all = all.map(|(action, _)| plain(self.made_at(Entry::Recipe(action))));
        let mut section = self.section("almanac.fuel_for", all);
        self.group(&mut section);
        section
    }

    /// The game's page laid out as `layout`, for its list.
    fn on_page(&self, layout: PageLayout) -> Section {
        let own = index::laid_out(&self.sim.content, layout).map(Entry::System);
        self.section("almanac.systems", own.map(plain))
    }

    /// The work that is open only to who has `entry`.
    pub(super) fn asked(&self, entry: Entry) -> Section {
        let all = self.of.index.asked.get(&entry).into_iter().flatten();
        self.section("almanac.opens", all.map(|a| plain(Entry::Recipe(*a))))
    }

    /// What `skill` opens of one sort, by level; what waits for more of the
    /// player's own has a padlock.
    fn opens(&self, skill: SkillId, of: impl Fn(Entry) -> bool) -> Vec<(Pts, Entry)> {
        let all = self.of.index.opens.get(&skill).into_iter().flatten();
        let mut own: Vec<(Pts, Entry)> = all.filter(|(_, e)| of(*e)).copied().collect();
        own.sort_by_key(|&(level, _)| level);
        own
    }

    fn skill(&self, skill: SkillId, page: Out<'_>) {
        let (content, sim) = (&*self.sim.content, self.sim);
        let def = content.skills.get(skill);
        let points = sim.world.skill(skill);
        let (whole, decimals) = self.fmt.skill_parts(i64::from(points.0));
        self.told(page, "almanac.level_now", format!("{whole}{decimals}"));
        // The next levels: what is had at one the player hasn't yet.
        let own_page = |e| match e {
            Entry::Recipe(a) => content.actions.get(a).skill == skill,
            // They turn up on the way, and stand in no list of the game's.
            Entry::Casket(_) => false,
            _ => true,
        };
        let next = self.opens(skill, |e| own_page(e) && !self.of.secret(sim, e));
        let next = next.into_iter().filter(|(level, _)| *level > points);
        // cut: the lists beside it have them all.
        let next = next.take(NEXT).map(|(_, e)| plain(e));
        page.left.push(self.section("almanac.next", next));
        let raises = def.chars.iter().map(|(id, _)| Entry::Char(*id));
        let raises = raises.chain(def.parent.map(Entry::Skill));
        page.left
            .push(self.section("almanac.raises", raises.map(plain)));
        let work = self.opens(skill, |e| match e {
            Entry::Recipe(a) => content.actions.get(a).skill == skill,
            _ => false,
        });
        let tools = self.of.index.works_with.get(&skill).into_iter().flatten();
        page.left
            .push(self.section("almanac.tools", tools.copied().map(plain)));
        let work = work.into_iter().map(|(_, e)| plain(e));
        page.sections.push(self.section("almanac.work", work));
        let list = |key, of: fn(Entry) -> bool| {
            let own = self.opens(skill, of).into_iter();
            self.section(key, own.map(|(_, e)| plain(e)))
        };
        page.sections.extend([
            list("almanac.crops", |e| matches!(e, Entry::Crop(_))),
            list("almanac.animals", |e| matches!(e, Entry::Animal(_))),
            list("almanac.places", |e| matches!(e, Entry::Area(_))),
            list("almanac.creatures", |e| matches!(e, Entry::Creature(_))),
            list("almanac.caskets", |e| matches!(e, Entry::Casket(_))),
        ]);
        let trains = self.of.index.trains.get(&skill).into_iter().flatten();
        let under = content.skills.iter();
        let under = under.filter(|(_, d)| d.parent == Some(skill));
        let below = under.map(|(id, _)| Entry::Skill(id));
        let below = below.chain(trains.copied());
        page.sections
            .push(self.section("almanac.raised_by", below.map(plain)));
        let shops = content.shops.iter();
        let shops = shops.filter(|(_, shop)| {
            let mut gives = shop.offers.iter().map(|o| &o.give);
            gives.any(|give| *give == Give::Lesson(skill))
        });
        let shops = shops.map(|(id, _)| plain(Entry::Shop(id)));
        page.sections.push(self.section("almanac.shops", shops));
        let pages = content.pages.iter();
        let pages = pages.filter(|(id, p)| p.hosts.contains(&skill) && index::apart(content, *id));
        let pages = pages.map(|(id, _)| plain(Entry::System(id)));
        page.sections.push(self.section("almanac.systems", pages));
    }

    fn characteristic(&self, id: CharId, page: Out<'_>) {
        let content = &*self.sim.content;
        let points = self.sim.world.char(id);
        let (whole, decimals) = self.fmt.skill_parts(i64::from(points.0));
        self.told(page, "almanac.level_now", format!("{whole}{decimals}"));
        let gives = pages::character::gives(content.chars.get(id), self.text);
        self.told(page, "almanac.effect", gives);
        let skills = content.skills.iter();
        let skills = skills.filter(|(_, def)| def.chars.iter().any(|(c, _)| *c == id));
        let skills = skills.map(|(skill, _)| plain(Entry::Skill(skill)));
        page.sections
            .push(self.section("almanac.raised_by", skills));
        page.sections.push(self.on_page(PageLayout::Character));
    }

    /// A piece of work: what it needs at the left, what goes in and comes out
    /// at the right.
    fn work(&self, action: ActionId, page: Out<'_>) {
        let content = &*self.sim.content;
        let own = self.recipe(action, None);
        page.facts.extend(own.facts.into_iter().map(|fact| Told {
            label: fact.label,
            value: fact.value,
            copper: None,
        }));
        let needs = Section {
            rows: own.needs,
            ..self.section("almanac.requirements", [])
        };
        page.left.push(needs);
        page.sections.push(own.materials);
        page.sections.extend(own.gives);
        // What a building does is on its own page.
        let built = content.actions.get(action).project;
        let built = built.map(|p| plain(Entry::Project(p)));
        page.sections.push(self.section("almanac.gives", built));
        let herd = content.actions.get(action).herd.as_ref();
        let kinds = content.species.names.ids();
        let kinds = kinds.filter(|id| herd.is_some_and(|h| is_for_kind(content, h, *id)));
        let animals = kinds.chain(herd.and_then(|h| h.tames));
        let animals = animals.map(|id| plain(Entry::Animal(id)));
        page.sections.push(self.section("almanac.animals", animals));
    }

    fn building(&self, project: ProjectId, page: Out<'_>) {
        let content = &*self.sim.content;
        let def = content.projects.get(project);
        let at = |ql: u32| {
            let words = homestead::gives(def, Ql(ql * Ql::SCALE), self.text, self.fmt);
            words.join(" · ")
        };
        let (low, high) = (at(20), at(100));
        let yours = self.sim.world.projects.built.get(&project);
        if let Some(ql) = yours.filter(|_| low != high) {
            let value = homestead::gives(def, *ql, self.text, self.fmt).join(" · ");
            let ql = self.fmt.count(i64::from(ql.0 / Ql::SCALE));
            self.told_of(page, ("almanac.effect_yours", "ql", &ql), value);
        }
        if low == high {
            if !low.is_empty() {
                self.told(page, "almanac.effect", low);
            }
        } else {
            // Of one that stands, what it gives now and at its best.
            let first = yours.is_none().then_some((20, low));
            for (ql, value) in first.into_iter().chain([(100, high)]) {
                let ql = self.fmt.count(ql);
                self.told_of(page, ("almanac.effect_at", "ql", &ql), value);
            }
        }
        self.station(project, page);
        if let Some(action) = improve::action_of(content, project) {
            let own = self.of.index.needs.get(&Entry::Project(project));
            let own = own.into_iter().flatten();
            let own = own.filter(|need| need.role == Role::Upgrade);
            let each = |what: Entry| match (what, content.actions.get(action).inputs.first()) {
                (Entry::Item(_), Some(Input::Item { count, .. })) => self.takes_n(*count),
                _ => String::new(),
            };
            let rows = own.map(|need| (need.at, each(need.at), String::new()));
            page.sections
                .push(self.section("almanac.upgrading", rows.collect::<Vec<_>>()));
        }
        if let Some(&action) = self.of.index.builders.get(&project) {
            page.recipes = vec![self.recipe(action, None)];
            page.recipes_title = self.text.get("almanac.builds_from");
        }
        let of = |p: ProjectId| {
            let station = content.projects.get(p).station.as_ref();
            station.map(|s| (s.of, s.grade))
        };
        let mut grades = None;
        if let Some((own, _)) = of(project) {
            let all = content.projects.names.ids();
            let all = all.filter(|p| *p != project);
            let same = all.filter_map(|p| of(p).filter(|(s, _)| *s == own).map(|s| (s.1, p)));
            let mut same: Vec<(u8, ProjectId)> = same.collect();
            same.sort_unstable();
            let same = same.into_iter().map(|(_, p)| plain(Entry::Project(p)));
            grades = Some(self.section("almanac.grades", same));
        }
        // Under what it is built from, the work done there comes first.
        if page.recipes.is_empty() {
            page.left.extend(grades.take());
        }
        let work = content.actions.iter();
        let work = work.filter(|(_, d)| Index::is_work(d) && done_at(content, d, project));
        let mut work: Vec<(SkillId, Pts, Entry)> = work
            .map(|(id, d)| (d.skill, pages::needs_level(d), Entry::Recipe(id)))
            .collect();
        work.sort();
        let work = work.into_iter().map(|(.., e)| plain(e));
        page.sections.push(self.section("almanac.work", work));
        page.sections.extend(grades);
        page.sections.push(self.asked(Entry::Project(project)));
    }

    /// What station `project` asks, and how much faster work is there than at the
    /// grade under it.
    fn station(&self, project: ProjectId, page: Out<'_>) {
        let (content, world) = (&*self.sim.content, &self.sim.world);
        let Some(own) = &content.projects.get(project).station else {
            return;
        };
        // The station says it itself, for all its grades.
        let lit = fires::needs(content, own.of);
        let log = fires::basic(content).filter(|_| lit);
        let log = log.map(|log| (Entry::Kind(log), String::new(), self.role(Role::Fuel)));
        page.left.push(self.section("almanac.requirements", log));
        let grades = content.projects.iter().filter_map(|(id, def)| {
            let station = def.station.as_ref()?;
            (station.of == own.of && station.grade < own.grade).then_some((station, id))
        });
        let Some((under, below)) = grades.max_by_key(|(station, _)| station.grade) else {
            return;
        };
        let built = |p: ProjectId| world.projects.built.get(&p).copied();
        // What it is faster by at quality `ql`, with a fire of `heat`.
        let faster = |ql: Ql, heat: Mult| {
            let ours = homestead::faster_at(own, ql, heat);
            let theirs = homestead::faster_at(under, built(below).unwrap_or(ql), heat);
            food::share(Mult(ours.0.saturating_sub(theirs.0)), self.fmt)
        };
        let whole = |ql: u32| Ql(ql * Ql::SCALE);
        let (low, high) = built(project).map_or((whole(20), whole(100)), |ql| (ql, ql));
        let range = |heat: Mult| self.range(faster(low, heat), &faster(high, heat));
        let needs = self.of.index.needs.get(&Entry::Project(project));
        let fuels = needs
            .into_iter()
            .flatten()
            .filter_map(|need| match need.at {
                Entry::Item(item) => fires::fuel(content, item).map(|(heat, _)| heat),
                _ => None,
            });
        let hottest = fuels.max().unwrap_or(Mult::ZERO);
        let least = if lit {
            content.tuning.fires.heat
        } else {
            Mult::ZERO
        };
        let (plain, hot) = (range(least), range(hottest));
        let nothing = food::share(Mult::ZERO, self.fmt);
        if hot == nothing {
            return;
        }
        let name = super::name(content, Entry::Project(below), self.text);
        let more = plain != hot;
        self.told_of(page, ("almanac.faster_than", "name", &name), plain);
        if more {
            self.told(page, "almanac.hottest", hot);
        }
    }

    fn system(&self, id: PageId, page: Out<'_>) {
        let content = &*self.sim.content;
        let laid = |layout| index::laid_out(content, layout) == Some(id);
        let def = content.pages.get(id);
        let level = |s: &SkillId| {
            let level = self.level(self.sim.world.skill(*s));
            (Entry::Skill(*s), level, String::new())
        };
        let skills = def.hosts.iter().map(level);
        page.left.push(self.section("almanac.skills", skills));
        if laid(PageLayout::Combat) {
            let mut areas: Vec<AreaId> = content.areas.names.ids().collect();
            areas.sort_by_key(|id| {
                let asked = content.areas.get(*id).requires.iter();
                asked.filter_map(pages::level_asked).max()
            });
            let areas = areas.into_iter().map(|id| plain(Entry::Area(id)));
            page.sections.push(self.section("almanac.places", areas));
        }
        if laid(PageLayout::Pens) {
            let mut animals: Vec<SpeciesId> = content.species.names.ids().collect();
            animals.sort_by_key(|id| content.species.get(*id).level);
            let animals = animals.into_iter().map(|id| plain(Entry::Animal(id)));
            page.sections.push(self.section("almanac.animals", animals));
        }
        if laid(PageLayout::Character) {
            let all = content.chars.names.ids().map(Entry::Char);
            page.left
                .push(self.section("almanac.characteristics", all.map(plain)));
            // It tells how often a lucky moment comes.
            let rare = self.section("almanac.systems", [plain(Entry::Rare)]);
            page.sections.push(rare);
        }
    }

    fn creature(&self, foe: CreatureId, page: Out<'_>) {
        let (content, sim) = (&*self.sim.content, self.sim);
        if let Some(threat) = combat::threat_view(sim, foe, None, self.text) {
            self.told(page, "almanac.strength", threat.word);
        }
        for fact in combat::creature_facts(sim, foe, self.text, self.fmt) {
            page.facts.push(Told {
                label: fact.label,
                value: fact.value,
                copper: None,
            });
        }
        let homes = index::homes(content, foe);
        for (area, lives) in &homes {
            if let Lives::Beast(level) = lives {
                let fighting = content.tuning.combat.fighting;
                let own = fighting.map_or(Pts::ZERO, |s| sim.world.skill(s));
                let own_level = fighting.map(|s| {
                    let level = self.level(*level);
                    (Entry::Skill(s), level, String::new())
                });
                page.left
                    .push(self.section("almanac.requirements", own_level));
                let beast = hunt::beast(sim, (*level, *area, foe), own, self.text);
                // What it waits for is among the requirements.
                if own >= *level {
                    self.told(page, "almanac.beaten", beast.note);
                }
                money(page, self.text.get("combat.beast.pays"), beast.prize);
            }
        }
        let homes = homes.into_iter().map(|(area, lives)| {
            let note = self.lives(lives);
            (Entry::Area(area), note, String::new())
        });
        page.left.push(self.section("almanac.places", homes));
        self.left_by(foe, page);
    }

    /// How a creature lives in a place, in a word.
    fn lives(&self, lives: Lives) -> String {
        match lives {
            Lives::Often(weight, all) => combat::share_text(weight, all, self.fmt),
            Lives::Beast(_) => self.text.get("combat.beast.word"),
            Lives::Camp => self.text.get("almanac.camp"),
        }
    }

    fn place(&self, area: AreaId, page: Out<'_>) {
        let (content, sim) = (&*self.sim.content, self.sim);
        let def = content.areas.get(area);
        if let Some((least, most)) = def.ql {
            let of = |ql: Ql| ql.0 / Ql::SCALE;
            let range = self.between(of(least), of(most));
            self.told(page, "almanac.drop_quality", range);
        }
        page.left.push(self.requires(&def.requires));
        let all = index::lives_in(content, area);
        let creatures = all.iter().map(|&(foe, lives)| {
            let threat = combat::threat_view(sim, foe, None, self.text);
            let note = threat.map_or_default(|t| t.word);
            (Entry::Creature(foe), self.lives(lives), note)
        });
        page.sections
            .push(self.section("almanac.creatures", creatures));
        let chests = def.camp.iter().flat_map(|camp| camp.chests);
        let chests = chests.map(|c| plain(Entry::Casket(c)));
        page.left.push(self.section("almanac.chests", chests));
        let drops = all.iter().flat_map(|(foe, _)| {
            let own = self.of.index.gives.get(&Entry::Creature(*foe));
            own.into_iter().flatten()
        });
        page.sections
            .push(self.section("almanac.drops", drops.map(|gift| plain(gift.at))));
        page.sections.push(self.on_page(PageLayout::Combat));
    }

    fn animal(&self, species: SpeciesId, page: Out<'_>) {
        let content = &*self.sim.content;
        let (def, ranch) = (content.species.get(species), &content.tuning.ranch);
        let grown = |female: bool| pages::ranch::grown_name(self.sim, species, female, self.text);
        let pens = def.beast.is_none();
        if def.sold {
            for female in [true, false] {
                let price = rules::ranch::price(content, &self.sim.world, species, female);
                let words = [("name", &grown(female) as _)];
                let label = self.text.ctx().text_with("almanac.price_of", &words);
                money(page, label, price.0);
            }
        }
        if pens {
            let (least, most) = def.young;
            let young = self.between(least.into(), most.into());
            self.told(page, "almanac.young", young);
            // check-text: not player text, text keys
            let key = if def.hatches {
                "almanac.hatching"
            } else {
                "almanac.carrying"
            };
            self.told(page, key, self.time(def.carries.into()));
            self.told(page, "almanac.growing", self.time(def.grows.into()));
        }
        let level = def.sold.then_some((ranch.skill, def.level));
        let level = level.map(|(s, level)| (Entry::Skill(s), self.level(level), String::new()));
        page.left.push(self.section("almanac.requirements", level));
        let tames = self.of.index.tames.get(&species).into_iter().flatten();
        let taming = self.text.get("almanac.taming");
        let tames = tames.map(|a| (Entry::Recipe(*a), String::new(), taming.clone()));
        let own = index::laid_out(content, PageLayout::Pens).map(Entry::System);
        // check-text: not player text, text keys
        let how = match (def.sold, pens) {
            (true, _) => "almanac.bought",
            (false, true) => "almanac.bred",
            (false, false) => "",
        };
        let own = own.filter(|_| !how.is_empty());
        let own = own.map(|e| (e, String::new(), self.text.get(how)));
        let sources = own.into_iter().chain(tames);
        page.left.push(self.section("almanac.sources", sources));
        let gives = def.gives.iter().map(|product| {
            let every = self.time(product.every.into());
            let of = if product.female {
                grown(true)
            } else {
                self.text.get("almanac.any_animal")
            };
            let of = of.to_lowercase();
            let words = [("time", &every as _), ("name", &of as _)];
            let every = self.text.ctx().text_with("almanac.every", &words);
            (Entry::Item(product.item), every, String::new())
        });
        page.sections.push(self.section("almanac.gives", gives));
        let work = content.actions.iter();
        let work = work.filter(|(_, d)| {
            let herd = d.herd.as_ref();
            herd.is_some_and(|h| is_for_kind(content, h, species))
        });
        let work = work.filter(|(_, d)| Index::is_work(d));
        let mut work: Vec<(Pts, ActionId)> =
            work.map(|(id, d)| (pages::needs_level(d), id)).collect();
        work.sort();
        let work = work.into_iter().map(|(_, id)| plain(Entry::Recipe(id)));
        page.sections.push(self.section("almanac.work", work));
        page.sections.push(self.on_page(PageLayout::Pens));
    }

    fn crop(&self, crop: CropId, page: Out<'_>) {
        let content = &*self.sim.content;
        let def: &CropDef = content.crops.get(crop);
        let count = |n: u32| self.fmt.count(i64::from(n));
        self.told(page, "almanac.growing", self.time(def.grow.into()));
        self.told(page, "almanac.sown", count(def.seed));
        let harvest = self.between(def.gives.0, def.gives.1);
        self.told(page, "almanac.harvest", harvest);
        self.told(page, "almanac.care", count(def.care.into()));
        // check-text: not player text, text keys
        let seasons = if def.seasons.len() == 4 {
            self.text.get("almanac.all_seasons")
        } else {
            let names = def.seasons.iter();
            let names = names.map(|s| self.text.get(&format!("season.{}", s.id())));
            names.collect::<Vec<_>>().join(", ")
        };
        self.told(page, "almanac.seasons", seasons);
        if !def.garden {
            // check-text: not player text, a text key
            let family = self.text.get(&format!("family.{}", def.family));
            self.told(page, "almanac.family", family);
        }
        let skill = farm::skill_of(content, def.garden);
        let skill = skill.map(|s| (Entry::Skill(s), self.level(def.level), String::new()));
        page.left.push(self.section("almanac.requirements", skill));
        page.sections.push(self.gives(Entry::Crop(crop)));
        page.sections.push(self.takes(Entry::Crop(crop)));
        let taken = self.of.index.takers(content, def.item);
        // Not what it grows from itself.
        let taken: Vec<_> = taken
            .into_iter()
            .filter(|(_, need)| need.at != Entry::Crop(crop))
            .collect();
        page.sections
            .extend(self.taken(&taken, Entry::Item(def.item)));
    }

    fn shop(&self, shop: ShopId, page: Out<'_>) {
        let content = &*self.sim.content;
        let world = &self.sim.world;
        let (mut rows, mut taught) = (Vec::new(), Vec::new());
        let mut growth: Vec<Mult> = Vec::new();
        for (place, offer) in (0u16..).zip(&content.shops.get(shop).offers) {
            let bought = shop::bought(world, shop, place, offer);
            let copper = shop::cost_at(offer, bought).0;
            let sold_out = shop::left(world, offer, bought) == Some(0);
            let price = |entry: Entry| Row {
                pays: (!sold_out).then_some(copper),
                locked: self.waits(&offer.requires),
                ..self.row(entry)
            };
            match &offer.give {
                // Nor does the shop show what nothing uses yet.
                Give::Item { item, .. } if pages::has_use(content, *item) => {
                    let row = price(Entry::Item(*item));
                    let packed = offer.pack > 1;
                    let amount = if packed {
                        self.times(offer.pack)
                    } else {
                        String::new()
                    };
                    rows.push(Row { amount, ..row });
                }
                Give::Lesson(skill) => {
                    let row = price(Entry::Skill(*skill));
                    let own = offer.requires.iter().find_map(|req| match req {
                        Req::Skill(s, level) if s == skill => Some(*level),
                        _ => None,
                    });
                    // The row's name is the skill already.
                    let locked = match own {
                        Some(level) if self.sim.world.skill(*skill) < level => self.level(level),
                        _ => row.locked,
                    };
                    let amount = if sold_out {
                        self.text.get("refused.sold_out")
                    } else {
                        String::new()
                    };
                    taught.push(offer);
                    grows(&mut growth, offer);
                    rows.push(Row {
                        amount,
                        locked,
                        ..row
                    });
                }
                Give::BankSlots(n) => {
                    // check-text: not player text, a word's place
                    let words = [("count", n as _)];
                    let label = self.text.ctx().text_with("shop.bank_slots", &words);
                    if sold_out {
                        page.facts.push(Told {
                            label,
                            value: self.text.get("refused.sold_out"),
                            copper: None,
                        });
                    } else {
                        money(page, label, copper);
                        grows(&mut growth, offer);
                    }
                }
                Give::Item { .. } | Give::Upgrade(_) => {}
            }
        }
        for mult in growth {
            let mult = pages::shop::mult_text(mult, self.fmt);
            let words = [("mult", &mult as _)];
            let value = self.text.ctx().text_with("almanac.each_time", &words);
            self.told(page, "almanac.growth", value);
        }
        self.lessons(&taught, page);
        let empty = self.section("almanac.sells", []);
        page.sections.push(Section { rows, ..empty });
    }

    /// What the lessons of `offers` do, and what they come to cost.
    fn lessons(&self, offers: &[&Offer], page: Out<'_>) {
        let Some(def) = &self.sim.content.lessons else {
            return;
        };
        let Some(offer) = offers.first() else {
            return;
        };
        let most = u32::from(def.most);
        let words = [("n", &most as _)];
        let all = self.text.ctx().text_with("almanac.lesson_all", &words);
        let first = self.text.get("almanac.lesson_first");
        for (label, n) in [(first, 1), (all, most)] {
            let share = pages::coats::percent(lessons::share_of(def, n).0.into(), self.fmt);
            let words = [("share", &share as _)];
            page.facts.push(Told {
                label,
                value: self.text.ctx().text_with("almanac.faster", &words),
                copper: None,
            });
        }
        let last = most.saturating_sub(1);
        let cost = shop::cost_at(offer, last);
        if offers.iter().all(|o| shop::cost_at(o, last) == cost) {
            money(page, self.text.get("almanac.lesson_last"), cost.0);
        }
    }

    fn casket(&self, casket: CasketId, page: Out<'_>) {
        let content = &*self.sim.content;
        let def = content.caskets.get(casket);
        // The last draw gives the part of a copper to nobody, the first to all.
        let least = caskets::money(u32::MAX, (def.coins.0, def.coins.0)).0;
        let most = caskets::money(0, (def.coins.1, def.coins.1)).0;
        if most > 0 {
            money(page, self.text.get("almanac.least_money"), least);
            money(page, self.text.get("almanac.most_money"), most);
        }
        if def.from.is_some() {
            self.told(page, "almanac.found_every", self.time(def.every));
        }
        if def.map.0 > 0 {
            self.told(page, "almanac.map", self.fmt.chance(def.map.0));
            let (least, most) = def.steps;
            let steps = self.between(least.into(), most.into());
            self.told(page, "almanac.trail", steps);
        }
        let from = def.from.map(|(skill, level)| {
            let level = self.level(level);
            (Entry::Skill(skill), level, String::new())
        });
        let all = content.caskets.iter();
        let before = all.filter(|(_, c)| c.ends == Some(casket));
        let trail = self.text.get("almanac.trail_end");
        let before = before.map(|(id, _)| (Entry::Casket(id), String::new(), trail.clone()));
        let areas = content.areas.iter();
        let areas = areas.filter(|(_, a)| {
            let camp = a.camp.as_ref();
            camp.is_some_and(|camp| camp.chests.contains(&casket))
        });
        let camp = self.text.get("almanac.camp");
        let areas = areas.map(|(id, _)| (Entry::Area(id), String::new(), camp.clone()));
        let sources = from.into_iter().chain(before).chain(areas);
        page.left.push(self.section("almanac.sources", sources));
        let ends = def.ends.map(|c| plain(Entry::Casket(c)));
        page.left.push(self.section("almanac.trail_end", ends));
    }

    /// Any of a kind, or the tools of one.
    fn kind(&self, entry: Entry, page: Out<'_>) {
        let content = &*self.sim.content;
        let members = self.of.members(content, entry);
        let held: u64 = members.iter().map(|i| super::held(self.sim, *i)).sum();
        self.told(
            page,
            "almanac.you_have",
            pages::bundles::many(self.fmt, held),
        );
        let items = members.iter().copied().map(Entry::Item);
        page.sections
            .push(self.section("almanac.items", items.map(plain)));
        let trains = self.of.index.trains.iter();
        let trains = trains.filter(|(_, all)| all.contains(&entry));
        let skills = trains.map(|(skill, _)| plain(Entry::Skill(*skill)));
        page.left.push(self.section("almanac.raises", skills));
        if matches!(entry, Entry::Tool(_)) {
            let by = self.of.index.into.get(&entry).into_iter().flatten();
            let skills = by.filter_map(|need| match need.at {
                Entry::Recipe(a) => Some(Entry::Skill(content.actions.get(a).skill)),
                _ => None,
            });
            page.left
                .push(self.section("almanac.skills", skills.map(plain)));
        }
    }
}
