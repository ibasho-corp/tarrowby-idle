//! Sure material (ticket 0765): an item whose `sure_for` names the kinds it
//! stands for. The player puts one unit in the place of one ordinary unit of a
//! recipe that makes a single thing, and what comes out is Rare for certain,
//! now and then better.
//!
//! ```text
//! Fabled     = sure_fabled        whatever the job's difficulty
//! Masterwork = sure_masterwork    else Rare
//! ```
//!
//! It goes in as any rare unit does ([`super::pass`]): only when picked, one a
//! job, and a try that fails keeps it. It always lies in the bank as a Rare unit.

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input};
use crate::ids::ItemId;
use crate::state::Rarity;
use crate::units::Chance;

/// Whether `item` is a sure material.
#[must_use]
pub fn is_sure(content: &Content, item: ItemId) -> bool {
    !content.items.get(item).sure_for.is_empty()
}

/// Whether a unit of `item` stands for one of `input`: for a kind it takes, or for the
/// one item it takes, by that item's kinds.
#[must_use]
pub fn stands_for(content: &Content, item: ItemId, input: &Input) -> bool {
    let kinds = &content.items.get(item).sure_for;
    match input {
        Input::Tag { tag, .. } => kinds.contains(tag),
        Input::Item { item, .. } => {
            let mut own = content.items.get(*item).tags.iter();
            own.any(|tag| kinds.contains(tag))
        }
    }
}

/// Whether `def` makes one single thing, and nothing else, each time it works: only
/// such a recipe takes a sure material.
#[must_use]
pub fn makes_one(content: &Content, def: &ActionDef) -> bool {
    let [out] = def.outputs.as_slice() else {
        return false;
    };
    let one = out.count == (1, 1) && out.chance >= Chance::ONE;
    def.kind == ActionKind::Make
        && super::gives_rare(def)
        && one
        && !content.items.get(out.item).stack
}

/// The rarity a unit of `item` lies in the bank as, where any other's is `other`: a sure
/// material is always Rare.
#[must_use]
pub fn lies_as(content: &Content, item: ItemId, other: Rarity) -> Rarity {
    if is_sure(content, item) {
        Rarity::Rare
    } else {
        other
    }
}

/// The chance of each tier (Rare, Masterwork, Fabled) of a job with a sure material,
/// whose other rare units pass theirs on at `passes`. One of the three always comes.
#[must_use]
pub fn odds(content: &Content, passes: [Chance; 3]) -> [Chance; 3] {
    let tuning = &content.tuning.rarity;
    let [_, supreme, fantastic] = passes.map(|c| c.0);
    let one = Chance::ONE.0;
    let fabled = tuning.sure_fabled.0.0.saturating_add(fantastic).min(one);
    let masterwork = tuning.sure_masterwork.0.0.saturating_add(supreme);
    let masterwork = masterwork.min(one - fabled);
    [one - fabled - masterwork, masterwork, fabled].map(Chance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFile;
    use crate::content::fixtures::{PARTS, TINY};
    use crate::hold;
    use crate::sim::Sim;
    use crate::units::Ql;

    #[test]
    fn what_is_brought_in_is_rare_and_finds_room() {
        let sure = r#"(
            items: [(id: "fine", stack: true, sure_for: ["plank"], weight: "1kg", value: "1.00c",
                     icon: "log")],
            text: {"item.fine": "Fine board", "item.fine.about": "A board."},
        )"#;
        let files = [("tiny.ron", TINY), ("parts.ron", PARTS), ("sure.ron", sure)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let content = Content::build(&files).unwrap_or_else(|e| panic!("{e:?}"));
        let (fine, _) = content.items.find("fine").unwrap();
        let mut sim = Sim::new(content.into(), 1);
        sim.world.bank.slots = 0;
        let content = sim.content.clone();
        hold::bring_in(
            &content,
            &mut sim.world,
            (fine, Ql(300_000)),
            1,
            &mut crate::event::Discard,
        );
        assert_eq!(sim.world.bank.hold.len(), 0);
        let there: Vec<_> = sim.world.bank.stacks_of(fine).collect();
        assert_eq!(there.len(), 1);
        assert_eq!(there[0].0.rarity, Rarity::Rare);
    }
}
