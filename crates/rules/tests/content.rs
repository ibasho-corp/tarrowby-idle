//! The content's loader and checks (tickets 0203, 0209): the tiny fixture
//! builds clean, templates expand per material, dense ids are stable, and
//! each kind of bad file is reported with its file and line, all at once.

use rules::content::fixtures::{TINY, tiny};
use rules::content::kinds::action::{Need, Req};
use rules::content::kinds::creature::DmgKind;
use rules::content::kinds::page::PageLayout;
use rules::content::kinds::shop::Give;
use rules::content::{BuildOptions, Content, ContentError, ContentFile, RenameKind};
use rules::mods::Op;
use rules::units::Worth;
use rules::{Coins, Grams, Mult, Pts, SkillId};

/// The tiny content with `bad` (named `bad.ron`) laid beside it.
fn with(bad: &str) -> Result<Content, Vec<ContentError>> {
    with_options(bad, &BuildOptions::default())
}

fn with_options(bad: &str, options: &BuildOptions) -> Result<Content, Vec<ContentError>> {
    let files = [
        ContentFile {
            path: "tiny.ron",
            text: TINY,
        },
        ContentFile {
            path: "bad.ron",
            text: bad,
        },
    ];
    Content::build_with(&files, options)
}

/// The problems of `bad`, which must not build.
fn errors(bad: &str) -> Vec<ContentError> {
    match with(bad) {
        Ok(_) => panic!("built:\n{bad}"),
        Err(errors) => errors,
    }
}

/// Asserts a problem in `bad.ron` on `line` whose message holds `words`.
fn assert_problem(errors: &[ContentError], line: u32, words: &str) {
    assert!(
        errors
            .iter()
            .any(|e| e.file == "bad.ron" && e.line == Some(line) && e.message.contains(words)),
        "no `{words}` at bad.ron:{line} in {errors:#?}"
    );
}

#[test]
fn the_tiny_content_builds_with_no_problem() {
    let c = tiny();
    assert_eq!(c.skills.len(), 5);
    assert_eq!(c.chars.len(), 2);
    assert!(c.warnings.is_empty(), "{:#?}", c.warnings);
    assert_eq!(c.tuning.core.offline_cap, 12 * 3_600);
    assert_eq!(c.tuning.start.coins, Coins(50));
    let (carpentry, skill) = c.skills.find("carpentry").expect("carpentry");
    assert_eq!(skill.parent, c.skills.names.get("woodcutting"));
    assert_eq!(skill.parent_share, Mult(2_000));
    assert_eq!(c.children[&skill.parent.expect("a parent")], [carpentry]);
}

#[test]
fn every_kind_resolves() {
    let c = tiny();
    let (_, might) = c.chars.find("might").expect("might");
    assert_eq!(
        (might.start, might.base),
        (Pts::points(10), Pts::points(10))
    );
    assert_eq!(might.per_point[0].op, Op::Pct(50));
    let (_, page) = c.pages.find("woodland").expect("woodland");
    let gathering = c.groups.names.get("gathering").expect("gathering");
    assert_eq!(page.group, gathering);
    assert_eq!(c.groups.get(gathering).sort, 10);
    assert_eq!(page.layout, PageLayout::Cards);
    let carpentry = c.skills.names.get("carpentry").expect("carpentry");
    assert_eq!(page.tabs[1].skills, [carpentry]);
    assert_eq!(page.hosts.len(), 2);
    let (_, oak) = c.materials.find("oak").expect("oak");
    assert_eq!((oak.tier, oak.value), (2, Mult(14_000)));
    assert_eq!(oak.difficulty, Pts::points(10));
    let woodcutting = c.skills.get(c.skills.names.get("woodcutting").expect("wc"));
    assert_eq!(
        (woodcutting.start, woodcutting.fail_gain),
        (Pts::ONE, Mult::ONE)
    );
    assert_eq!(c.tuning.core.restore_time, 360);
    assert_eq!(c.text["skill.carpentry"], "Carpentry");
}

