//! Content built in code for the rules' tests, which never read files:
//! five skills (two crafts, a weapon skill, Fighting and Normal fighting),
//! six items (the hatchet a weapon too), four actions and one creature
//! (with a prefix, an area, a shop and an improve profile), written as one
//! content file in
//! [`TINY`] and built as the game builds its own. System tickets grow it,
//! append-only.

use std::sync::Arc;

use super::{Content, ContentFile};

/// The tiny content's one file.
// Stand-in numbers for tests, invented: not the game's balance.
pub const TINY: &str = r#"(
    chars: [
        (id: "might", group: "brawn", start: "10", base: "10",
         per_point: [(target: Damage, op: Pct("0.5%"))]),
        (id: "reason", group: "wits", start: "10", base: "10"),
    ],
    groups: [(id: "gathering", sort: 10, icon: "group_gathering")],
    pages: [
        (id: "woodland", group: "gathering", layout: Cards, hosts: ["woodcutting", "carpentry"],
         icon: "page_woodland", sort: 10,
         tabs: [(id: "fell", skills: ["woodcutting"]), (id: "saw", skills: ["carpentry"])]),
    ],
    skills: [
        (id: "woodcutting", kind: Main, chars: [("might", "2%")], page: "woodland",
         icon: "skill_woodcutting"),
        (id: "carpentry", kind: Main, parent: "woodcutting", parent_share: "20%",
         chars: [("might", "1%"), ("reason", "1%")], page: "woodland", icon: "skill_carpentry"),
        (id: "hatchet", kind: Combat, chars: [("might", "2%")], icon: "skill_hatchet"),
        (id: "fighting", kind: Combat, chars: [("reason", "1%")], icon: "skill_fighting"),
        (id: "normal_fighting", kind: Combat, parent: "fighting", parent_share: "20%",
         icon: "skill_normal_fighting"),
    ],
    materials: [
        (id: "birch", class: Wood, tier: 1, difficulty: "0", improve_difficulty: "0",
         value: "1.0", ink: "wood_pale", vars: {"tier_req": "0"}),
        (id: "oak", class: Wood, tier: 2, difficulty: "10", improve_difficulty: "5",
         value: "1.4", ink: "wood_dark", vars: {"tier_req": "10"}),
    ],
    items: [
        (id: "log_{m}", over: ["birch", "oak"], stack: true, tags: ["log"], material: "{m}",
         weight: "18kg", value: "0.02c", icon: "log"),
        (id: "plank_{m}", over: ["birch", "oak"], stack: true, tags: ["plank"], material: "{m}",
         weight: "3kg", value: "0.01c", icon: "plank"),
        (id: "hatchet", tags: ["tool"], material: "oak", weight: "1.5kg", value: "1.20c",
         icon: "hatchet", tool: (kind: "felling"),
         equip: (slot: "main_hand", weapon: (skill: "hatchet", damage: ("2", "6"), kind: Slash,
                 swing: "3s"))),
        (id: "saw", tags: ["tool"], material: "oak", weight: "1kg", value: "0.90c", icon: "saw",
         tool: (kind: "saw"), improve: ("wood", "carpentry")),
    ],
    actions: [
        (id: "fell_{m}", over: ["birch", "oak"], skill: "woodcutting", kind: Gather, tab: "fell",
         time: "6s", min_time: "2.5s", difficulty: "{m.difficulty}", base_gain: "0.05",
         requires: [Skill("woodcutting", "{m.tier_req}")],
         tool: (kind: "felling", need: Required),
         outputs: [(item: "log_{m}", count: (1, 1))], source_cap: "40",
         rarity: true),
        (id: "saw_plank_{m}", over: ["birch", "oak"], skill: "carpentry", kind: Make, tab: "saw",
         time: "4s", min_time: "1.5s", difficulty: "3", base_gain: "0.03",
         requires: [Skill("woodcutting", "{m.tier_req}")], tool: (kind: "saw", need: Required),
         inputs: [Item(item: "log_{m}", count: 1)], outputs: [(item: "plank_{m}", count: (4, 4))]),
    ],
    improve: [(id: "wood", restore: "plank", steps: [
        (id: "trim", uses: Tool("saw")), (id: "patch", uses: Material("log"))])],
    loot: [(id: "rat", rolls: 1, nothing: 50, entries: [(item: "log_birch", weight: 10)])],
    creatures: [
        (id: "large_rat", wounds_max: "20", attack: "4", defense: "3", swing: "2.4s",
         damage: ("0.5", "2"), kind: Bite, armour: {Crush: "5%"}, weak: High, loot: "rat",
         respawn: "3s", prefixes: ["hardy"], icon: "rat"),
    ],
    prefixes: [(id: "hardy", weight: 20, mods: [(target: Defense, op: Pct("20%"))], loot_bonus: "1.1")],
    shops: [(id: "trader", offers: [
        (give: Item(item: "saw", ql: "20"), price: "1.50c"),
        (give: BankSlots(8), price: "20.00c", growth: "150%", limit: 20),
    ])],
    areas: [(id: "edge", foes: [("large_rat", 1)], icon: "area_edge")],
    tuning: [
        Core((
            success: [("-40", "2%"), ("0", "50%"), ("40", "98%")],
            chance_factor: [("0%", "0.2"), ("50%", "1.0"), ("100%", "0.2")],
            headroom: [("0", "1.0"), ("50", "0.5"), ("100", "0")],
            speed: [("0", "1.0"), ("100", "0.5")],
            tool_bonus: [("0", "0"), ("100", "10")],
            tool_speed: [("0", "1.0"), ("100", "0.8")],
            ql_from_skill: [("0", "1"), ("100", "100")],
            ql_cap_make: [("0", "5"), ("100", "100")],
            char_bonus: [("10", "0"), ("100", "5")],
            fam_level: [("0", "0"), ("1000", "100")],
            fam_bonus: [("0", "0"), ("100", "5")],
            fam_speed: [("0", "1.0"), ("100", "0.9")],
            fam_floor: [("0", "0.6"), ("100", "0.8")],
            ware: (ql: [("0", "1"), ("100", "4")]),
            wear_every: "1m",
            wear_share: "1%",
            parent_divisor: 10,
            tool_skill_divisor: 10,
            tool_skill_share: "50%",
            tool_practice: [],
            char_headroom: [("0", "1.0"), ("100", "0")],
            gain_cap: "1.0",
            upgrade_limit: [("0", "20"), ("100", "100")],
            upgrade_difficulty: [("0", "0"), ("100", "100")],
            upgrade_gain: [("0", "4"), ("100", "2")],
            upgrade_room: [("0", "0.5"), ("10", "1")],
            upgrade_help: [("-50", "0.5"), ("0", "1"), ("50", "1.5")],
            clean_bonus: "1.5",
            restore_by: "5",
            restore_time: "6s",
            upkeep_from: "1",
            offline_cap: "12h",
            price_by_ql: [("0", "0.1"), ("50", "1.0"), ("100", "4.0")],
            sell_ratio: "40%",
        )),
        Start((tools: [("hatchet", "20"), ("saw", "20")], coins: "50.00c")),
        Combat((
            fighting: "fighting", fighting_gain: "0.006", fighting_divisor: 10, defense: "30",
            base_gain: "0.03", crit: "5%", crit_mult: "1.6",
            ql_damage: [("0", "0.5"), ("100", "1.5")], flee_at: "70", death: "1m",
            death_wear: "10m", wounds_after_death: "50", plain_weight: 60, drop_ql: "20",
        )),
    ],
    text: {
        "char.might": "Might", "char.reason": "Reason",
        "group.gathering": "Gathering", "page.woodland": "Woodland",
        "skill.woodcutting": "Woodcutting", "skill.carpentry": "Carpentry",
        "skill.hatchet": "Hatchet", "skill.fighting": "Fighting",
        "skill.normal_fighting": "Normal fighting",
        "material.birch": "Birch", "material.oak": "Oak",
        "item.log_{m}": "{M} log", "item.log_{m}.about": "A felled {M} trunk.",
        "item.plank_{m}": "{M} plank", "item.plank_{m}.about": "A sawn {M} board.",
        "item.hatchet": "Hatchet", "item.hatchet.about": "Fells trees.",
        "item.saw": "Saw", "item.saw.about": "Cuts logs to planks.",
        "action.fell_{m}": "Fell {M}", "action.saw_plank_{m}": "Saw {M} planks",
        "creature.large_rat": "Large rat", "area.edge": "The edge of the wood",
        "shop.trader": "Trader", "step.trim": "Trim", "step.patch": "Patch",
    },
)"#;

