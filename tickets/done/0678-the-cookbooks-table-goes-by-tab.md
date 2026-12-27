---
id: "0678"
title: The cookbook's table and its checks go by tab
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0678 — The cookbook's table and its checks go by tab

## Context

The table the cookbook is written from named a skill for each recipe, and what an hour of
work makes was said in the skill's word (Cooked, Brewed, Milled).

## Nick input

None.

## Scope

**In:** the table, its writer and its check name the tab. A skill whose tabs do different
things can have a word for each (`made.cooking.mill`).

**Out (do not do):** the prices set by hand since the table was last written.

## Acceptance criteria

- [x] The mill still says Milled, and the drinks Brewed.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/src/pages/mod.rs`.

## Completion notes

Some prices and texts of the cookbook were changed by hand since, so the writer was not run:
its output would undo them.
