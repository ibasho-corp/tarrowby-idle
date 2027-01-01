//! The ranch's herd book (`docs/design/ranch.md` §5): a row for each kind of
//! animal with the best numbers owned and its coats, which a player reads as
//! its colors, the ones never owned in shadow, and what owning all of them
//! gives for good. A kind never owned has a padlock. And the news of a coat
//! owned for the first time.

use rules::content::kinds::action::Req;
use rules::content::kinds::page::PageLayout;
use rules::mods::{Op, Target};
use rules::ranch::{Animal, RanchEvent, bred_price, coats};
use rules::units::Mult;
use rules::{Event, Refusal, Sim, SpeciesId};
use serde::Serialize;

use super::ranch::{Act, Pick, icon};
use super::{Place, closed, rares, refusal_text};
use crate::fmt::Fmt;
use crate::text::Text;
use crate::view::IconRef;

/// A coat of a kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CoatView {
    /// Its picture's id.
    pub picture: String,
    /// Its name.
    pub name: String,
    /// Whether one was ever owned.
    pub owned: bool,
}

/// A kind of animal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KindView {
    /// Its id.
    pub id: String,
    /// Its icon, where a coat has no picture.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// The best numbers owned; empty while it has a padlock.
    pub best: String,
    /// How many of its coats are missing; while it has a padlock, what opens
    /// it.
    pub count: String,
    /// What the whole set gives.
    pub gives: String,
    /// Whether the set is whole.
    pub whole: bool,
    /// Whether it has a padlock: none was ever owned.
    pub locked: bool,
    /// Its coats, the plainest first.
    pub coats: Vec<CoatView>,
    /// Where a click leads: its pen, or where it is bought or tamed.
    pub leads: String,
    /// Its hit's item.
    #[serde(skip)]
    pub hit: u32,
}

/// The herd book, open.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BookView {
    /// How many sets are whole, of how many.
    pub count: String,
    /// What a set is for, and what the rarer coats sell for.
    pub about: String,
    /// What an animal's numbers do.
    pub numbers: String,
    /// The kinds, in the ranch's order.
    pub kinds: Vec<KindView>,
}

/// The kinds of animals, in the ranch's order: a row each.
pub fn kinds(sim: &Sim) -> Vec<SpeciesId> {
    let species = &sim.content.species;
    let mut all: Vec<SpeciesId> = species.names.ids().collect();
    all.sort_by_key(|&id| (species.get(id).sort, id));
    all
}

/// The place of `species` among the rows.
pub fn place(sim: &Sim, species: SpeciesId) -> Option<u16> {
    let at = kinds(sim).iter().position(|&id| id == species)?;
    u16::try_from(at).ok()
}

// check-text: not a data name, text keys
fn name(sim: &Sim, species: SpeciesId, text: &Text<'_>) -> String {
    text.get(&format!("species.{}", sim.content.species.get(species).id))
}

/// The name of a coat of `species`.
// check-text: not a data name, text keys
pub fn coat_name(sim: &Sim, species: SpeciesId, coat: u8, text: &Text<'_>) -> String {
    let id = &sim.content.species.get(species).id;
    text.get(&format!("species.{id}.coat.{coat}"))
}

/// A share of ten-thousandths, whole percents without a decimal.
pub(super) fn percent(share: i64, fmt: &Fmt) -> String {
    if share % 100 == 0 {
        format!("{}%", share.abs() / 100)
    } else {
        super::gear_facts::percent(share, fmt)
    }
}

/// What `coat` adds to the price of any animal that is sold, in percent;
/// none for a plain one.
fn adds(sim: &Sim, coat: u8, fmt: &Fmt) -> Option<String> {
    let price = i64::from(coats::price(&sim.content, coat).0);
    let more = price - i64::from(Mult::SCALE);
    (more > 0).then(|| percent(more, fmt))
}

/// What `coat` adds to the price of one of `species`; none for a plain one,
/// or a beast, which is never sold.
pub fn dearer(sim: &Sim, species: SpeciesId, coat: u8, fmt: &Fmt) -> Option<String> {
    let sold = sim.content.species.get(species).beast.is_none();
    adds(sim, coat, fmt).filter(|_| sold)
}