/// A file beside [`TINY`]: upgrading its saw (ticket 0220), and a crude one,
/// which gets back to its best and no better (ticket 0231).
pub const UPGRADE: &str = r#"(
    items: [(id: "crude_saw", tags: ["tool"], weight: "1kg", value: "0", icon: "saw",
             tool: (kind: "saw"), improve: ("plain", "carpentry"))],
    improve: [(id: "plain", restore: "plank")],
    shops: [(id: "giver", offers: [(give: Item(item: "crude_saw", ql: "5"), price: "0")])],
    actions: [
        (id: "improve_wood", skill: "carpentry", kind: Improve, tab: "saw", time: "16s",
         min_time: "6s", difficulty: "0", base_gain: "0.06"),
    ],
    text: {
        "shop.giver": "Giver",
        "item.crude_saw": "Crude saw", "item.crude_saw.about": "Cuts badly.",
        "action.improve_wood": "Improve wood",
    },
)"#;

/// The tiny content with [`UPGRADE`], built.
#[must_use]
pub fn with_upgrade() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("upgrade.ron", UPGRADE)])
}

/// A second file beside [`TINY`]: a tool made of a part that doesn't stack
/// (ticket 0211), a saw blade cut from planks and fitted to one.
pub const PARTS: &str = r#"(
    items: [
        (id: "saw_blade", tags: ["tool_head"], material: "oak", weight: "500g", value: "0.30c",
         icon: "saw_blade"),
    ],
    actions: [
        (id: "cut_saw_blade", skill: "carpentry", kind: Make, tab: "saw", time: "5s",
         difficulty: "3", base_gain: "0.03", tool: (kind: "saw", need: Required),
         inputs: [Tag(tag: "plank", count: 2)], outputs: [(item: "saw_blade")]),
        (id: "fit_saw", skill: "carpentry", kind: Make, tab: "saw", time: "4s",
         difficulty: "3", base_gain: "0.02",
         inputs: [Item(item: "saw_blade", count: 1), Tag(tag: "plank", count: 1)],
         outputs: [(item: "saw")]),
        (id: "melt_blades", skill: "carpentry", kind: Make, tab: "saw", time: "4s",
         difficulty: "20", base_gain: "0.02", fail_consumes: "50%",
         inputs: [Tag(tag: "tool_head", count: 2)], outputs: [(item: "plank_oak")]),
    ],
    text: {
        "item.saw_blade": "Saw blade", "item.saw_blade.about": "A saw without its frame.",
        "action.cut_saw_blade": "Cut a saw blade", "action.fit_saw": "Fit a saw",
        "action.melt_blades": "Break up blades",
    },
)"#;

/// A third file beside [`TINY`]: work that only finds (a walk, whose table
/// rolls twice) and work that finds beside what it makes.
pub const FINDS: &str = r#"(
    items: [
        (id: "berry", stack: true, tags: ["bait"], weight: "100g", value: "0.01c", icon: "berry"),
        (id: "nut", stack: true, tags: ["bait"], weight: "100g", value: "0.01c", icon: "nut"),
        (id: "gem", stack: true, tags: ["bait"], weight: "1g", value: "0.90c", icon: "gem"),
    ],
    loot: [
        (id: "walk", rolls: 2, entries: [(item: "berry", weight: 3), (item: "nut", weight: 1)]),
        (id: "luck", entries: [], always: [(item: "gem")]),
    ],
    actions: [
        (id: "walk", skill: "woodcutting", kind: Gather, tab: "fell", time: "4s", difficulty: "1",
         base_gain: "0.05", extra: "walk", never_fails: true),
        (id: "dig", skill: "woodcutting", kind: Gather, tab: "fell", time: "4s", difficulty: "1",
         base_gain: "0.05", outputs: [(item: "nut")], extra: "luck", never_fails: true),
        (id: "cast", skill: "woodcutting", kind: Gather, tab: "fell", time: "4s", difficulty: "1",
         base_gain: "0.05", inputs: [Tag(tag: "bait", count: 1)], extra: "walk"),
    ],
    text: {
        "item.berry": "Berry", "item.berry.about": "A berry.",
        "item.nut": "Nut", "item.nut.about": "A nut.",
        "item.gem": "Gem", "item.gem.about": "A gem.",
        "action.walk": "Walk", "action.dig": "Dig", "action.cast": "Cast",
    },
)"#;

