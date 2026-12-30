//! What a creature's facts say of the kinds of damage (ticket 0720), with the
//! game's own content: the shares are the data's, a line follows the weapon in
//! hand, and each kind has one name everywhere.

use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::combat::{FactView, kind_facts};
use game::pages::gear_facts::{self, KINDS, kind_key};
use game::text::Text;
use rules::content::kinds::creature::DmgKind;
use rules::gear::GearCmd;
use rules::{Command, Content, InstanceId, Mult, Ql, Sim};
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

const EVERY: [DmgKind; 8] = [
    DmgKind::Crush,
    DmgKind::Slash,
    DmgKind::Pierce,
    DmgKind::Bite,
    DmgKind::Burn,
    DmgKind::Cold,
    DmgKind::Acid,
    DmgKind::Venom,
];

fn ctx() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// Whether the private content is there.
fn whole(content: &Content) -> bool {
    content.creatures.names.get("pillarback").is_some()
}

/// Puts a new `item` in hand.
fn hold(sim: &mut Sim, item: &str) {
    let content = Arc::clone(&sim.content);
    let id = content.items.names.get(item);
    let id = id.unwrap_or_else(|| panic!("no {item}"));
    let thing = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, id, 1, Ql(50 * Ql::SCALE));
    let wear = sim.apply(&Command::Gear(GearCmd::Wear(thing)));
    assert!(wear.is_ok(), "{item}: {wear:?}");
}

/// The label, the value and the mark of each fact of `creature`.
fn told(ctx: &Ctx<Data>, sim: &Sim, creature: &str, short: bool) -> Vec<FactView> {
    let content = &sim.content;
    let id = content.creatures.names.get(creature);
    let def = content
        .creatures
        .get(id.unwrap_or_else(|| panic!("no {creature}")));
    let (text, fmt) = (Text::over(ctx, &content.text), Fmt::of(ctx));
    kind_facts(sim, def, short, &text, &fmt)
}

fn plain(facts: &[FactView]) -> Vec<(&str, &str, Option<bool>)> {
    let all = facts.iter();
    all.map(|f| (f.label.as_str(), f.value.as_str(), f.helps))
        .collect()
}

#[test]
fn the_facts_say_the_shares_of_the_data_and_follow_the_weapon() {
    let ctx = ctx();
    let content = Arc::clone(&ctx.game.own);
    if !whole(&content) {
        return;
    }
    let share = |creature: &str, more: bool, kind| {
        let id = content.creatures.names.get(creature).unwrap();
        let def = content.creatures.get(id);
        if more {
            def.more[&kind]
        } else {
            def.armour[&kind]
        }
    };
    assert_eq!(share("pillarback", false, DmgKind::Slash), Mult(4_500));
    assert_eq!(share("snow_cat", true, DmgKind::Pierce), Mult(1_500));
    let mut sim = Sim::new(Arc::clone(&content), 1);
    hold(&mut sim, "longsword_iron");
    assert_eq!(
        plain(&told(&ctx, &sim, "pillarback", false)),
        [
            ("Its Damage Type", "Blunt hits", None),
            ("Weakness: Blunt hits", "+25% damage", None),
            ("Resistance: Cuts", "-45% damage", None),
            ("Your Weapon: Cuts", "-45% damage", Some(false)),
            ("Resistance: Stabs", "-35% damage", None),
        ]
    );
    assert_eq!(
        plain(&told(&ctx, &sim, "pillarback", true)),
        [
            ("Weakness", "", None),
            ("Blunt hits", "+25%", None),
            ("Resistance", "", None),
            ("Cuts", "-45%", None),
            ("Stabs", "-35%", None),
            ("Your Weapon", "-45%", Some(false)),
        ]
    );
    let cat = [
        ("Its Damage Type", "Cuts", None),
        ("Weakness: Stabs", "+15% damage", None),
    ];
    assert_eq!(plain(&told(&ctx, &sim, "snow_cat", false)), cat);
    // In a column each sort has the same word over it.
    let short = [("Weakness", "", None), ("Stabs", "+15%", None)];
    assert_eq!(plain(&told(&ctx, &sim, "snow_cat", true)), short);
    // Another weapon in hand.
    hold(&mut sim, "sharpened_spear");
    let yours = ("Your Weapon: Stabs", "+15% damage", Some(true));
    let facts = told(&ctx, &sim, "snow_cat", false);
    assert_eq!(plain(&facts), [cat[0], cat[1], yours]);
    let facts = told(&ctx, &sim, "pillarback", false);
    let marked: Vec<_> = facts.iter().filter(|f| f.helps.is_some()).collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].value, "-35% damage");
}

/// All of it has room in a fighter's column: nine lines, the chance to hit, a block of
/// its own and up to three of its damage over these. The weapon held has its place under
/// the bars. That none is cut or covered, at the longest words, `it`'s `fits` sees.
#[test]
fn no_creature_has_more_facts_than_there_is_room_for() {
    let ctx = ctx();
    let content = Arc::clone(&ctx.game.own);
    if !whole(&content) {
        return;
    }
    for weapon in ["longsword_iron", "sharpened_spear", "club"] {
        let mut sim = Sim::new(Arc::clone(&content), 1);
        hold(&mut sim, weapon);
        for (_, def) in content.creatures.iter() {
            let blunt = def.kind == DmgKind::Crush;
            let over = 3 + usize::from(def.block.0 > 0) + usize::from(blunt);
            let kinds = told(&ctx, &sim, &def.id, true);
            let facts = over + kinds.iter().filter(|f| f.helps.is_none()).count();
            assert!(facts <= 9, "{}: {facts}", def.id);
        }
    }
}

/// One name for each kind: gear lists its kinds by the key all else asks for, and
/// no text has a second set of names.
#[test]
fn each_kind_of_damage_has_one_name() {
    for (kind, key) in KINDS {
        assert_eq!(key, kind_key(kind));
    }
    let ctx = ctx();
    let text = Text::over(&ctx, &ctx.game.own.text);
    let mut names: Vec<String> = EVERY.map(|kind| text.get(kind_key(kind))).into();
    assert_eq!(
        names,
        [
            "Blunt hits",
            "Cuts",
            "Stabs",
            "Bites",
            "Fire",
            "Frost",
            "Acid",
            "Venom"
        ]
    );
    assert_eq!(gear_facts::kind_word(DmgKind::Burn, &text), "fire");
    names.dedup();
    assert_eq!(names.len(), EVERY.len());
    let english = include_str!("../files/en.ron");
    for kind in ["crush", "slash", "pierce", "bite", "burn", "cold"] {
        let ends = format!(".{kind}\":");
        assert_eq!(english.matches(&ends).count(), 1, "{kind}");
    }
}
