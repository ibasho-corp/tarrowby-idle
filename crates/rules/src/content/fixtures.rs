//! Content built in code for the rules' tests, which never read files:
//! two characteristics, a page and two skills, two materials and the core
//! tuning, written as one content file in [`TINY`] and built as the game
//! builds its own. Ticket 0209 adds its items, actions and creature; system
//! tickets grow it, append-only.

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
    ],
    materials: [
        (id: "birch", class: Wood, tier: 1, difficulty: "0", improve_difficulty: "0",
         value: "1.0", ink: "wood_pale"),
        (id: "oak", class: Wood, tier: 2, difficulty: "10", improve_difficulty: "5",
         value: "1.4", ink: "wood_dark"),
    ],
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
        Start((coins: "50c")),
    ],
    text: {
        "char.might": "Might", "char.reason": "Reason",
        "group.gathering": "Gathering", "page.woodland": "Woodland",
        "skill.woodcutting": "Woodcutting", "skill.carpentry": "Carpentry",
        "material.birch": "Birch", "material.oak": "Oak",
    },
)"#;

/// The tiny content, built.
#[must_use]
pub fn tiny() -> Arc<Content> {
    let file = ContentFile {
        path: "tiny.ron",
        text: TINY,
    };
    match Content::build(&[file]) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("the tiny content doesn't build: {errors:?}"),
    }
}