/// The tiny content with [`FINDS`], built.
#[must_use]
pub fn with_finds() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("finds.ron", FINDS)])
}

/// A file beside [`TINY`]: foods of one value each, and a stew.
pub const FOOD: &str = r#"(
    items: [
        (id: "bread", stack: true, weight: "1kg", value: "0.09c", icon: "bread", food: (lasts: "30m", carbs: "100%")),
        (id: "steak", stack: true, weight: "1kg", value: "0.09c", icon: "steak", food: (lasts: "30m", protein: "100%")),
        (id: "nuts", stack: true, weight: "1kg", value: "0.09c", icon: "nuts", food: (lasts: "30m", fat: "100%")),
        (id: "greens", stack: true, weight: "1kg", value: "0.09c", icon: "greens", food: (lasts: "30m", vitamins: "100%")),
        (id: "stew", stack: true, weight: "1kg", value: "0.09c", icon: "stew",
         food: (lasts: "30m", complexity: 4, carbs: "30%", protein: "40%", vitamins: "30%")),
        (id: "bed", tags: ["bed"], weight: "9kg", value: "0.90c", icon: "bed"),
    ],
    actions: [
        (id: "sieve_stew", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "1",
         base_gain: "0.03", inputs: [Item(item: "stew", count: 2)], outputs: [(item: "greens")]),
    ],
    text: {
        "action.sieve_stew": "Sieve a stew",
        "item.bed": "Bed", "item.bed.about": "A bed.",
        "item.bread": "Bread", "item.bread.about": "Bread.",
        "item.steak": "Steak", "item.steak.about": "Steak.",
        "item.nuts": "Nuts", "item.nuts.about": "Nuts.",
        "item.greens": "Greens", "item.greens.about": "Greens.",
        "item.stew": "Stew", "item.stew.about": "Stew.",
    },
)"#;

/// The tiny content with [`FOOD`], built.
#[must_use]
pub fn with_food() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("food.ron", FOOD)])
}

/// A file beside [`TINY`]: a kitchen, whose page keeps its things in the
/// pantry, and work that shares some of them (ticket 0217).
pub const PANTRY: &str = r#"(
    pages: [(id: "kitchen", group: "gathering", layout: Workbench, hosts: ["cooking"],
             icon: "page_kitchen", sort: 20, pantry: true, tabs: [(id: "cook", skills: ["cooking"])])],
    skills: [(id: "cooking", kind: Main, page: "kitchen", icon: "skill_cooking")],
    items: [
        (id: "stew", stack: true, tags: ["dish"], weight: "1kg", value: "0.09c", icon: "stew",
         food: (lasts: "30m", complexity: 2, carbs: "30%")),
        (id: "flour", stack: true, weight: "1kg", value: "0.02c", icon: "flour"),
        (id: "salt", stack: true, weight: "1kg", value: "0.02c", icon: "salt"),
        (id: "thyme", stack: true, tags: ["herb"], weight: "9g", value: "0.01c", icon: "thyme"),
        (id: "nettle", stack: true, tags: ["herb"], weight: "9g", value: "0.01c", icon: "nettle"),
        (id: "twig", stack: true, tags: ["wood"], weight: "90g", value: "0.01c", icon: "twig"),
        (id: "stone", stack: true, weight: "1kg", value: "0.01c", icon: "stone"),
        (id: "quern", tags: ["tool"], weight: "9kg", value: "0.09c", icon: "quern", tool: (kind: "quern")),
    ],
    loot: [(id: "hedge", rolls: 1, entries: [(item: "thyme", weight: 3), (item: "twig", weight: 1)])],
    actions: [
        (id: "pick_thyme", skill: "woodcutting", kind: Gather, tab: "fell", time: "4s",
         difficulty: "1", base_gain: "0.05", outputs: [(item: "thyme")], never_fails: true),
        (id: "forage", skill: "woodcutting", kind: Gather, tab: "fell", time: "4s",
         difficulty: "1", base_gain: "0.05", extra: "hedge", never_fails: true),
        (id: "tie_plank", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "1",
         base_gain: "0.03", outputs: [(item: "plank_oak")],
         inputs: [Item(item: "twig", count: 2), Item(item: "nettle", count: 1)]),
        (id: "cook_stew", skill: "cooking", kind: Make, tab: "cook", time: "4s", difficulty: "1",
         base_gain: "0.03", outputs: [(item: "stew")], never_fails: true,
         inputs: [Tag(tag: "herb", count: 1), Item(item: "salt", count: 1),
                  Item(item: "twig", count: 1)]),
        (id: "grind_salt", skill: "cooking", kind: Make, tab: "cook", time: "4s", difficulty: "1",
         base_gain: "0.03", inputs: [Item(item: "salt", count: 1)], outputs: [(item: "flour")]),
        (id: "carve_quern", skill: "cooking", kind: Make, tab: "cook", time: "4s", difficulty: "1",
         base_gain: "0.03", inputs: [Item(item: "stone", count: 3)], outputs: [(item: "quern")]),
    ],
    shops: [(id: "grocer", offers: [
        (give: Item(item: "salt", ql: "20"), price: "1.00c"),
        (give: Item(item: "stone", ql: "20"), price: "1.00c"),
    ])],
    text: {
        "page.kitchen": "Kitchen", "skill.cooking": "Cooking", "shop.grocer": "Grocer",
        "item.stew": "Stew", "item.stew.about": "Stew.",
        "item.flour": "Flour", "item.flour.about": "Flour.",
        "item.salt": "Salt", "item.salt.about": "Salt.",
        "item.thyme": "Thyme", "item.thyme.about": "Thyme.",
        "item.nettle": "Nettle", "item.nettle.about": "A nettle.",
        "item.twig": "Twig", "item.twig.about": "A twig.",
        "item.stone": "Stone", "item.stone.about": "A stone.",
        "item.quern": "Quern", "item.quern.about": "A quern.",
        "action.pick_thyme": "Pick thyme", "action.forage": "Forage",
        "action.tie_plank": "Tie a plank", "action.cook_stew": "Cook a stew",
        "action.grind_salt": "Grind salt", "action.carve_quern": "Carve a quern",
    },
)"#;

