---
id: "0240"
title: "What was started is kept"
type: bug
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0240 — What was started is kept

## Context

An audit of the rules on 2026-12-22 found work that was lost or gained by
changing it half way: a creature picked again came back fresh, Rested switched
in the middle of an attempt counted for all of it, and a dish cooked to learn it
left the character idle for a whole time away.

## Nick input

None.

## Scope

**In:** `rules::combat`, `buffs`, `kitchen`, `work`, `away`, and the renames of
`save::dto`.

**Out (do not do):** the pace of skills and what things sell for.

## Acceptance criteria

- [x] Picking the creature that stands goes on with the same fight, and no way out of a fight brings the next one sooner.
- [x] A dish cooked to learn it goes back to the work before it, also while away.
- [x] A failed make uses up half of each input, rounded down.
- [x] The away report names a fight, single things made, and when food ran out.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- `World::next_foe` and `Buffs::kept` are new and left out of a save that does
  not use them.
