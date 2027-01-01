//! How an action's work looks while it runs, as plain data (ticket 0516):
//! [`Motion::of`] is the one place that decides it, from the action's tab,
//! its tool and its station. The skin moves it
//! ([`crate::skin::glyph::work`]).

use rules::Content;
use rules::content::kinds::action::ActionDef;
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
    /// A spindle turns on the thread it spins.
    Spin,
    /// Strands wind round each other.
    Twist,
    /// Something is ground in a mortar.
    Stir,
    /// A bow is drawn and let go at a mark.
    Shoot,
    /// Milk falls in a pail.
    Milk,
    /// A gold pan is swirled in running water till only what is heavy is left.
    Wash,
    /// A sieve is shaken over the water till only stones are left.
    Sift,
    /// Grain is thrown to birds, which peck it up.
    Feed,
    /// A brush goes along an animal's back.
    Groom,
    /// Shears go along a fleece, tufts of it falling.
    Shear,
    /// A hand holds something to eat out to an animal.
    Offer,
    /// A hammer sets a shoe on a hoof.
    Shoe,
    /// A knife pares a hoof.
    Trim,
    /// Sap drips from a tree into a cup.
    Tap,
    /// A blade goes down a trunk, a strip of bark coming off.
    Peel,
    /// A hand picks what hangs from a bough.
    Pluck,
    /// A sickle cuts what hangs from a bough, held in a hand.
    Lop,
    /// A spoon goes round in a bowl.
    Mix,
    /// A shuttle goes to and fro in a loom.
    Weave,
    /// A thing goes down into a tub again and again.
    Dip,
    /// A knife shaves the thing itself.
    Scrape,
    /// A stone is set in its row and knocked level.
    Wall,
    /// A remedy is laid on what hurts.
    Treat,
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
            "quench" => Motion::Quench,
            "steam" => Motion::Dip,
            "polish" | "sand" | "oil" | "smooth" | "press" | "burnish" => Motion::Rub,
            "scrape" | "pare" | "trim" => Motion::Scrape,
            "darn" | "hem" | "stitch" => Motion::Sew,
            "pin" => Motion::Nail,
            // `patch`, and the steps of a trade still to come.
            _ => Motion::Fit,
        }
    }

    /// The motion of `def`; `armed` if the player has the tool it uses.
    pub fn of(content: &Content, def: &ActionDef, armed: bool) -> Motion {
        let tool = def.tool.as_ref();
        let tool = tool.map_or("", |t| content.tool_kinds.name(t.kind));
        let tab = def.tab.as_deref().unwrap_or("");
        let own = Motion::own(tab, &def.id);
        own.unwrap_or_else(|| Motion::by_kind(tab, tool, def.station.is_some(), armed))
    }

    /// The motion of an action that isn't done as the rest of its tab is.
    // check-text: not player text, the content's ids
    fn own(tab: &str, id: &str) -> Option<Motion> {
        let has = |word: &str| id.split('_').any(|w| w == word);
        Some(match (tab, id) {
            ("prospect", "sift_river_sand") => Motion::Sift,
            ("herd", "look_over_hens") => Motion::Feed,
            ("herd", "muck_out") => Motion::Dig,
            ("herd", "follow_pigs") => Motion::Grub,
            ("herd", "shear_sheep") => Motion::Shear,
            ("herd", "comb_bison") => Motion::Groom,
            ("herd", "shoe_horses") => Motion::Shoe,
            ("herd", "trim_hooves") => Motion::Trim,
            ("herd", _) if has("groom") => Motion::Groom,
            ("woodland", "cut_mistletoe") => Motion::Lop,
            ("woodland", _) if has("tap") => Motion::Tap,
            ("woodland", _) if has("peel") || has("strip") => Motion::Peel,
            ("woodland", _) if has("gather") => Motion::Pluck,
            ("bows", _) if has("twist") => Motion::Twist,
            ("boatbuilding", "tar_cord") | ("fires", "dip_candles") => Motion::Dip,
            // A rib is soaked in steam, a hide lies in bark water.
            ("boatbuilding", _) if has("bend") => Motion::Dip,
            ("pits", _) if has("tan") => Motion::Dip,
            // A net is knotted with a needle.
            ("boatbuilding", "sew_sail") | ("cloth", "knot_net_bag") => Motion::Sew,
            ("beverages", "make_malt") => Motion::Roast,
            ("mill", "make_quern") => Motion::Chisel,
            ("masonry" | "shape", _) if has("mix") => Motion::Mix,
            ("masonry", "burn_lime") => Motion::Heat,
            ("dairy", "make_butter" | "make_salted_butter" | "make_cream") => Motion::Churn,
            ("baking", "make_batter" | "make_cake_batter") => Motion::Mix,
            // What is laid on a slice.
            ("baking", _) if has("on") && has("rye") || has("bread") && has("lard") => Motion::Chop,
            ("leather", "cut_laces") => Motion::Chop,
            _ => return None,
        })
    }

    /// The motion of work of its tab, by its tool and whether it needs a
    /// fire or another station.
    // check-text: not player text, the content's ids
    fn by_kind(tab: &str, tool: &str, fire: bool, armed: bool) -> Motion {
        match (tab, tool) {
            (_, "bow") => Motion::Shoot,
            (_, "felling") => Motion::Fell,
            (_, "mining") => Motion::Mine,
            ("roads", _) => Motion::Lay,
            ("yard", _) => Motion::Break,
            ("prospect", _) => Motion::Wash,
            ("herbs" | "woodland", _) | ("herd", "sickle") if armed => Motion::Cut,
            // Of the ranch's work, what the animals give is picked up.
            ("forage" | "herbs" | "woodland" | "herd" | "pens" | "track", _) => Motion::Pick,
            ("milking", _) => Motion::Milk,
            ("taming", _) => Motion::Offer,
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
            (_, "loom") => Motion::Weave,
            (_, "spindle") => Motion::Spin,
            // String, cord and rope are twisted by hand.
            ("cloth", "") => Motion::Twist,
            (_, "mortar") => Motion::Stir,
            ("substances", _) => Motion::Rub,
            ("healing", _) => Motion::Treat,
            ("pits" | "jars", _) => Motion::Fit,
            (_, "saw") => Motion::Saw,
            ("beverages", _) => Motion::Pour,
            ("corpses", _) | ("hot_food", "carving_knife") => Motion::Chop,
            ("baking", _) if fire => Motion::Bake,
            ("baking", _) => Motion::Knead,
            ("hot_food" | "dairy", _) if fire => Motion::Roast,
            ("hot_food", _) => Motion::Chop,
            ("dairy", _) => Motion::Mix,
            (_, "stone_chisel") => Motion::Chisel,
            ("shape", _) => Motion::Throw,
            // A hide is scraped, not whittled.
            ("leather", "carving_knife") => Motion::Scrape,
            (_, "carving_knife") => Motion::Carve,
            (_, "hammer") if fire => Motion::Forge,
            ("masonry" | "stations", _) => Motion::Wall,
            (_, "hammer") => Motion::Nail,
            ("jewelry", "file") => Motion::File,
            ("smelt", _) => Motion::Smelt,
            ("fires" | "charcoal" | "fire", _) if fire => Motion::Heat,
            ("charcoal", _) => Motion::Heat,
            ("improve", _) if fire => Motion::Forge,
            ("improve", _) => Motion::Carve,
            ("blacksmithing" | "tools" | "weapons" | "fires", _) => Motion::Fit,
            _ => Motion::Swing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;
    use rules::content::kinds::action::ActionKind;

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

    /// The motions each kind of work is shown by: its tab, its tool, whether
    /// it needs a station; with the tool, and without it.
    const KINDS: &[(&str, &str, bool, Motion, Motion)] = &[
        ("armour", "hammer", true, Motion::Forge, Motion::Forge),
        (
            "arrows",
            "carving_knife",
            false,
            Motion::Carve,
            Motion::Carve,
        ),
        ("baking", "", false, Motion::Knead, Motion::Knead),
        ("baking", "", true, Motion::Bake, Motion::Bake),
        ("baking", "frying_pan", true, Motion::Pan, Motion::Pan),
        ("beverages", "", false, Motion::Pour, Motion::Pour),
        ("beverages", "cooking_pot", true, Motion::Pot, Motion::Pot),
        (
            "blacksmithing",
            "hammer",
            true,
            Motion::Forge,
            Motion::Forge,
        ),
        (
            "boatbuilding",
            "carving_knife",
            false,
            Motion::Carve,
            Motion::Carve,
        ),
        (
            "boatbuilding",
            "cooking_pot",
            false,
            Motion::Pot,
            Motion::Pot,
        ),
        ("boatbuilding", "hammer", false, Motion::Nail, Motion::Nail),
        ("boatbuilding", "saw", false, Motion::Saw, Motion::Saw),
        ("bows", "carving_knife", false, Motion::Carve, Motion::Carve),
        (
            "carpentry",
            "carving_knife",
            false,
            Motion::Carve,
            Motion::Carve,
        ),
        ("carpentry", "hammer", false, Motion::Nail, Motion::Nail),
        ("carpentry", "saw", false, Motion::Saw, Motion::Saw),
        ("charcoal", "", false, Motion::Heat, Motion::Heat),
        ("charcoal", "", true, Motion::Heat, Motion::Heat),
        ("cloth", "", false, Motion::Twist, Motion::Twist),
        ("cloth", "loom", false, Motion::Weave, Motion::Weave),
        ("cloth", "needle", false, Motion::Sew, Motion::Sew),
        ("cloth", "spindle", false, Motion::Spin, Motion::Spin),
        (
            "corpses",
            "carving_knife",
            false,
            Motion::Chop,
            Motion::Chop,
        ),
        ("dairy", "", false, Motion::Mix, Motion::Mix),
        ("dairy", "", true, Motion::Roast, Motion::Roast),
        ("dairy", "cooking_pot", true, Motion::Pot, Motion::Pot),
        ("dig", "dredge", false, Motion::Dig, Motion::Grub),
        ("dig", "shovel", false, Motion::Dig, Motion::Grub),
        ("fell", "felling", false, Motion::Fell, Motion::Fell),
        ("fields", "rake", false, Motion::Dig, Motion::Dig),
        ("fire", "", true, Motion::Heat, Motion::Heat),
        ("fires", "", false, Motion::Fit, Motion::Fit),
        ("fires", "", true, Motion::Heat, Motion::Heat),
        (
            "fires",
            "carving_knife",
            false,
            Motion::Carve,
            Motion::Carve,
        ),
        ("forage", "", false, Motion::Pick, Motion::Pick),
        ("garden", "sickle", false, Motion::Cut, Motion::Cut),
        ("grove", "", false, Motion::Grub, Motion::Grub),
        ("healing", "", false, Motion::Treat, Motion::Treat),
        ("herbs", "sickle", false, Motion::Cut, Motion::Pick),
        ("herd", "", false, Motion::Pick, Motion::Pick),
        ("herd", "sickle", false, Motion::Cut, Motion::Pick),
        ("hot_food", "", false, Motion::Chop, Motion::Chop),
        ("hot_food", "", true, Motion::Roast, Motion::Roast),
        (
            "hot_food",
            "carving_knife",
            true,
            Motion::Chop,
            Motion::Chop,
        ),
        ("hot_food", "cooking_pot", true, Motion::Pot, Motion::Pot),
        ("hot_food", "frying_pan", true, Motion::Pan, Motion::Pan),
        ("hunt", "bow", false, Motion::Shoot, Motion::Shoot),
        ("improve", "", false, Motion::Carve, Motion::Carve),
        ("improve", "", true, Motion::Forge, Motion::Forge),
        ("jars", "", true, Motion::Fit, Motion::Fit),
        ("jewelry", "file", false, Motion::File, Motion::File),
        ("jewelry", "hammer", true, Motion::Forge, Motion::Forge),
        (
            "joinery",
            "carving_knife",
            false,
            Motion::Carve,
            Motion::Carve,
        ),
        ("joinery", "hammer", false, Motion::Nail, Motion::Nail),
        (
            "leather",
            "carving_knife",
            false,
            Motion::Scrape,
            Motion::Scrape,
        ),
        ("leather", "cooking_pot", false, Motion::Pot, Motion::Pot),
        ("leather", "needle", false, Motion::Sew, Motion::Sew),
        ("masonry", "hammer", false, Motion::Wall, Motion::Wall),
        ("milking", "", false, Motion::Milk, Motion::Milk),
        ("mill", "quern", false, Motion::Mill, Motion::Mill),
        ("pens", "", false, Motion::Pick, Motion::Pick),
        ("prospect", "", false, Motion::Wash, Motion::Wash),
        ("prospect", "mining", false, Motion::Mine, Motion::Mine),
        ("roads", "hammer", false, Motion::Lay, Motion::Lay),
        ("roads", "shovel", false, Motion::Lay, Motion::Lay),
        (
            "shape",
            "potters_wheel",
            false,
            Motion::Throw,
            Motion::Throw,
        ),
        ("smelt", "", true, Motion::Smelt, Motion::Smelt),
        ("stations", "hammer", false, Motion::Wall, Motion::Wall),
        (
            "stone_cutting",
            "stone_chisel",
            false,
            Motion::Chisel,
            Motion::Chisel,
        ),
        ("substances", "", false, Motion::Rub, Motion::Rub),
        ("substances", "cooking_pot", false, Motion::Pot, Motion::Pot),
        ("substances", "mortar", false, Motion::Stir, Motion::Stir),
        ("taming", "", false, Motion::Offer, Motion::Offer),
        ("targets", "bow", false, Motion::Shoot, Motion::Shoot),
        ("veins", "mining", false, Motion::Mine, Motion::Mine),
        ("waters", "", false, Motion::Scoop, Motion::Scoop),
        ("waters", "fish_trap", false, Motion::Trap, Motion::Trap),
        ("waters", "fishing_rod", false, Motion::Rod, Motion::Rod),
        (
            "waters",
            "fishing_spear",
            false,
            Motion::Spear,
            Motion::Spear,
        ),
        ("tools", "", false, Motion::Fit, Motion::Fit),
        ("tools", "hammer", true, Motion::Forge, Motion::Forge),
        ("traps", "hammer", true, Motion::Forge, Motion::Forge),
        ("track", "", false, Motion::Pick, Motion::Pick),
        ("weapons", "", false, Motion::Fit, Motion::Fit),
        ("weapons", "hammer", true, Motion::Forge, Motion::Forge),
        ("woodland", "felling", false, Motion::Fell, Motion::Fell),
        ("yard", "hammer", false, Motion::Break, Motion::Break),
    ];

    /// The actions that aren't done as the rest of their kind is, by how
    /// their id begins.
    const JOBS: &[(&str, Motion)] = &[
        ("bend_rib", Motion::Dip),
        ("burn_lime", Motion::Heat),
        ("comb_bison", Motion::Groom),
        ("cut_laces", Motion::Chop),
        ("cut_mistletoe", Motion::Lop),
        ("dip_candles", Motion::Dip),
        ("follow_pigs", Motion::Grub),
        ("gather_", Motion::Pluck),
        ("groom_", Motion::Groom),
        ("knot_net_bag", Motion::Sew),
        ("look_over_hens", Motion::Feed),
        ("make_batter", Motion::Mix),
        ("make_bread_and_lard", Motion::Chop),
        ("make_butter", Motion::Churn),
        ("make_cake_batter", Motion::Mix),
        ("make_cheese_and_pickle_on_rye", Motion::Chop),
        ("make_cream", Motion::Churn),
        ("make_malt", Motion::Roast),
        ("make_quern", Motion::Chisel),
        ("make_salt_meat_on_rye", Motion::Chop),
        ("make_salted_butter", Motion::Churn),
        ("make_smoked_fish_on_rye", Motion::Chop),
        ("mix_", Motion::Mix),
        ("muck_out", Motion::Dig),
        ("peel_oak", Motion::Peel),
        ("sew_sail", Motion::Sew),
        ("shear_sheep", Motion::Shear),
        ("shoe_horses", Motion::Shoe),
        ("sift_river_sand", Motion::Sift),
        ("strip_linden", Motion::Peel),
        ("tan_", Motion::Dip),
        ("tap_", Motion::Tap),
        ("tar_cord", Motion::Dip),
        ("trim_hooves", Motion::Trim),
        ("twist_string", Motion::Twist),
    ];

    /// Work of a new kind, or a job that differs from its kind, has its
    /// motion chosen by whoever adds it: seen at work, not borrowed (ticket
    /// 0658).
    #[test]
    fn every_kind_of_work_has_the_motion_chosen_for_it() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        let mut wrong = std::collections::BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        for (_, def) in data.own.actions.iter() {
            let tab = def.tab.as_deref().unwrap_or("");
            let tool = def.tool.as_ref();
            let tool = tool.map_or("", |t| data.own.tool_kinds.name(t.kind));
            let fire = def.station.is_some();
            let armed = Motion::of(&data.own, def, true);
            let bare = Motion::of(&data.own, def, false);
            if let Some(motion) = Motion::own(tab, &def.id) {
                let job = JOBS.iter().find(|j| def.id.starts_with(j.0));
                match job {
                    Some(job) if job.1 == motion => {
                        used.insert(job.0.to_owned());
                    }
                    _ => {
                        wrong.insert(format!("(\"{}\", Motion::{motion:?}),", def.id), "");
                    }
                }
                continue;
            }
            let row = (tab, tool, fire, armed, bare);
            if KINDS.contains(&row) {
                used.insert(format!("{row:?}"));
            } else {
                let row = format!(
                    "(\"{tab}\", \"{tool}\", {fire}, Motion::{armed:?}, Motion::{bare:?}),"
                );
                wrong.entry(row).or_insert(def.id.as_str());
            }
        }
        // The public files alone have only some of the work.
        let whole = data.own.actions.iter().any(|(_, d)| d.id == "pan_brook");
        for row in KINDS.iter().filter(|_| whole) {
            if !used.contains(&format!("{row:?}")) {
                wrong.insert(format!("no action is of the kind {row:?}"), "");
            }
        }
        for (id, _) in JOBS.iter().filter(|_| whole) {
            if !used.contains(*id) {
                wrong.insert(format!("no action is {id}"), "");
            }
        }
        let wrong: Vec<_> = wrong.iter().map(|(w, id)| format!("{w} // {id}")).collect();
        assert!(
            wrong.is_empty(),
            "no motion was chosen for:\n{}",
            wrong.join("\n")
        );
    }

    #[test]
    fn work_with_no_motion_of_its_own_swings() {
        let content = fixtures::tiny();
        let mut def = content.actions.iter().next().unwrap().1.clone();
        def.tool = None;
        assert_eq!(Motion::of(&content, &def, true), Motion::Swing);
    }
}