/// The tiny content with [`PANTRY`], built.
#[must_use]
pub fn with_pantry() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("pantry.ron", PANTRY)])
}

/// A file beside [`TINY`]: a kitchen with recipes to find (ticket 0215). Two
/// make the same of an onion and a herb, two overlap on a trout and a herb,
/// and the feast is for later.
pub const KITCHEN: &str = r#"(
    pages: [
        (id: "hearth", group: "gathering", layout: Kitchen, hosts: ["cooking"],
         icon: "page_hearth", sort: 20, tabs: [(id: "food", skills: ["cooking"])]),
    ],
    shops: [(id: "grocer", offers: [
        (give: Item(item: "pan", ql: "20"), price: "0.90c"),
        (give: Item(item: "pot", ql: "20"), price: "0.90c"),
        (give: Item(item: "trout", ql: "20"), price: "0.02c"),
        (give: Item(item: "onion", ql: "20"), price: "0.01c"),
        (give: Item(item: "dill", ql: "20"), price: "0.01c"),
        (give: Item(item: "carrot", ql: "20"), price: "0.01c"),
    ])],
    skills: [(id: "cooking", kind: Main, page: "hearth", icon: "skill_cooking")],
    items: [
        (id: "pan", tags: ["tool"], weight: "1kg", value: "0.90c", icon: "pan", tool: (kind: "pan")),
        (id: "pot", tags: ["tool"], weight: "1kg", value: "0.90c", icon: "pot", tool: (kind: "pot")),
        (id: "trout", stack: true, tags: ["fish"], weight: "1kg", value: "0.02c", icon: "trout"),
        (id: "salmon", stack: true, tags: ["fish"], weight: "1kg", value: "0.09c", icon: "salmon"),
        (id: "onion", stack: true, tags: ["vegetable"], weight: "1kg", value: "0.01c", icon: "onion"),
        (id: "carrot", stack: true, tags: ["vegetable"], weight: "1kg", value: "0.01c", icon: "carrot"),
        (id: "sage", stack: true, tags: ["herb"], weight: "1kg", value: "0.01c", icon: "sage"),
        (id: "dill", stack: true, tags: ["herb"], weight: "1kg", value: "0.01c", icon: "dill"),
        (id: "dish", stack: true, weight: "1kg", value: "0.09c", icon: "dish"),
    ],
    actions: [
        (id: "fry_fish", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "1",
         base_gain: "0.05", tool: (kind: "pan"), inputs: [Tag(tag: "fish")],
         outputs: [(item: "dish")]),
        (id: "fry_trout", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "2",
         base_gain: "0.05", tool: (kind: "pan"), fail_consumes: "50%", hidden: true,
         inputs: [Item(item: "trout"), Tag(tag: "herb")], outputs: [(item: "dish")]),
        (id: "herb_fish", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "1",
         base_gain: "0.05", tool: (kind: "pan"), hidden: true, fail_consumes: "50%",
         inputs: [Tag(tag: "fish", count: 2), Tag(tag: "herb", count: 2)],
         outputs: [(item: "dish")]),
        (id: "onion_soup", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "3",
         base_gain: "0.05", tool: (kind: "pot"), hidden: true,
         inputs: [Item(item: "onion"), Tag(tag: "herb")], outputs: [(item: "dish")]),
        (id: "onion_tea", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "1",
         base_gain: "0.05", tool: (kind: "pot"), hidden: true,
         inputs: [Item(item: "onion"), Tag(tag: "herb")], outputs: [(item: "dish")]),
        (id: "root_soup", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "2",
         base_gain: "0.05", tool: (kind: "pot"), hidden: true,
         inputs: [Tag(tag: "vegetable"), Item(item: "onion")], outputs: [(item: "dish")]),
        (id: "feast", skill: "cooking", kind: Make, tab: "food", time: "9s", difficulty: "40",
         base_gain: "0.05", requires: [Skill("cooking", "40")], tool: (kind: "pan"), hidden: true,
         inputs: [Tag(tag: "fish"), Tag(tag: "vegetable"), Item(item: "salmon"),
                  Item(item: "carrot")], outputs: [(item: "dish", count: (3, 3))]),
        (id: "salad", skill: "cooking", kind: Make, tab: "food", time: "3s", difficulty: "1",
         base_gain: "0.05", never_fails: true, hidden: true,
         inputs: [Tag(tag: "vegetable"), Tag(tag: "herb"), Item(item: "carrot")],
         outputs: [(item: "dish")]),
    ],
    text: {
        "page.hearth": "Hearth", "skill.cooking": "Cooking",
        "item.pan": "Pan", "item.pan.about": "Fries.", "item.pot": "Pot", "item.pot.about": "Boils.",
        "item.trout": "Trout", "item.trout.about": "A trout.",
        "item.salmon": "Salmon", "item.salmon.about": "A salmon.",
        "item.onion": "Onion", "item.onion.about": "An onion.",
        "item.carrot": "Carrot", "item.carrot.about": "A carrot.",
        "item.sage": "Sage", "item.sage.about": "Sage.", "item.dill": "Dill", "item.dill.about": "Dill.",
        "item.dish": "Dish", "item.dish.about": "A dish.",
        "shop.grocer": "Grocer", "tag.fish": "Any fish", "tag.herb": "Any herb", "tag.vegetable": "Any vegetable",
        "action.fry_fish": "Fried fish", "action.fry_trout": "Trout with herbs",
        "action.herb_fish": "Fish with herbs", "action.onion_soup": "Onion soup",
        "action.onion_tea": "Onion tea", "action.root_soup": "Root soup",
        "action.feast": "Great feast", "action.salad": "Garden salad",
    },
)"#;

/// The tiny content with [`KITCHEN`], built.
#[must_use]
pub fn with_kitchen() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("kitchen.ron", KITCHEN)])
}

