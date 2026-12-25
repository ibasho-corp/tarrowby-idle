---
id: "0645"
title: A field made later has what all the others were given
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0645 — A field made later has what all the others were given

## Context

A rotation given by hand to every field starts at one step in all of them (0610). A field made
afterwards was planned by the game instead, and so stood apart from the rest.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** a new field gets the rotation, or the one crop, that every field was given by hand, and is
sown with what still grows in them. The same step for an empty field that is given the rotation.

**Out (do not do):** fields that differ, or are planned by the game: a new one is planned as before; garden beds.

## Acceptance criteria

- [x] A field made while the others grow, are ripe or are empty grows the same as they at every step after.
- [x] So does it when what grows in them was sown by an older version, or before the rotation was given.
- [x] A rotation given to all from any field is sown alike in all from the next harvest on, whichever were empty.
- [x] With one field that differs, a new one is planned for the player.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/seasons.rs`: `a_new_field_joins_what_every_field_was_given`, and
  `fields_that_share_a_rotation_are_sown_alike_whatever_stood_in_them`: every mix of empty and growing fields.

## Completion notes

An empty field is sown at once and a growing one after its harvest, so the two started one step
apart for good. One function, `rotation::joins`, says the step for all three ways to share a rotation.

Beds are left out: a plant stays in its bed for good, and one planted unasked has to be dug up.
