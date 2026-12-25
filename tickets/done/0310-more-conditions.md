---
id: "0310"
title: More conditions
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0310 — More conditions

## Context

`docs/design/naming.md` has seven conditions a foe may come in. Hardy, Sickly and
Alpha were built with tickets 0301 and 0330.

## Nick input

`None.`

## Scope

**In:** Young, Old, Wary and Frenzied for every creature of a place; a foe's
condition may change how quick it swings; the pointer over the word tells what a
condition changes.

**Out (do not do):** conditions for great beasts and a camp's defenders.

## Acceptance criteria

- [x] A condition's `SwingSpeed` counts from the first swing on, live and away.
- [x] The average foe is as strong as with the first three, within 3%.
- [x] An alpha is still about one foe in 95.
- [x] What a condition changes is told by its own numbers.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/conditions.rs`; a quicker foe in half the cases of `props/fight.rs`.
- Game: `tests/conditions.rs` (the sums), `tests/it/combat.rs` (the words).

## Completion notes

- Every weight is ten times what it was, the plain one too (600), so that an
  alpha can weigh 14.
- A plain foe's weight is a public file and the conditions' are private ones: both
  change in the pull request of ticket 0333, with the creatures. A test holds them
  to one measure.
- Young weighs 110 and Old 120: with 140 and 100, as first planned, the foes of
  the last places were 5% weaker.