/// A file beside [`TINY`]: a farm (ticket 0350) of three fields and one bed,
/// with two crops of a family and one of another, a fibre the bank keeps, and
/// two garden plants, one of them grown from a sapling.
pub const FARM: &str = r#"(
    pages: [(id: "farm", group: "gathering", layout: Plots, hosts: ["farming"],
             icon: "page_farm", sort: 30,
             tabs: [(id: "fields", skills: ["farming"]), (id: "garden", skills: ["farming"])])],
    skills: [
        (id: "farming", kind: Main, chars: [("might", "1%")], page: "farm", icon: "skill_farming"),
    ],
    items: [
        (id: "oats", stack: true, weight: "1kg", value: "0.01c", icon: "oats", food: (lasts: "9m", carbs: "9%")),
        (id: "rye", stack: true, weight: "1kg", value: "0.01c", icon: "rye", food: (lasts: "9m", carbs: "9%")),
        (id: "bean", stack: true, weight: "1kg", value: "0.02c", icon: "bean", food: (lasts: "9m", carbs: "9%")),
        (id: "flax", stack: true, weight: "1kg", value: "0.02c", icon: "flax"),
        (id: "mint", stack: true, weight: "1kg", value: "0.01c", icon: "mint", food: (lasts: "9m", carbs: "9%")),
        (id: "lemon", stack: true, weight: "1kg", value: "0.09c", icon: "lemon", food: (lasts: "9m", carbs: "9%")),
        (id: "sapling", stack: true, weight: "1kg", value: "0.09c", icon: "sapling"),
        (id: "dung", stack: true, tags: ["compost"], weight: "1kg", value: "0.01c", icon: "dung"),
        (id: "shard", stack: true, weight: "1kg", value: "0.01c", icon: "shard"),
        (id: "rake", tags: ["tool"], weight: "1kg", value: "0.09c", icon: "rake", tool: (kind: "rake")),
        (id: "scythe", tags: ["tool"], weight: "1kg", value: "0.09c", icon: "scythe", tool: (kind: "scythe")),
    ],
    loot: [(id: "field_finds", rolls: 1, nothing: 9, entries: [(item: "shard", weight: 1)])],
    crops: [
        (id: "oats", level: "1", grow: "1h", care: 3, seed: 4, gives: (40, 60), family: "grain", tool: "scythe"),
        (id: "rye", level: "20", grow: "2h", care: 1, seed: 4, gives: (40, 60), family: "grain", tool: "scythe"),
        (id: "bean", level: "1", grow: "30m", care: 1, seed: 2, gives: (10, 20), family: "bean"),
        (id: "flax", level: "1", grow: "45m", care: 2, seed: 2, gives: (10, 20), family: "leaf"),
        (id: "mint", level: "1", grow: "40m", care: 2, seed: 2, gives: (20, 20), garden: true),
        (id: "citrus", level: "1", grow: "3h", care: 1, seed: 1, gives: (20, 30), garden: true,
         item: "lemon", plant: "sapling"),
    ],
    actions: [
        (id: "work_fields", skill: "farming", kind: Tend, tab: "fields", time: "8s", min_time: "3s",
         difficulty: "1", base_gain: "0.035", fail_gain: "0.5", fail_consumes: "0%",
         requires: [Skill("woodcutting", "1")], tool: (kind: "rake", need: Helps),
         extra: "field_finds", ql_spread: ("80%", "100%")),
        (id: "work_garden", skill: "farming", kind: Tend, tab: "garden", time: "8s", min_time: "3s",
         difficulty: "1", base_gain: "0.035", fail_gain: "0.5", fail_consumes: "0%",
         requires: [Skill("woodcutting", "1")], ql_spread: ("80%", "100%")),
    ],
    shops: [(id: "seeds", offers: [
        (give: Item(item: "oats", ql: "20"), price: "0.02c"), (give: Item(item: "rye", ql: "20"), price: "0.02c"),
        (give: Item(item: "bean", ql: "20"), price: "0.02c"), (give: Item(item: "flax", ql: "20"), price: "0.02c"),
        (give: Item(item: "mint", ql: "20"), price: "0.02c"), (give: Item(item: "sapling", ql: "20"), price: "0.02c"),
        (give: Item(item: "dung", ql: "20"), price: "0.02c"), (give: Item(item: "rake", ql: "20"), price: "0.02c"),
        (give: Item(item: "scythe", ql: "20"), price: "0.02c"),
    ])],
    tuning: [Farm((
        fields: (work: "work_fields", start: 3, more: [
            (level: "10", coins: "2.00c", inputs: [Tag(tag: "plank", count: 6), Item(item: "shard", count: 2)]),
            (level: "20", coins: "5.00c"),
        ]),
        beds: (work: "work_garden", start: 1, more: [(level: "5", coins: "1.00c")]),
        soil: "10", soil_gain: [("0", "0.24"), ("20", "0.10"), ("40", "0.04"), ("100", "0.003")],
        soil_care: "6", compost: ("compost", "3"),
        care_more: "10%", care_ql: "2", soil_more: "0.5%", turned: "15%", young: "50%", older: ("10%", 10),
        wheel: [(id: "bean", feeds: "6%"), (id: "leaf", takes: "3%"), (id: "root"), (id: "grain")],
        next: "8%", again: "10%", season: "7d", in_season: "0%", off: ("50%", "25%"),
        harder: "2", easiest: "8", crop_gain: ("0.1", "1s"), crop_gain_hour: "0.024",
    ))],
    text: {
        "page.farm": "Farm", "skill.farming": "Farming",
        "item.oats": "Oats", "item.oats.about": "Oats.", "item.rye": "Rye", "item.rye.about": "Rye.",
        "item.bean": "Beans", "item.bean.about": "Beans.", "item.flax": "Flax", "item.flax.about": "Flax.",
        "item.mint": "Mint", "item.mint.about": "Mint.", "item.lemon": "Lemon", "item.lemon.about": "A lemon.",
        "item.sapling": "Sapling", "item.sapling.about": "A young tree.", "item.dung": "Dung", "item.dung.about": "Dung.",
        "item.shard": "Shard", "item.shard.about": "A shard.", "item.rake": "Rake", "item.rake.about": "A rake.",
        "item.scythe": "Scythe", "item.scythe.about": "A scythe.",
        "action.work_fields": "Work the fields", "action.work_garden": "Work the garden", "shop.seeds": "Seeds",
    },
)"#;

