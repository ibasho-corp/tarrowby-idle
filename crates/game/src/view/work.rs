//! How an action's work looks while it runs, as plain data (ticket 0516):
//! [`Motion::of`] is the one place that decides it, from the action's tab,
//! its tool and its station. The skin moves it
//! ([`crate::skin::glyph::work`]).

use rules::Content;
use rules::content::kinds::action::{ActionDef, ActionKind};
use serde::Serialize;

/// The motions work is shown by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Motion {
    /// The tool swings: work that nothing below fits.
    #[default]
    Swing,
    /// A hatchet at a tree.
    Fell,
    /// A pickaxe at rock.
    Mine,
    /// A hand picks one of what a walk finds, into a basket.
    Pick,
    /// A sickle cuts a plant that a hand holds.
    Cut,
    /// A spade goes in, levers, and tosses what it lifts.
    Dig,
    /// Bare hands take earth.
    Grub,
    /// A bobber dips, and a fish comes up on the line.
    Rod,
    /// A spear goes into the water.
    Spear,
    /// A trap is hauled up.
    Trap,
    /// Bare hands scoop a fish out.
    Scoop,
    /// A pan tosses its food.
    Pan,
    /// A pot is stirred.
    Pot,
    /// Food on a grate is turned with a fork.
    Roast,
    /// A loaf on a hot stone is turned with a peel.
    Bake,
    /// Fists work a dough.
    Knead,
    /// A knife slices on a board.
    Chop,
    /// A jug fills what it makes.
    Pour,
    /// A churn is worked.
    Churn,
    /// A quern turns, and flour sifts out.
    Mill,
    /// A saw goes back and forth.
    Saw,
    /// A knife draws shavings.
    Carve,
    /// A hammer drives nails.
    Nail,
    /// A hammer strikes hot metal.
    Forge,
    /// Ore melts in a crucible, bellows at the fire.
    Smelt,
    /// Parts are knocked together.
    Fit,
    /// A thing lies in the coals, bellows at the fire.
    Heat,
    /// A file goes back and forth over a thing.
    File,
    /// A hot thing goes down into a tub, and it steams.
    Quench,
    /// A hand rubs a thing with a cloth.
    Rub,
    /// A load is tipped on a road and patted flat, or a stone set in it.
    Lay,
    /// A hammer breaks stone.
    Break,
    /// Hands shape clay on a turning wheel.
    Throw,
    /// A hammer drives a chisel into stone.
    Chisel,
    /// A needle sews.
    Sew,
    /// Strands wind round each other.
    Twist,
    /// Something is ground in a mortar.
    Stir,
    /// A bow is drawn and let go at a mark.
    Shoot,
    /// Two hands milk into a pail.
    Milk,
    /// A hand held out to an animal strokes it.
    Stroke,
}

impl Motion {
    /// Whether it is a tool that swings, each blow jolting its place.
    pub const fn strikes(self) -> bool {
        matches!(self, Motion::Swing | Motion::Fell | Motion::Mine)
    }

    /// The motion of the step `id` of an upgrade.
    // check-text: not player text, the content's ids
    pub fn of_step(id: &str) -> Motion {
        match id {
            "heat" | "temper" | "fire" => Motion::Heat,
            "file" => Motion::File,
            "quench" | "steam" => Motion::Quench,
            "polish" | "sand" | "oil" | "smooth" | "press" | "burnish" => Motion::Rub,
            "trim" => Motion::Saw,
            "scrape" | "pare" => Motion::Carve,
            "darn" | "hem" | "stitch" => Motion::Sew,
            "pin" => Motion::Nail,
            // `patch`, and the steps of a trade still to come.
            _ => Motion::Fit,
        }
    }