#[test]
fn dense_ids_follow_sorted_string_ids() {
    let c = tiny();
    assert_eq!(c.skills.names.get("carpentry"), Some(SkillId(0)));
    assert_eq!(c.skills.names.get("fighting"), Some(SkillId(1)));
    assert_eq!(c.skills.names.get("woodcutting"), Some(SkillId(4)));
    let names: Vec<&str> = c.materials.iter().map(|(_, m)| m.id.as_str()).collect();
    assert_eq!(names, ["birch", "oak"]);
    // A row written first in the file still numbers by its id.
    let reordered = TINY.replace(
        "    skills: [\n",
        "    skills: [\n        (id: \"zzz\", kind: Passive, icon: \"x\"),\n",
    );
    let errors = Content::build(&[ContentFile {
        path: "tiny.ron",
        text: &reordered,
    }])
    .expect_err("the new skill has no text");
    assert!(
        errors.iter().all(|e| e.message.contains("zzz")),
        "{errors:#?}"
    );
    let text = reordered.replace(
        "    text: {\n",
        "    text: {\n        \"skill.zzz\": \"Z\",\n",
    );
    let again = Content::build(&[ContentFile {
        path: "tiny.ron",
        text: &text,
    }])
    .expect("with its text");
    assert_eq!(again.skills.names.get("carpentry"), Some(SkillId(0)));
    assert_eq!(again.skills.names.get("zzz"), Some(SkillId(5)));
}

#[test]
fn a_build_reports_every_problem_at_once() {
    let bad = "(\n  skills: [(id: \"Bad Id\", kind: Main, icon: \"x\")],\n  pages: [(id: \"forge\", group: \"smiths\", layout: Workbench, icon: \"x\", sort: 1)],\n)";
    let errors = errors(bad);
    assert_problem(&errors, 2, "write ids in a-z");
    assert_problem(&errors, 3, "no group `smiths`");
    assert_problem(&errors, 3, "no text `page.forge`");
}

#[test]
fn an_unknown_field_is_named() {
    let bad = "(\n  skills: [\n    (id: \"a\", kind: Main, icon: \"x\", colour: 3),\n  ],\n)";
    assert_problem(&errors(bad), 3, "colour");
}

#[test]
fn a_float_is_refused() {
    let bad = "(\n  materials: [(id: \"elm\", class: Wood, tier: 1,\n    difficulty: 2.5, improve_difficulty: \"0\", value: \"1\", ink: \"x\")],\n)";
    assert_problem(&errors(bad), 3, "write decimals as text");
}

/// A kind of tool no item is, in what practice with a tool is worth, would give
/// nothing without a word (ticket 0742).
#[test]
fn practice_with_a_kind_of_tool_there_is_not_is_refused() {
    let build = |kind: &str| {
        let own = format!("tool_practice: [(kind: \"{kind}\", share: \"5%\")]");
        let text = TINY.replace("tool_practice: []", &own);
        assert_ne!(text, TINY);
        let path = "tiny.ron";
        let options = BuildOptions {
            strict: true,
            ..BuildOptions::default()
        };
        let built = Content::build_with(&[ContentFile { path, text: &text }], &options);
        let mut errors = built.err().unwrap_or_default();
        errors.retain(|e| e.message.contains("tool_practice"));
        errors
    };
    assert_eq!(build("saw"), []);
    let errors = build("swa");
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors[0].message.contains("of the kind `swa`"),
        "{errors:#?}"
    );
    let at = TINY.lines().position(|l| l.contains("tool_practice"));
    assert_eq!(errors[0].line.map(|n| n as usize), at.map(|at| at + 1));
}

#[test]
fn a_bad_duration_is_refused() {
    let bad = "(\n  tuning: [Core((\n    offline_cap: \"12\",\n  ))],\n)";
    assert_problem(&errors(bad), 3, "unit is missing");
}

#[test]
fn a_duplicate_id_names_both_places() {
    let bad = "(\n  groups: [\n    (id: \"crafting\", sort: 2, icon: \"x\"),\n    (id: \"gathering\", sort: 1, icon: \"x\"),\n  ],\n  text: {\"group.crafting\": \"Crafting\"},\n)";
    let errors = errors(bad);
    assert_problem(&errors, 4, "group `gathering` again");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("first at tiny.ron:"))
    );
}