/// The tiny content with [`FARM`], built.
#[must_use]
pub fn with_farm() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("farm.ron", FARM)])
}

/// A file beside [`TINY`]: two roads (ticket 0227), one to the wood, which
/// makes felling faster, in two grades, and one to the market, which makes
/// prices better. A stretch is two yards.
pub const ROADS: &str = r#"(
    pages: [(id: "ways", group: "gathering", layout: Workbench, hosts: ["carpentry"],
             icon: "page_ways", sort: 20, tabs: [(id: "roads", kinds: [Build], layout: Roads)])],
    items: [
        (id: "grit", stack: true, tags: ["soil"], weight: "1kg", value: "0.02c", icon: "grit"),
        (id: "slab", stack: true, tags: ["paving"], weight: "1kg", value: "0.09c", icon: "slab"),
    ],
    actions: [
        (id: "lay_wood_grit", skill: "carpentry", kind: Build, tab: "saw", time: "10s",
         min_time: "4s", difficulty: "0", base_gain: "0.05", fail_consumes: "50%",
         inputs: [Item(item: "grit", count: 2)]),
        (id: "lay_wood_slab", skill: "carpentry", kind: Build, tab: "saw", time: "10s",
         difficulty: "0", base_gain: "0.05", fail_consumes: "50%",
         inputs: [Tag(tag: "paving", count: 3), Item(item: "grit", count: 1)]),
        (id: "lay_market_grit", skill: "carpentry", kind: Build, tab: "saw", time: "10s",
         difficulty: "0", base_gain: "0.05", fail_consumes: "50%",
         inputs: [Item(item: "grit", count: 2)]),
        (id: "lay_market_slab", skill: "carpentry", kind: Build, tab: "saw", time: "10s",
         difficulty: "0", base_gain: "0.05", requires: [Skill("carpentry", "5")],
         inputs: [Tag(tag: "paving", count: 3)]),
    ],
    roads: [
        (id: "market", sort: 20, icon: "market", spot: (200, 150), length: 2,
         gives: [(target: Prices, op: Pct("2%"))],
         grades: [(lay: "lay_market_grit", stretches: 2, load: 60),
                  (lay: "lay_market_slab", stretches: 1, load: 25)]),
        (id: "wood", sort: 10, icon: "wood", spot: (60, 60), length: 2,
         gives: [(target: Speed(Skill("woodcutting")), op: Pct("-2%"))],
         grades: [(lay: "lay_wood_grit", stretches: 3, load: 60),
                  (lay: "lay_wood_slab", stretches: 2, load: 25)]),
    ],
    shops: [(id: "quarry", offers: [
        (give: Item(item: "grit", ql: "20"), price: "0.04c"),
        (give: Item(item: "slab", ql: "20"), price: "0.18c"),
    ])],
    text: {
        "item.grit": "Grit", "item.grit.about": "Grit.", "item.slab": "Slab", "item.slab.about": "A slab.",
        "page.ways": "Ways", "road.wood": "The wood", "road.market": "The market", "shop.quarry": "Quarry",
        "action.lay_wood_grit": "Lay grit to the wood", "action.lay_wood_slab": "Lay slabs to the wood",
        "action.lay_market_grit": "Lay grit to the market",
        "action.lay_market_slab": "Lay slabs to the market",
    },
)"#;

/// The tiny content with [`ROADS`] and [`PARTS`], built.
#[must_use]
pub fn with_roads() -> Arc<Content> {
    built(&[
        ("tiny.ron", TINY),
        ("parts.ron", PARTS),
        ("roads.ron", ROADS),
    ])
}

/// A file beside [`TINY`]: a second place with corpses to butcher and a
/// great beast (tickets 0330 and 0333). The hare has a price as content
/// from when there were bounties wrote it, which does nothing.
pub const HUNT: &str = r#"(
    pages: [(id: "block", group: "gathering", layout: Workbench, hosts: ["butchering"],
             icon: "page_block", sort: 30, tabs: [(id: "corpses", skills: ["butchering"])])],
    skills: [
        (id: "butchering", kind: Main, page: "block", icon: "skill_butchering"),
    ],
    items: [
        (id: "corpse_hare", stack: true, tags: ["corpse"], weight: "1kg", value: "0.01c", icon: "corpse"),
        (id: "corpse_boar", stack: true, tags: ["corpse"], weight: "9kg", value: "0.04c", icon: "corpse"),
        (id: "venison", stack: true, tags: ["meat"], weight: "1kg", value: "0.02c", icon: "meat"),
        (id: "hide", stack: true, tags: ["hide"], weight: "1kg", value: "0.09c", icon: "hide"),
        (id: "ear", stack: true, tags: ["trophy"], weight: "9g", value: "0.90c", icon: "ear"),
        (id: "jaw", tags: ["trophy"], weight: "9kg", value: "9.00c", icon: "jaw"),
        (id: "flayer", tags: ["tool"], weight: "1kg", value: "0.09c", icon: "flayer",
         tool: (kind: "skinning")),
    ],
    actions: [
        (id: "cut_hare", skill: "butchering", kind: Butcher, tab: "corpses", time: "5s",
         min_time: "2s", difficulty: "0", base_gain: "0.3", fail_consumes: "0%",
         tool: (kind: "skinning", need: Helps),
         inputs: [Item(item: "corpse_hare")], outputs: [(item: "venison", count: (1, 2))]),
        (id: "cut_boar", skill: "butchering", kind: Butcher, tab: "corpses", time: "8s",
         difficulty: "30", base_gain: "0.3", fail_consumes: "0%",
         tool: (kind: "skinning", need: Helps), inputs: [Item(item: "corpse_boar")],
         outputs: [(item: "venison", count: (2, 4)), (item: "hide", chance: "50%")]),
    ],
    loot: [
        (id: "hare", always: [(item: "corpse_hare")]),
        (id: "boar", always: [(item: "corpse_boar")]),
        (id: "old_boar", always: [(item: "jaw"), (item: "corpse_boar", count: (3, 3))]),
        (id: "ear", always: [(item: "ear")]),
    ],
    prefixes: [(id: "alpha", weight: 1, mods: [(target: Defense, op: Pct("10%"))],
                health: "1.5", rolls: 2, extra: "ear")],
    creatures: [
        (id: "hare", wounds_max: "10", attack: "1", defense: "1", swing: "2s", damage: ("0.5", "1"),
         kind: Bite, loot: "hare", respawn: "3s", bounty: "3.00c", icon: "hare"),
        (id: "boar", wounds_max: "30", attack: "10", defense: "5", swing: "2.6s",
         damage: ("1", "3"), kind: Pierce, more: {Slash: "25%"}, loot: "boar", respawn: "4s",
         prefixes: ["alpha"], icon: "boar"),
        (id: "old_boar", wounds_max: "650", attack: "30", defense: "5", swing: "2.6s",
         damage: ("1", "4"), kind: Pierce, loot: "old_boar", respawn: "4s", prize: "5.00c", icon: "old_boar",
         mods: [(target: Damage, op: Pct("2%"))]),
    ],
    areas: [(id: "wood", requires: [Skill("fighting", "2")], foes: [("hare", 3), ("boar", 2)],
             ql: ("30", "40"), beasts: [("old_boar", "10")], icon: "area_wood")],
    text: {
        "page.block": "The block", "skill.butchering": "Butchering",
        "item.corpse_hare": "Hare corpse", "item.corpse_hare.about": "A hare.",
        "item.corpse_boar": "Boar corpse", "item.corpse_boar.about": "A boar.",
        "item.venison": "Venison", "item.venison.about": "Meat.",
        "item.hide": "Hide", "item.hide.about": "A hide.",
        "item.ear": "Ear", "item.ear.about": "An ear.", "item.jaw": "Jaw", "item.jaw.about": "A jaw.",
        "item.flayer": "Flayer", "item.flayer.about": "Cuts corpses.",
        "action.cut_hare": "Cut a hare", "action.cut_boar": "Cut a boar",
        "creature.hare": "Hare", "creature.boar": "Boar", "creature.old_boar": "Old boar",
        "area.wood": "The wood",
    },
)"#;

