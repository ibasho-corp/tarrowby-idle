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
        (id: "might", group: "brawn", start: "19.5", base: "20",
         per_point: [(target: Damage, op: Pct("0.5%"))]),
        (id: "reason", group: "wits", start: "19.5", base: "20"),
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
        (id: "hatchet", kind: Tool, chars: [("might", "2%")], icon: "skill_hatchet"),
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
         weight: "24kg", value: "2i", icon: "log"),
        (id: "plank_{m}", over: ["birch", "oak"], stack: true, tags: ["plank"], material: "{m}",
         weight: "2kg", value: "1i", icon: "plank"),
        (id: "hatchet", tags: ["tool"], material: "oak", weight: "1.5kg", value: "1c 20i",
         icon: "hatchet", tool: (kind: "felling"),
         equip: (slot: "main_hand", weapon: (skill: "hatchet", damage: ("2", "6"), kind: Slash,
                 swing: "3s"))),
        (id: "saw", tags: ["tool"], material: "oak", weight: "1kg", value: "90i", icon: "saw",
         tool: (kind: "saw"), improve: ("wood", "carpentry")),
    ],
    actions: [
        (id: "fell_{m}", over: ["birch", "oak"], skill: "woodcutting", kind: Gather, tab: "fell",
         time: "6s", min_time: "2.5s", difficulty: "{m.difficulty}", base_gain: "0.05",
         requires: [Skill("woodcutting", "{m.tier_req}")],
         tool: (kind: "felling", need: Required, wear: "0.02"),
         outputs: [(item: "log_{m}", count: (1, 1))], source_cap: "40",
         rarity: true),
        (id: "saw_plank_{m}", over: ["birch", "oak"], skill: "carpentry", kind: Make, tab: "saw",
         time: "4s", min_time: "1.5s", difficulty: "3", base_gain: "0.03",
         tool: (kind: "saw", need: Required, wear: "0.01"),
         inputs: [Item(item: "log_{m}", count: 1)], outputs: [(item: "plank_{m}", count: (4, 4))]),
    ],
    improve: [(id: "wood", steps: [Tool("saw"), Material("log")], margin: "10")],
    loot: [(id: "rat", rolls: 1, nothing: 50, entries: [(item: "log_birch", weight: 10)])],
    creatures: [
        (id: "large_rat", wounds_max: "20", attack: "4", defense: "3", swing: "2.4s",
         damage: ("0.5", "2"), kind: Bite, armour: {Crush: "5%"}, weak: High, loot: "rat",
         respawn: "3s", prefixes: ["hardy"], icon: "rat"),
    ],
    prefixes: [(id: "hardy", weight: 20, mods: [(target: Defense, op: Pct("20%"))], loot_bonus: "1.1")],
    shops: [(id: "trader", offers: [
        (give: Item(item: "saw", ql: "20"), price: "1c 50i"),
        (give: BankSlots(8), price: "20c", growth: "150%", limit: 20),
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
            char_bonus: [("20", "0"), ("100", "5")],
            fam_level: [("0", "0"), ("1000", "100")],
            fam_bonus: [("0", "0"), ("100", "5")],
            fam_speed: [("0", "1.0"), ("100", "0.9")],
            fam_floor: [("0", "0.6"), ("100", "0.8")],
            wear_by_ql: [("0", "2.0"), ("100", "0.5")],
            damage_penalty: [("0", "1.0"), ("100", "0")],
            parent_divisor: 10,
            tool_skill_divisor: 10,
            tool_skill_share: "50%",
            char_headroom: [("0", "1.0"), ("100", "0")],
            gain_cap: "1.0",
            improve_difficulty: [("0", "0"), ("100", "100")],
            improve_cap: [("0", "1"), ("100", "100")],
            improve_step: [("0", "1"), ("100", "0.1")],
            sweet_spot: (77, "23"),
            sweet_mult: "2.0",
            fail_damage: "0.5",
            crit_fail: "1%",
            crit_loss: "1",
            offline_cap: "12h",
            price_by_ql: [("0", "0.1"), ("50", "1.0"), ("100", "4.0")],
            sell_ratio: "40%",
        )),
        Start((tools: [("hatchet", "20"), ("saw", "20")], coins: "50c")),
        Combat((
            fighting: "fighting", normal: "normal_fighting", fighting_divisor: 10, defense: "30",
            base_gain: "0.03", crit: "5%", crit_mult: "1.5",
            ql_damage: [("0", "0.5"), ("100", "1.5")], flee_at: "70", death: "1m",
            death_damage: "10", wounds_after_death: "50", plain_weight: 60, drop_ql: "20",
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
        "shop.trader": "Trader",
    },
)"#;

/// A second file beside [`TINY`]: a tool made of a part that doesn't stack
/// (ticket 0211), a saw blade cut from planks and fitted to one.
pub const PARTS: &str = r#"(
    items: [
        (id: "saw_blade", tags: ["tool_head"], material: "oak", weight: "500g", value: "30i",
         icon: "saw_blade"),
    ],
    actions: [
        (id: "cut_saw_blade", skill: "carpentry", kind: Make, tab: "saw", time: "5s",
         difficulty: "3", base_gain: "0.03", tool: (kind: "saw", need: Required, wear: "0.01"),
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
        (id: "berry", stack: true, tags: ["bait"], weight: "100g", value: "1i", icon: "berry"),
        (id: "nut", stack: true, tags: ["bait"], weight: "100g", value: "1i", icon: "nut"),
        (id: "gem", stack: true, tags: ["bait"], weight: "1g", value: "90i", icon: "gem"),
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
        (id: "bread", stack: true, weight: "1kg", value: "9i", icon: "bread", food: (lasts: "30m", carbs: "100%")),
        (id: "steak", stack: true, weight: "1kg", value: "9i", icon: "steak", food: (lasts: "30m", protein: "100%")),
        (id: "nuts", stack: true, weight: "1kg", value: "9i", icon: "nuts", food: (lasts: "30m", fat: "100%")),
        (id: "greens", stack: true, weight: "1kg", value: "9i", icon: "greens", food: (lasts: "30m", vitamins: "100%")),
        (id: "stew", stack: true, weight: "1kg", value: "9i", icon: "stew",
         food: (lasts: "30m", complexity: 4, carbs: "30%", protein: "40%", vitamins: "30%")),
        (id: "bed", tags: ["bed"], weight: "9kg", value: "90i", icon: "bed"),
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

/// The tiny content, built.
#[must_use]
pub fn tiny() -> Arc<Content> {
    built(&[("tiny.ron", TINY)])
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