#[test]
fn an_unknown_reference_is_named() {
    let bad = "(\n  skills: [(id: \"mining\", kind: Main, icon: \"x\",\n    chars: [(\"might\", \"1%\"),\n            (\"grit\", \"1%\")])],\n  text: {\"skill.mining\": \"Mining\"},\n)";
    assert_problem(&errors(bad), 4, "no characteristic `grit`");
}

#[test]
fn a_parent_cycle_is_refused() {
    let bad = "(\n  skills: [\n    (id: \"aa\", kind: Passive, parent: \"bb\", icon: \"x\"),\n    (id: \"bb\", kind: Passive, parent: \"aa\", icon: \"x\"),\n  ],\n  text: {\"skill.aa\": \"A\", \"skill.bb\": \"B\"},\n)";
    let errors = errors(bad);
    assert_problem(&errors, 3, "its own ancestor");
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
fn an_unsorted_curve_is_refused() {
    let bad = "(\n  tuning: [Core((\n    speed: [(\"50\", \"1.0\"), (\"10\", \"0.5\")],\n  ))],\n)";
    assert_problem(&errors(bad), 3, "must rise from left to right");
}

#[test]
fn a_curve_that_turns_back_is_refused() {
    let file = TINY.replace(
        "success: [(\"-40\", \"2%\"), (\"0\", \"50%\"), (\"40\", \"98%\")]",
        "success: [(\"-40\", \"2%\"), (\"0\", \"50%\"), (\"40\", \"30%\")]",
    );
    assert_ne!(file, TINY);
    let errors = Content::build(&[ContentFile {
        path: "bad.ron",
        text: &file,
    }])
    .expect_err("a success curve that falls back");
    let line = file
        .lines()
        .position(|l| l.contains("success:"))
        .expect("success")
        + 1;
    let line = u32::try_from(line).expect("a line");
    assert_problem(&errors, line, "`success` must only rise or only fall");
}

#[test]
fn a_tuning_part_twice_is_refused() {
    let bad = "(\n  tuning: [\n    Start((coins: \"1.00c\")),\n  ],\n)";
    assert_problem(&errors(bad), 3, "tuning part `Start` again");
}

#[test]
fn a_missing_text_key_is_named() {
    let bad = "(\n  groups: [\n    (id: \"crafting\", sort: 2, icon: \"x\"),\n  ],\n)";
    assert_problem(&errors(bad), 3, "no text `group.crafting`");
}

#[test]
fn a_text_key_twice_is_refused() {
    let bad = "(\n  text: {\n    \"skill.carpentry\": \"Joinery\",\n  },\n)";
    assert_problem(&errors(bad), 3, "text `skill.carpentry` again");
}

#[test]
fn a_denied_term_or_the_title_is_refused() {
    let bad = "(\n  groups: [\n    (id: \"grimvale_lore\", sort: 2, icon: \"x\"),\n  ],\n  text: {\n    \"group.grimvale_lore\": \"Lore\",\n    \"tip.x\": \"Welcome to Placeholder Quest\",\n  },\n)";
    let options = BuildOptions {
        forbidden: vec!["Grimvale".into(), "Placeholder Quest".into()],
        ..BuildOptions::default()
    };
    let errors = with_options(bad, &options).expect_err("denied names");
    assert_problem(&errors, 3, "denied name `Grimvale`");
    assert_problem(&errors, 6, "denied name `Grimvale`");
    assert_problem(&errors, 7, "denied name `Placeholder Quest`");
}

#[test]
fn a_page_with_no_skill_warns_on_stand_ins_and_refuses_a_private_build() {
    let bad = "(\n  pages: [\n    (id: \"empty\", group: \"gathering\", layout: Sheet, icon: \"x\", sort: 2),\n  ],\n  text: {\"page.empty\": \"Empty\"},\n)";
    let built = with(bad).expect("a warning only");
    assert_eq!(built.warnings.len(), 1, "{:#?}", built.warnings);
    assert!(built.warnings[0].warning);
    let strict = BuildOptions {
        strict: true,
        ..BuildOptions::default()
    };
    let errors = with_options(bad, &strict).expect_err("strict");
    assert_problem(&errors, 3, "page `empty` hosts no skill");
    // The character page shows every skill, and hosts none.
    let character = bad.replace("layout: Sheet", "layout: Character");
    let built = with_options(&character, &strict).expect("a page of them all");
    assert!(built.warnings.is_empty(), "{:#?}", built.warnings);
}

#[test]
fn renames_point_at_ids_that_exist() {
    let bad = "(\n  renames: [\n    (kind: Skill, from: \"lumbering\", to: \"woodcutting\"),\n    (kind: Skill, from: \"old\", to: \"gone\"),\n    (kind: Skill, from: \"carpentry\", to: \"woodcutting\"),\n  ],\n)";
    let errors = errors(bad);
    assert_problem(&errors, 4, "no rename target `gone`");
    assert_problem(&errors, 5, "still in use");
    assert_eq!(errors.len(), 2, "{errors:#?}");
    let good = "(renames: [(kind: Skill, from: \"lumbering\", to: \"woodcutting\")])";
    let built = with(good).expect("a good rename");
    let renamed = built.renames.get(RenameKind::Skill, "lumbering");
    assert_eq!(renamed, Some("woodcutting"));
}

#[test]
fn no_files_build_an_empty_content() {
    let c = Content::build(&[]).expect("nothing to refuse");
    assert!(c.skills.is_empty() && c.items.is_empty() && c.text.is_empty());
    assert_eq!(
        c.fingerprint,
        Content::build(&[]).expect("again").fingerprint
    );
}

#[test]
fn template_rows_expand_per_material() {
    let c = tiny();
    let (_, fell) = c.actions.find("fell_oak").expect("fell_oak");
    assert_eq!(fell.difficulty, Pts::points(10));
    assert_eq!(fell.time, 360);
    assert_eq!(fell.min_time, 150);
    assert_eq!(
        fell.outputs[0].item,
        c.items.names.get("log_oak").expect("log_oak")
    );
    let (_, birch) = c.actions.find("fell_birch").expect("fell_birch");
    assert_eq!(birch.difficulty, Pts::ZERO);
    assert_eq!(c.text["item.log_oak"], "Oak log");
    assert_eq!(c.text["item.plank_birch.about"], "A sawn Birch board.");
    assert_eq!(c.text["action.saw_plank_oak"], "Saw Oak planks");
    assert!(!c.text.keys().any(|k| k.contains('{')));
}

#[test]
fn a_template_problem_names_its_line_and_material() {
    let bad = "(\n  items: [\n    (id: \"chip_{m}\", over: [\"birch\", \"teak\"],\n     weight: \"{m.density}\", value: \"0.01c\", icon: \"x\"),\n  ],\n)";
    let found = errors(bad);
    assert_problem(&found, 3, "no material `teak`");
    assert_problem(&found, 3, "`birch` has no `density`");
    let bad = "(\n  items: [\n    (id: \"chip_{m}\", over: [\"birch\", \"oak\"],\n     weight: \"{m.tier}\", value: \"0.01c\", icon: \"x\"),\n  ],\n)";
    assert_problem(&errors(bad), 3, "in the copy for material `birch`");
}

#[test]
fn reachability_warns_on_stand_ins_and_refuses_a_private_build() {
    let bad = "(\n  actions: [\n    (id: \"glue\", skill: \"carpentry\", kind: Make, time: \"1s\", difficulty: \"1\", base_gain: \"0.01\",\n     inputs: [Tag(tag: \"tool\")], outputs: [(item: \"saw\")]),\n    (id: \"burn\", skill: \"carpentry\", kind: Make, time: \"1s\", difficulty: \"1\", base_gain: \"0.01\",\n     inputs: [Item(item: \"plank_birch\")], outputs: [(item: \"hatchet\")]),\n  ],\n  text: {\"action.glue\": \"Glue\", \"action.burn\": \"Burn\"},\n)";
    let built = with(bad).expect("warnings only");
    assert!(built.warnings.is_empty(), "{:#?}", built.warnings);
    let lonely = "(\n  items: [(id: \"gem\", weight: \"1g\", value: \"0.01c\", icon: \"x\")],\n  actions: [\n    (id: \"cut\", skill: \"carpentry\", kind: Make, time: \"1s\", difficulty: \"1\", base_gain: \"0.01\",\n     inputs: [Item(item: \"gem\")], outputs: [(item: \"saw\")]),\n  ],\n  text: {\"action.cut\": \"Cut\", \"item.gem\": \"Gem\", \"item.gem.about\": \"Shiny.\"},\n)";
    let built = with(lonely).expect("warnings only");
    assert!(
        built.warnings.iter().all(|w| w.warning),
        "{:#?}",
        built.warnings
    );
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.message.contains("needs `gem`"))
    );
    let strict = BuildOptions {
        strict: true,
        ..BuildOptions::default()
    };
    let errors = with_options(lonely, &strict).expect_err("strict");
    assert_problem(&errors, 5, "needs `gem`, which nothing gives");
}