/// The tiny content with [`HUNT`], built: its combat tuning has the three
/// styles and counts more of Fighting in the defense.
#[must_use]
pub fn with_hunt() -> Arc<Content> {
    let tiny = TINY.replace(r#"fighting_gain: "0.006""#, r#"fighting_gain: "0.031""#);
    let tiny = tiny.replace(
        r#"death_wear: "10m","#,
        r#"death_wear: "10m", fighting_defense: "60%", floor: "60%",
            styles: [
                (mode: Normal, from: "0", chars: [], mods: []),
                (mode: Onslaught, from: "5", chars: [("might", "1%")],
                 mods: [(target: Accuracy, op: Add("5")), (target: Damage, op: Pct("20%")),
                        (target: Defense, op: Add("-10"))]),
                (mode: Guard, from: "15", chars: [("reason", "2%")],
                 mods: [(target: Accuracy, op: Add("-3")), (target: Damage, op: Pct("-20%")),
                        (target: Defense, op: Add("10"))]),
            ],"#,
    );
    built(&[("tiny.ron", &tiny), ("hunt.ron", HUNT), ("food.ron", FOOD)])
}

/// A file beside [`TINY`]: a small ranch (ticket 0355), its hens and sheep,
/// a horse for the harness and a dog for the den.
pub const RANCH: &str = r#"(
    pages: [(id: "yard", group: "gathering", layout: Cards, icon: "yard", sort: 20,
             hosts: ["ranching"],
             tabs: [(id: "pens", skills: ["ranching"], layout: Pens),
                    (id: "herd", skills: ["ranching"])])],
    skills: [
        (id: "ranching", kind: Main, page: "yard", icon: "ranching"),
    ],
    items: [
        (id: "nails", stack: true, weight: "5g", value: "0.01c", icon: "nails"),
        (id: "shaft", stack: true, tags: ["shaft"], weight: "1kg", value: "0.01c", icon: "shaft"),
        (id: "hay", stack: true, tags: ["hay"], weight: "2kg", value: "0.01c", icon: "hay"),
        (id: "good_hay", stack: true, tags: ["hay"], weight: "2kg", value: "0.02c", icon: "hay"),
        (id: "egg", stack: true, weight: "50g", value: "0.06c", icon: "egg"),
        (id: "wool", stack: true, weight: "1kg", value: "0.08c", icon: "wool"),
        (id: "milk", stack: true, weight: "1kg", value: "0.02c", icon: "milk"),
    ],
    species: [
        (id: "hen", sort: 1, level: "0", price: ("8.00c", "6.00c"), sold: true, carries: "10h",
         grows: "10h", young: (2, 3), eats: 2, gives: [(item: "egg", every: "45m", female: true)],
         set: More("3%")),
        (id: "sheep", sort: 2, level: "0", price: ("10.00c", "9.00c"), sold: true, carries: "18h",
         grows: "16h", young: (1, 2), eats: 12,
         gives: [(item: "wool", every: "60m"), (item: "milk", every: "15m", female: true)],
         set: More("3%")),
        (id: "horse", sort: 3, level: "0", price: ("12.00c", "11.00c"), sold: true, trust: 2,
         carries: "34h", grows: "30h", young: (1, 1), pulls: true,
         set: Mods([(target: Speed(Skill("woodcutting")), op: Pct("-1%"))])),
        (id: "dog", sort: 4, level: "0", trust: 3,
         beast: (every: "2s", damage: ("3", "5"), kind: Bite, edge: "60"), set: More("3%")),
    ],
    traits: [
        (id: "heavy", sort: 1, weight: 10, suits: Givers, gives: 15),
        (id: "deep", sort: 2, weight: 10, suits: Givers, holds: 33),
        (id: "twins", sort: 3, weight: 10, twins: 100),
        (id: "strong", sort: 4, weight: 10, suits: Beasts, strikes: 10),
        (id: "greedy", sort: 5, weight: 10, suits: Givers, fault: true, eats: 50),
    ],
    actions: [
        (id: "do_rounds", skill: "ranching", kind: Tend, tab: "pens", time: "6s", difficulty: "0",
         base_gain: "0.03", never_fails: true, herd: (rounds: true)),
        (id: "cut_hay", skill: "ranching", kind: Gather, tab: "herd", time: "6s", difficulty: "0",
         base_gain: "0.05", outputs: [(item: "hay", count: (2, 2))]),
        (id: "gather_eggs", skill: "ranching", kind: Gather, tab: "herd", time: "6s",
         difficulty: "0", base_gain: "0.05", never_fails: true, outputs: [(item: "egg")],
         herd: (of: ["hen"], store: "egg")),
        (id: "groom", skill: "ranching", kind: Tend, tab: "herd", time: "6s", difficulty: "0",
         base_gain: "0.05", never_fails: true, herd: (tends: 12)),
        (id: "shear", skill: "ranching", kind: Gather, tab: "herd", time: "6s", difficulty: "0",
         base_gain: "0.05", outputs: [(item: "wool")], herd: (of: ["sheep"], store: "wool")),
        (id: "milk_ewe", skill: "ranching", kind: Gather, tab: "herd", time: "6s", difficulty: "20",
         base_gain: "0.05", requires: [Skill("ranching", "20")], outputs: [(item: "milk")],
         herd: (of: ["sheep"], store: "milk")),
        (id: "tame_dog", skill: "ranching", kind: Tend, tab: "herd", time: "6s", difficulty: "0",
         base_gain: "0.05", never_fails: true, herd: (tames: "dog")),
        (id: "catch_horse", skill: "ranching", kind: Tend, tab: "herd", time: "6s", difficulty: "0",
         base_gain: "0.05", never_fails: true, herd: (tames: "horse")),
        (id: "seek_eggs", skill: "ranching", kind: Gather, tab: "herd", time: "6s",
         difficulty: "0", base_gain: "0.05", never_fails: true, extra: "yard_finds",
         herd: (of: ["hen"], store: "egg")),
    ],
    loot: [(id: "yard_finds", rolls: 1, entries: [(item: "hay", weight: 1)])],
    tuning: [Ranch((
        skill: "ranching", rounds: "do_rounds",
        built_of: ("plank", "nails", "shaft"),
        pens: [(level: "0", planks: 2, nails: 3, shafts: 1), (level: "0", planks: 2, nails: 3, shafts: 1),
               (level: "0", planks: 2, nails: 3, shafts: 1), (level: "9", planks: 4, nails: 6, shafts: 2)],
        places: (4, 6), den: (1, ["20"]), feeds: [("hay", "1h"), ("good_hay", "3h")],
        trough: "24h", store: "24h", gives: [("0", "0.6"), ("50", "1.0"), ("100", "2.0")],
        limit: [("0", "35"), ("50", "75"), ("100", "100")], traits: ["30", "60"],
        coats: (60, 25, 12, 3), coat_prices: ("1", "1", "1.4", "2"), genes: ((15, 35), (25, 45), (40, 60)), names: 12, sale: "20%",
        bred: [("60", "1"), ("100", "3")],
        harness: [(target: Speed(Skill("woodcutting")), op: Pct("-0.01%"))],
        strike_gain: "0.012", bond: [("0", "0"), ("100", "100")],
    ))],
    text: {
        "page.yard": "Yard", "tab.yard.pens": "Pens", "tab.yard.herd": "Herd",
        "skill.ranching": "Ranching",
        "item.nails": "Nails", "item.nails.about": "Nails.", "item.shaft": "Shaft",
        "item.shaft.about": "A shaft.", "item.hay": "Hay", "item.hay.about": "Hay.",
        "item.good_hay": "Good hay", "item.good_hay.about": "Hay.", "item.egg": "Egg",
        "item.egg.about": "An egg.", "item.wool": "Wool", "item.wool.about": "Wool.",
        "item.milk": "Milk", "item.milk.about": "Milk.",
        "action.do_rounds": "Rounds", "action.cut_hay": "Cut hay",
        "action.gather_eggs": "Gather eggs", "action.groom": "Groom", "action.shear": "Shear",
        "action.milk_ewe": "Milk a ewe", "action.tame_dog": "Tame a dog",
        "action.catch_horse": "Catch a horse",
        "action.seek_eggs": "Seek eggs",
        "species.hen": "Hens", "species.sheep": "Sheep", "species.horse": "Horses",
        "species.dog": "Dog",
        "trait.heavy": "Heavy", "trait.heavy.about": "Gives more.",
        "trait.deep": "Deep", "trait.deep.about": "Holds more.",
        "trait.twins": "Twins", "trait.twins.about": "One more young.",
        "trait.strong": "Strong", "trait.strong.about": "Strikes harder.",
        "trait.greedy": "Greedy", "trait.greedy.about": "Eats more.",
    },
)"#;