/// What Ranching adds to the price of `animal`; none for one that isn't well
/// bred, or a beast, which is never sold.
pub fn bred(sim: &Sim, animal: &Animal, fmt: &Fmt) -> Option<String> {
    let sold = sim.content.species.get(animal.species).beast.is_none();
    let price = bred_price(&sim.content, &sim.world, animal);
    let more = i64::from(price.0) - i64::from(Mult::SCALE);
    (sold && more > 0).then(|| percent(more, fmt))
}

/// What the whole set of `species` gives, in words.
// check-text: not a data name, text keys
pub fn gives(sim: &Sim, species: SpeciesId, text: &Text<'_>, fmt: &Fmt) -> String {
    let content = &sim.content;
    let def = content.species.get(species);
    let mut what: Vec<String> = Vec::new();
    let (mut key, mut by) = ("", 0);
    for m in &def.set {
        let Op::Pct(share) = m.op else {
            continue;
        };
        by = i64::from(share);
        match m.target {
            Target::Gives(_) => {
                key = "coats.more";
                what.push(text.get(&format!("species.{}.goods", def.id)));
            }
            Target::Strikes(_) => key = "coats.harder",
            _ => {
                key = "coats.faster";
                let gift = super::gear_facts::gift(content, &m.target, m.op, text, fmt);
                what.extend(gift.map(|fact| fact.label.to_lowercase()));
            }
        }
    }
    if key.is_empty() {
        return String::new();
    }
    let all = what.join(&text.get("combat.drop_sep"));
    let words = [("what", &all as _), ("more", &percent(by, fmt) as _)];
    text.ctx().text_with(key, &words)
}

/// The works that win `species`, as what they ask for.
fn taming(sim: &Sim, species: SpeciesId) -> Vec<(rules::ActionId, &[Req])> {
    let all = sim.content.actions.iter();
    let own = all.filter(|(_, a)| a.herd.as_ref().is_some_and(|h| h.tames == Some(species)));
    own.map(|(id, a)| (id, &a.requires[..])).collect()
}

/// What `species`, never owned, waits for: the level it is sold or tamed at;
/// with that reached, nothing but to be owned.
fn opens(sim: &Sim, species: SpeciesId, text: &Text<'_>) -> String {
    let def = sim.content.species.get(species);
    let ranching = sim.content.tuning.ranch.skill;
    let waits = if def.sold {
        let req = Refusal::Locked(Req::Skill(ranching, def.level));
        (sim.world.skill(ranching) < def.level).then(|| refusal_text(sim, &req, text))
    } else {
        let works = taming(sim, species);
        closed::opens_first(sim, works.iter().map(|(_, reqs)| *reqs), text)
    };
    waits.unwrap_or_else(|| text.get("coats.never"))
}

/// The ranch's Pens tab, where the herd book opens.
pub fn pens(sim: &Sim) -> Option<Place> {
    let of = |(_, page): (_, &rules::content::kinds::page::PageDef)| {
        let tab = page.tabs.iter();
        let tab = tab
            .clone()
            .position(|t| t.layout == Some(PageLayout::Pens))?;
        Some(Place {
            page: page.id.clone(),
            tab: u8::try_from(tab).unwrap_or(0),
            ..Place::default()
        })
    };
    sim.content.pages.iter().find_map(of)
}

/// Where `species` is bought and bred, or tamed.
fn found_at(sim: &Sim, species: SpeciesId) -> Place {
    let content = &sim.content;
    let tame = taming(sim, species).first().map(|(action, _)| *action);
    let tame = tame.filter(|_| !content.species.get(species).sold);
    tame.and_then(|action| rares::place_of(sim, action))
        .or_else(|| pens(sim))
        .unwrap_or_default()
}

/// What a click on the row of `species` does: it shows the pen or the den
/// that holds one, else where it is had.
pub fn act(sim: &Sim, species: SpeciesId) -> Act {
    let mut animals = sim.world.ranch.animals.values();
    let home = animals.find(|a| a.species == species).map(|a| a.home);
    home.map_or_else(
        || Act::Go(found_at(sim, species)),
        |home| Act::Pick(Pick::Pen(home)),
    )
}

/// The best numbers of `species` that were owned, in words.
fn best(sim: &Sim, species: SpeciesId, text: &Text<'_>) -> String {
    let Some(line) = sim.world.ranch.book.get(&species) else {
        return String::new();
    };
    let [a, b, c] = line.best;
    if sim.content.species.get(species).beast.is_some() {
        let words = [("c", &c as _)];
        return text.ctx().text_with("ranch.best_beast", &words);
    }
    let words = [("a", &a as _), ("b", &b as _), ("c", &c as _)];
    text.ctx().text_with("ranch.best", &words)
}

