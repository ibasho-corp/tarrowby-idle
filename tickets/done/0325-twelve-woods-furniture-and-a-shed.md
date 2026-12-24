---
id: "0325"
title: "Twelve woods, Forestry's work, furniture and a shed"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: defaults in docs/design/wood.md §8
completed: 2026-12-23
---

# 0325 — Twelve woods, Forestry's work, furniture and a shed

## Context

Woodcutting had three woods and Carpentry a crate, and Forestry and Joinery nothing.
Ticket 0309 laid the ground: projects, things at home, the list of bonuses.

## Scope

**In:** nine more woods with their planks; Forestry's work on a Woodland tab;
Carpentry's and Joinery's furniture and goods, what they give at home on their sheet
and in the bank; the shed, its parts on the workbench; the banner tells the skill of
the tab shown; icons and pictures.

**Out (do not do):** mining, ores and veins; the grove (0326); bows (0328); boats
(0329).

## Acceptance criteria

- [x] Every wood can be felled, sawn and used or sold; every input can be got.
- [x] Of each kind of furniture the best owned one helps, and its sheet says how much.
- [x] The shed is built piece by piece; a miss uses nothing; it adds its slots once.
- [x] Upgrading any of it to sell pays a fifth of making nails at most.
- [x] Woodcutting's pace is inside its targets in `balance/targets.ron`.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/wood.rs`: the shed and a chair by the pointer.
- `crates/game/tests/upgrade.rs`: the dearest thing each trade can make at each level.
