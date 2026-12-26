---
id: "0668"
title: A tool is picked where it is used, and its metal is told of
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0667"]
nick_input: none
completed: 2026-12-25
---

# 0668 — A tool is picked where it is used, and its metal is told of

## Context

The table and the rules are in `docs/design/smithing.md` §2 and `docs/design/quality.md` §4. The rules are built
(0663, 0664). A page's head shows the tool in use; a click only leads to it. What its metal gives is said nowhere.

## Nick input

None.

## Scope

**In:** a click on the tool at a page's head opens the chooser of 0667 for this work or all work; one line for what a metal
gives ("5% faster"), built from its data, on the bank's sheet, recipes, the Upgrade tab, the head and the notice;
"No bonus for this work" by `gear::helps`; "Use this" on the bank's sheet. (The names of the kinds, `tool.<kind>`, came with 0665.)

**Out (do not do):** changing what a metal gives.

## Acceptance criteria

- [x] Every place that shows a tool of a metal that gives something says what.
- [x] With no tool owned the click leads to where one is had, as now.
- [x] The hint of a tool in use counts what its metal gives.
- [x] The GDD part this changes is updated (`05-screen-progression-and-scope.md`).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- A walk over every view with a tool in it finds the line.

## Completion notes

A click at a page's head opens the window only where there is something to pick: two items of the kind held, or a pick made.
Otherwise it leads where it led. A metal that does nothing for any work of its kind says "no bonus for its work".

Added here: Smithing's Tools tab (138 recipes) lists one metal at a time, with a menu of metals (`pages/bench_list.rs`).

Tests: `every_place_that_shows_a_tool_says_what_its_metal_gives` and the hints' in `crates/game/tests/tool_pick.rs`; the menu's in
`crates/game/tests/it/bench.rs`.
