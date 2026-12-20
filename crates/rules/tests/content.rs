//! The content's loader and checks (ticket 0203): the tiny fixture builds
//! clean, dense ids are stable, and each kind of bad file is reported with
//! its file and line, all at once.

use rules::content::fixtures::{TINY, tiny};
use rules::content::kinds::page::PageLayout;
use rules::content::{BuildOptions, Content, ContentError, ContentFile, RenameKind};
use rules::mods::Op;
use rules::{Coins, Mult, Pts, SkillId};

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
    assert_eq!(c.skills.len(), 2);
    assert_eq!(c.chars.len(), 2);
    assert!(c.warnings.is_empty(), "{:#?}", c.warnings);
    assert_eq!(c.tuning.core.offline_cap, 12 * 3_600);
    assert_eq!(c.tuning.start.coins, Coins(5_000));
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
        (Pts(19_500_000), Pts::points(20))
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
    assert_eq!(c.tuning.core.sweet_spot, (77, Pts::points(23)));
    assert_eq!(c.text["skill.carpentry"], "Carpentry");
}

#[test]
fn dense_ids_follow_sorted_string_ids() {
    let c = tiny();
    assert_eq!(c.skills.names.get("carpentry"), Some(SkillId(0)));
    assert_eq!(c.skills.names.get("woodcutting"), Some(SkillId(1)));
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
    assert_eq!(again.skills.names.get("zzz"), Some(SkillId(2)));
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
    let bad = "(\n  tuning: [\n    Start((coins: \"1c\")),\n  ],\n)";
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
    let bad = "(\n  deny: [\"Grimvale\"],\n  groups: [\n    (id: \"grimvale_lore\", sort: 2, icon: \"x\"),\n  ],\n  text: {\n    \"group.grimvale_lore\": \"Lore\",\n    \"tip.x\": \"Welcome to Placeholder Quest\",\n  },\n)";
    let options = BuildOptions {
        forbidden: vec!["Placeholder Quest".into()],
        ..BuildOptions::default()
    };
    let errors = with_options(bad, &options).expect_err("denied names");
    assert_problem(&errors, 4, "denied name `Grimvale`");
    assert_problem(&errors, 7, "denied name `Grimvale`");
    assert_problem(&errors, 8, "denied name `Placeholder Quest`");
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