#[test]
fn shapes_are_checked() {
    let bad = "(\n  actions: [\n    (id: \"rush\", skill: \"carpentry\", kind: Make, time: \"1s\", min_time: \"2s\",\n     difficulty: \"1\", base_gain: \"0.01\", outputs: [(item: \"saw\", count: (3, 2))]),\n  ],\n  text: {\"action.rush\": \"Rush\"},\n)";
    let errors = errors(bad);
    assert_problem(&errors, 3, "`min_time` is longer than `time`");
    assert_problem(&errors, 3, "from nothing");
    assert_problem(&errors, 4, "first number is above its second");
}

#[test]
fn a_hidden_recipe_is_found_by_its_ingredients() {
    let row = |rest: &str| {
        format!(
            "(actions: [\n(id: \"odd\", skill: \"carpentry\", time: \"4s\", difficulty: \"1\", \
             base_gain: \"0.03\", hidden: true, {rest})], text: {{\"action.odd\": \"Odd\"}})"
        )
    };
    let log = r#"Item(item: "log_oak")"#;
    let twice = row(&format!("kind: Make, inputs: [{log}, {log}]"));
    let built = with(&row(&format!("kind: Make, inputs: [{log}]")));
    assert_eq!(built.map(|c| c.kitchen.hidden.len()), Ok(1));
    for bad in [twice, row("kind: Gather")] {
        assert_problem(&errors(&bad), 2, "is hidden");
    }
}