/// A row of the book, whose hit is `item`.
// check-text: not player text, a picture's id
fn kind(sim: &Sim, (species, hit): (SpeciesId, u32), text: &Text<'_>, fmt: &Fmt) -> KindView {
    let def = sim.content.species.get(species);
    let owned = coats::count(&sim.world, species);
    let missing = coats::all().len().saturating_sub(owned.into());
    KindView {
        id: def.id.clone(),
        icon: icon(def),
        name: name(sim, species, text),
        best: if owned == 0 {
            String::new()
        } else {
            best(sim, species, text)
        },
        count: match (owned, missing) {
            (0, _) => opens(sim, species, text),
            (_, 0) => text.get("coats.whole"),
            (_, n) => text.ctx().text_with("coats.missing", &[("n", &n)]),
        },
        gives: gives(sim, species, text, fmt),
        whole: missing == 0,
        locked: owned == 0,
        coats: coats::all()
            .map(|coat| CoatView {
                picture: format!("{}.{coat}", def.id),
                name: coat_name(sim, species, coat, text),
                owned: coats::owned(&sim.world, species, coat),
            })
            .collect(),
        leads: match act(sim, species) {
            Act::Go(place) => {
                let page = text.get(&format!("page.{}", place.page));
                text.ctx().text_with("pets.go", &[("page", &page)])
            }
            _ => text.get("hint.pen"),
        },
        hit,
    }
}

/// The herd book of `sim`'s world, its rows' hits from `first` on.
pub fn build(sim: &Sim, first: u32, text: &Text<'_>, fmt: &Fmt) -> BookView {
    let kinds = kinds(sim).into_iter().zip(first..);
    let kinds: Vec<KindView> = kinds.map(|one| kind(sim, one, text, fmt)).collect();
    let whole = kinds.iter().filter(|k| k.whole).count();
    let words = [("whole", &whole as _), ("all", &kinds.len() as _)];
    let more = |coat| adds(sim, coat, fmt).unwrap_or_else(|| percent(0, fmt));
    BookView {
        count: text.ctx().text_with("coats.count", &words),
        about: text
            .ctx()
            .text_with("coats.about", &[("third", &more(2)), ("fourth", &more(3))]),
        numbers: text.get("ranch.about_numbers"),
        kinds,
    }
}

/// The news of a coat owned for the first time, or of a set that is whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    /// What happened.
    pub words: String,
    /// The line under it.
    pub under: String,
    /// The kind's icon id.
    pub icon: String,
    /// The kind.
    pub species: SpeciesId,
}

/// The news in `event`, if it is of a coat.
pub fn news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<News> {
    match event {
        Event::Ranch(RanchEvent::Coat {
            species,
            coat,
            whole,
        }) => Some(told(sim, *species, &[*coat], *whole, text)),
        _ => None,
    }
}

/// The news that `new` coats of `species` were owned for the first time, and
/// whether its set became `whole` by it.
pub fn told(sim: &Sim, species: SpeciesId, new: &[u8], whole: bool, text: &Text<'_>) -> News {
    let ctx = text.ctx();
    let kind = name(sim, species, text);
    let (words, under) = if whole {
        let gives = gives(sim, species, text, &Fmt::of(ctx));
        (ctx.text_with("coats.now_whole", &[("kind", &kind)]), gives)
    } else {
        let coats = new.iter().map(|&coat| coat_name(sim, species, coat, text));
        let coats = coats.collect::<Vec<_>>().join(&text.get("combat.drop_sep"));
        let coats = coats.to_lowercase();
        let owned = coats::count(&sim.world, species);
        let of = coats::all().len();
        (
            ctx.text_with("coats.new", &[("kind", &kind), ("coats", &coats)]),
            ctx.text_with("coats.owned", &[("n", &owned), ("of", &of)]),
        )
    };
    News {
        words,
        under,
        icon: icon(sim.content.species.get(species)).id,
        species,
    }
}

/// The coats in `bits`, a bit each, plainest first.
pub fn of_bits(bits: u8) -> Vec<u8> {
    coats::all()
        .filter(|coat| bits & (1 << coat) != 0)
        .collect()
}
