---
id: "0765"
title: "A material that makes a thing Rare for certain: the rule"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-31
---

# 0765 — A material that makes a thing Rare for certain: the rule

## Context

Rare gear is to come from chosen work too: a trail followed, a pure seam found, an old tree tended. What each
brings makes one chosen thing Rare for certain. This ticket has only the rule in `crates/rules`
(`rarity/sure.rs`); an ordinary rare material (`docs/design/quality.md` §7) works as before.

## Nick input

Decided: such materials exist, and what is made of one is always Rare or better. The numbers are ours, to tune.

**Open:** whether a single Rare part (a head, a ring) always makes its finished thing Rare. Until that is answered a
fitted part passes its rarity on at the odds it has now, so a Rare head can still be lost on its shaft.

## Scope

- An item's `sure_for: ["lump", "links"]` names the tags it stands for: one unit takes the place of one ordinary unit
  of an input that takes such a tag, or that names an item which has it. An input's least quality holds for it too.
- What comes out is Rare, a Masterwork 1 in 32, a Fabled 1 in 400, whatever the difficulty: `sure_masterwork` and
  `sure_fabled` in `content/tuning/rarity.ron`. Other rare units in the same job add their own chance of better.
- At most one a job, and only in a `Make` that brings exactly one single thing each time. Refused for stacks,
  projects, loads, upgrades and butchering. A miss keeps it.
- It goes in only when picked, teaches and betters the quality as any Rare unit, and always lies in the bank as a
  Rare unit: `hold::bring_in` and `World::grant` see to that.
- The content's check: it stacks, has none of the tags it stands for, a recipe for a single thing takes each of them,
  no recipe names it, and no output, crop or loot table gives it.

## Out of scope

Real items, how each is found, the pages, texts and Almanac, the balance, and `quality.md` and the GDD, which change
with the items.

## Acceptance criteria

- [x] 3,000 jobs, easy and hard, all give Rare or better at the same odds, and a miss keeps the unit
      (`crates/rules/tests/rarity_pass.rs`).
- [x] A second unit, a stack, a project, a load, an upgrade and butchering are refused; it is never taken by itself.
- [x] A job with rare material gives for each seed what it gave before
      (`what_a_seed_gave_before_there_was_sure_material_it_gives_still`, its results taken from the old code).
- [x] A save in the middle of such a job goes on the same. The save format is unchanged, and older saves load.
- [x] A wrong `sure_for` is a content error (`crates/rules/tests/content.rs`).
