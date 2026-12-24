---
id: "0234"
title: "Using rare material"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0233"]
nick_input: none
completed: 2026-12-23
---

# 0234 — Using rare material

## Context

Rare logs, lumps and heads need a use besides a sale, chosen by the player and never
by accident.

## Nick input

None. The agent's defaults, his to change, are the questions at the end of
`docs/design/quality.md` §7.

## Scope

**In:** `RareCmd::Use`; the odds; a try that fails keeps the rare units; the lesson and the
quality; the work it took the place of goes on.

**Out (do not do):** rare material in upgrades and projects.

## Acceptance criteria

- [x] The odds follow the rare share of the units, by the table in the design.
- [x] A failure keeps every rare unit; the first success uses them.
- [x] Running out says so, and they stay.
- [x] A lesson is worth its time and stops at 10 levels.
- [x] Over random commands rare things grow in number only by a lucky moment.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/rules/tests/rarity_pass.rs`.

## Completion notes

The draw is from `rng.rarity`. A lucky moment on the same job gives the higher tier of
the two, never two rare things.