#[test]
fn items_actions_and_creatures_resolve() {
    let c = tiny();
    assert_eq!(
        (c.items.len(), c.actions.len(), c.creatures.len()),
        (6, 4, 1)
    );
    assert_eq!(c.tuning.start.tools.len(), 2);
    let carpentry = c.skills.names.get("carpentry").expect("carpentry");
    assert_eq!(c.actions_of_skill[&carpentry].len(), 2);
    let log = c.tags.get("log").expect("the log tag");
    assert_eq!(c.items_with_tag[&log].len(), 2);
    let names: Vec<&str> = c.items.iter().map(|(_, i)| i.id.as_str()).collect();
    let sorted = [
        "hatchet",
        "log_birch",
        "log_oak",
        "plank_birch",
        "plank_oak",
        "saw",
    ];
    assert_eq!(names, sorted);
    let (_, saw) = c.items.find("saw").expect("saw");
    assert_eq!((saw.weight, saw.value), (Grams(1_000), Worth(90)));
    let kind = saw.tool.as_ref().map(|t| c.tool_kinds.name(t.kind));
    assert_eq!(kind, Some("saw"));
    let (wood, profile) = c.improve.find("wood").expect("wood");
    assert_eq!(saw.improve.map(|(p, _)| p), Some(wood));
    let steps: Vec<&str> = profile.steps.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(steps, ["trim", "patch"]);
    assert_eq!(c.tags.name(profile.restore), "plank");
    let (_, rat) = c.creatures.find("large_rat").expect("large_rat");
    assert_eq!((rat.swing, rat.respawn), (144, 180));
    assert_eq!(rat.armour[&DmgKind::Crush], Mult(500));
    assert_eq!(c.loot.get(rat.loot).nothing, 50);
    assert_eq!(c.prefixes.get(rat.prefixes[0]).loot_bonus, Mult(11_000));
    let (_, edge) = c.areas.find("edge").expect("edge");
    assert_eq!(edge.foes.len(), 1);
    let (_, trader) = c.shops.find("trader").expect("trader");
    assert_eq!(trader.offers[0].price, Worth(150));
    assert_eq!(trader.offers[1].give, Give::BankSlots(8));
    let (_, fell) = c.actions.find("fell_oak").expect("fell_oak");
    let woodcutting = c.skills.names.get("woodcutting").expect("wc");
    assert_eq!(fell.requires, [Req::Skill(woodcutting, Pts::points(10))]);
    assert_eq!(fell.tool.as_ref().map(|t| t.need), Some(Need::Required));
}

