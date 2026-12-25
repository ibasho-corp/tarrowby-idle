---
id: "0629"
title: What the pages still got wrong once the farm, the links, the fights and the yard were one game
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0629 — What the pages still got wrong once the farm, the links, the fights and the yard were one game

## Context

Tickets 0610 to 0628 were built side by side. Their checks run over the joined game,
and a play of a player's own save, found:

- On a pen's sheet what widening takes lay over its buttons.
- On a field's sheet the harvest lay under what is sown next, in a field with a
  rotation, a crop and no seed. No picture of the gallery had such a field.
- "Would help" on the Great beasts tab led nowhere.
- With no dressing held, dressings were hardly ever named there.

## Nick input

None.

## Scope

**In:** these four, and a check that would have found the second.

**Out:** nothing.

## Acceptance criteria

- [x] What widening a pen takes is a line each (`Kit::need_row`), a link as all needs are.
- [x] A field's steps are marked where seed lacks, and each says how much. Where the
  whole list has no room the sheet says the sum.
- [x] What would help is a link: gear to the best of its kind that can be made now, a meal
  to a dish, dressings to where they are made.
- [x] Every page is looked at with an empty bank too.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/fits.rs`: `what_lacks_is_said_within_its_box_on_every_page`; the gallery's
  `farming-short` and `farming-short-ripe`, which failed before the change.
- `tests/links.rs`: `what_would_help_against_a_great_beast_leads_to_where_it_is_had`.

## Completion notes

The need widget has one more look, a single line, for a sheet with little room. The
time between two dressings was one step for who held none, so a bag of them counted as
nothing (`medicine::dressings`).