    /// The motion of `def`; `armed` if the player has the tool it uses.
    // check-text: not player text, the content's ids
    pub fn of(content: &Content, def: &ActionDef, armed: bool) -> Motion {
        let tool = def.tool.as_ref();
        let tool = tool.map_or("", |t| content.tool_kinds.name(t.kind));
        let fire = def.station.is_some();
        let tab = def.tab.as_deref().unwrap_or("");
        match (tab, tool) {
            (_, "bow") => Motion::Shoot,
            (_, "felling") => Motion::Fell,
            (_, "mining") => Motion::Mine,
            ("roads", _) => Motion::Lay,
            ("yard", _) => Motion::Break,
            // A pan in a brook, a sieve.
            ("prospect", _) => Motion::Scoop,
            ("herbs" | "woodland", _) | ("herd", "sickle") if armed => Motion::Cut,
            ("forage" | "herbs" | "woodland", _) => Motion::Pick,
            ("milking", _) => Motion::Milk,
            ("herd", _) if def.kind == ActionKind::Gather => Motion::Pick,
            ("herd" | "taming" | "pens", _) => Motion::Stroke,
            ("dig", _) if armed => Motion::Dig,
            ("fields", _) => Motion::Dig,
            ("garden", _) => Motion::Cut,
            // Planting and tending too: hands in the earth.
            ("dig" | "grove", _) => Motion::Grub,
            (_, "fishing_rod") => Motion::Rod,
            (_, "fishing_spear") => Motion::Spear,
            (_, "fish_trap") => Motion::Trap,
            ("waters", _) => Motion::Scoop,
            (_, "frying_pan") => Motion::Pan,
            (_, "cooking_pot") => Motion::Pot,
            (_, "quern") => Motion::Mill,
            (_, "needle") => Motion::Sew,
            // String, cord and rope are twisted by hand.
            (_, "spindle" | "loom") | ("cloth", "") => Motion::Twist,
            (_, "mortar") => Motion::Stir,
            ("substances" | "healing", _) => Motion::Rub,
            ("pits" | "jars", _) => Motion::Fit,
            (_, "saw") => Motion::Saw,
            ("beverages", _) => Motion::Pour,
            ("corpses", _) | ("hot_food", "carving_knife") => Motion::Chop,
            ("baking", _) if fire => Motion::Bake,
            ("baking", _) => Motion::Knead,
            ("hot_food" | "dairy", _) if fire => Motion::Roast,
            ("hot_food", _) => Motion::Chop,
            ("dairy", _) => Motion::Churn,
            (_, "stone_chisel") => Motion::Chisel,
            ("shape", _) => Motion::Throw,
            (_, "carving_knife") => Motion::Carve,
            (_, "hammer") if fire => Motion::Forge,
            (_, "hammer") => Motion::Nail,
            ("jewelry" | "locks", "file") => Motion::File,
            ("smelt", _) => Motion::Smelt,
            ("fires" | "charcoal" | "fire", _) if fire => Motion::Heat,
            ("charcoal", _) => Motion::Heat,
            ("improve", _) if fire => Motion::Forge,
            ("improve", _) => Motion::Carve,
            ("blacksmithing" | "mill" | "fires" | "masonry" | "stations", _) => Motion::Fit,
            _ => Motion::Swing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;

    /// The kinds of work done under the sky.
    const OUTDOORS: [ActionKind; 5] = [
        ActionKind::Gather,
        ActionKind::Prospect,
        ActionKind::Grow,
        ActionKind::Practice,
        ActionKind::Tend,
    ];

    #[test]
    fn every_action_of_the_game_has_a_motion_of_its_own() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        for (id, def) in data.own.actions.iter() {
            for armed in [true, false] {
                let motion = Motion::of(&data.own, def, armed);
                assert_ne!(motion, Motion::Swing, "{} ({armed})", def.id);
            }
            // A road is laid where it goes.
            let laid = data.own.road_of(id).is_some();
            let gathers = OUTDOORS.contains(&def.kind) || laid;
            let motion = Motion::of(&data.own, def, true);
            assert_eq!(motion.outdoors(), gathers, "{}: {motion:?}", def.id);
        }
    }

    #[test]
    fn work_with_no_motion_of_its_own_swings() {
        let content = fixtures::tiny();
        let mut def = content.actions.iter().next().unwrap().1.clone();
        def.tool = None;
        assert_eq!(Motion::of(&content, &def, true), Motion::Swing);
    }
}