#[test]
fn a_creatures_bad_duration_and_an_unknown_item_are_named() {
    let bad = "(\n  creatures: [(id: \"elk\", wounds_max: \"20\", attack: \"4\", defense: \"3\",\n    swing: \"2.4\", damage: (\"1\", \"2\"), kind: Crush, loot: \"rat\", respawn: \"3s\", icon: \"x\")],\n)";
    assert_problem(&errors(bad), 3, "unit is missing");
    let bad = "(\n  loot: [(id: \"bones\", entries: [\n    (item: \"skull\")])],\n)";
    assert_problem(&errors(bad), 3, "no item `skull`");
}

#[test]
fn item_renames_point_at_items() {
    let good = "(renames: [(kind: Item, from: \"log_white_birch\", to: \"log_birch\")])";
    let built = with(good).expect("a good rename");
    let renamed = built.renames.get(RenameKind::Item, "log_white_birch");
    assert_eq!(renamed, Some("log_birch"));
}

/// Work of Carpentry at level `at` (none: no level asked) that takes `takes` and makes a cut blade
/// or a fine saw, and the texts of all three.
fn blade_and_saw(blade: &str, saw: &str) -> String {
    let work = |id: &str, requires: &str, takes: &str, makes: &str| {
        format!(
            "    (id: \"{id}\", skill: \"carpentry\", kind: Make, tab: \"saw\", time: \"4s\", difficulty: \"1\", \
             base_gain: \"0.05\", requires: [{requires}], inputs: [{takes}], outputs: [(item: \"{makes}\")]),"
        )
    };
    let log = "Item(item: \"log_birch\", count: 1)";
    [
        "(items: [",
        "    (id: \"cut_blade\", stack: true, weight: \"1kg\", value: \"0.90c\", icon: \"x\"),",
        "    (id: \"fine_saw\", stack: true, weight: \"1kg\", value: \"0.90c\", icon: \"x\"),",
        "], actions: [",
        &work("cut_blade", blade, log, "cut_blade"),
        &work(
            "fit_fine_saw",
            saw,
            "Item(item: \"cut_blade\", count: 1)",
            "fine_saw",
        ),
        "], text: {\"item.cut_blade\": \"Cut blade\", \"item.cut_blade.about\": \"A blade.\",",
        "    \"item.fine_saw\": \"Fine saw\", \"item.fine_saw.about\": \"A saw.\",",
        "    \"action.cut_blade\": \"Cut a blade\", \"action.fit_fine_saw\": \"Fit a saw\"})",
    ]
    .join("\n")
}

#[test]
fn nothing_opens_before_what_it_needs() {
    let strict = BuildOptions {
        strict: true,
        ..BuildOptions::default()
    };
    let level = |skill: &str, at: u32| format!("Skill(\"{skill}\", \"{at}\")");
    let (six, five) = (level("carpentry", 6), level("carpentry", 5));
    for (saw, opens) in [("", 1), (&*five, 5)] {
        let bad = blade_and_saw(&six, saw);
        let errors = with_options(&bad, &strict).expect_err("a saw before its blade");
        let words =
            format!("action `fit_fine_saw` opens at {opens}, before its `cut_blade`, had from 6");
        assert_problem(&errors, 6, &words);
        assert_eq!(errors.len(), 1, "{errors:#?}");
        // The stand-ins only warn.
        assert_eq!(with(&bad).expect("a warning only").warnings.len(), 1);
    }
    // Another skill's level doesn't stand for the one that makes the part.
    let other = format!("{five}, {}", level("woodcutting", 9));
    let errors = with_options(&blade_and_saw(&six, &other), &strict).expect_err("still before");
    assert_problem(&errors, 6, "opens at 5, before its `cut_blade`, had from 6");
    // A part from another skill goes by the number of its level.
    let nine = level("woodcutting", 9);
    let both = format!("{}, {nine}", level("carpentry", 2));
    assert!(with_options(&blade_and_saw(&both, &both), &strict).is_ok());
    let errors = with_options(&blade_and_saw(&both, &six), &strict).expect_err("before the wood");
    assert_problem(&errors, 6, "opens at 6, before its `cut_blade`, had from 9");
    assert!(with_options(&blade_and_saw(&six, &six), &strict).is_ok());
}