/// The tiny content with [`RANCH`], built.
#[must_use]
pub fn with_ranch() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("ranch.ron", RANCH)])
}

/// The tiny content, built.
#[must_use]
pub fn tiny() -> Arc<Content> {
    built(&[("tiny.ron", TINY)])
}

/// The tiny content with logs and a saw dear enough to sell one by one, and not only in
/// bundles (ticket 0719), and the files `more` beside it.
#[must_use]
pub fn dear(more: &[(&str, &str)]) -> Arc<Content> {
    let tiny = TINY
        .replace(
            r#"weight: "18kg", value: "0.02c""#,
            r#"weight: "18kg", value: "9.00c""#,
        )
        .replace(
            r#"weight: "1kg", value: "0.90c", icon: "saw""#,
            r#"weight: "1kg", value: "90.00c", icon: "saw""#,
        );
    let own = [("tiny.ron", tiny.as_str())];
    built(&[&own, more].concat())
}

/// The tiny content with [`PARTS`], built.
#[must_use]
pub fn with_parts() -> Arc<Content> {
    built(&[("tiny.ron", TINY), ("parts.ron", PARTS)])
}

fn built(files: &[(&str, &str)]) -> Arc<Content> {
    let files: Vec<ContentFile<'_>> = files
        .iter()
        .map(|&(path, text)| ContentFile { path, text })
        .collect();
    match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("the tiny content doesn't build: {errors:?}"),
    }
}