#[test]
fn a_sure_material_that_could_not_work_is_refused() {
    let bad = |item: &str, more: &str| {
        let row = format!(
            "(items: [\n(id: \"fine\", weight: \"1kg\", value: \"1.00c\", icon: \"log\", {item}),\n\
             (id: \"club\", weight: \"1kg\", value: \"1.00c\", icon: \"log\")],\n\
             actions: [(id: \"cut\", skill: \"carpentry\", kind: Make, tab: \"saw\", time: \"4s\", \
             difficulty: \"3\", base_gain: \"0.05\", inputs: [Tag(tag: \"plank\", count: 2)], \
             outputs: [(item: \"club\")])],\n{more}\n\
             text: {{\"item.fine\": \"Fine\", \"item.fine.about\": \"Fine.\", \"item.club\": \"Club\", \
             \"item.club.about\": \"Club.\", \"action.cut\": \"Cut\"}})"
        );
        with(&row)
    };
    assert!(bad("stack: true, sure_for: [\"plank\"]", "").is_ok());
    for (item, more, words) in [
        ("sure_for: [\"plank\"]", "", "must stack"),
        (
            "stack: true, tags: [\"plank\"], sure_for: [\"plank\"]",
            "",
            "can't be a `plank` itself",
        ),
        // Only planks are sawn of logs, and they stack.
        ("stack: true, sure_for: [\"log\"]", "", "made of `log`"),
        ("stack: true, sure_for: [\"plonk\"]", "", "plonk"),
        (
            "stack: true, sure_for: [\"plank\"]",
            "loot: [(id: \"some\", entries: [], always: [(item: \"fine\")])],",
            "no work, crop or table can give it",
        ),
    ] {
        let errors = bad(item, more).err().unwrap_or_default();
        assert_problem(&errors, 2, words);
    }
}

/// Work of one entry of a page's list is alike but for its material (ticket 0768).
#[test]
fn the_work_of_one_entry_is_alike_and_has_its_words() {
    let bad = |inputs: &str, outputs: &str, tab: &str, words: &str| {
        let head = r#"kind: Make, time: "4s", difficulty: "3", base_gain: "0.03", one_of: "saws","#;
        let birch = r#"inputs: [Item(item: "log_birch")], outputs: [(item: "plank_birch")]"#;
        format!(
            "(\n    actions: [\n(id: \"one\", skill: \"carpentry\", tab: \"saw\", {head} {birch}),\n\
             (id: \"two\", skill: \"carpentry\", tab: \"{tab}\", {head} inputs: [{inputs}], \
             outputs: [{outputs}]),\n],\n    text: {{\"action.one\": \"One\", \"action.two\": \"Two\", \
             {words}}},\n)"
        )
    };
    let oak = r#"Item(item: "log_oak")"#;
    let plank = r#"(item: "plank_oak")"#;
    let said = r#""entry.saws": "Saws", "entry.saws.pick": "Which log""#;
    with(&bad(oak, plank, "saw", said)).unwrap_or_else(|e| panic!("{e:#?}"));
    for (content, what) in [
        (bad(oak, plank, "trees", said), "another skill or tab"),
        (
            bad(r#"Tag(tag: "log")"#, plank, "saw", said),
            "must be an `Item`",
        ),
        (
            bad(oak, &format!("{plank}, {plank}"), "saw", said),
            "must make one thing",
        ),
        (
            bad(oak, plank, "saw", r#""entry.saws": "Saws""#),
            "no text `entry.saws.pick`",
        ),
    ] {
        assert_problem(&errors(&content), 4, what);
    }
}
