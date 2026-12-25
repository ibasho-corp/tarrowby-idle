---
id: "0624"
title: Focus is gone, and what counted on it is tuned without it
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0624 — Focus is gone, and what counted on it is tuned without it

## Context

Focus (0396) added up to 10% aim and damage over the first minute with a foe. Nick,
after demo 17: "I think its useless and we can rm it and not replace and if any combat
stuff was balanced around it just retune w/o it".

## Nick input

None. His note is the decision.

## Scope

**In:** the rule, its bar, its texts, its tests and its lines in the design; the health of
every creature, goblin and great beast.

**Out:** anything in its place.

## Acceptance criteria

- [x] No rule, page, text or design document has it.
- [x] A fight saved with it goes on.
- [x] A fighter of each level fells about as many foes an hour as with it.
- [x] Great beasts, camps and bows keep to their tests, which are unchanged.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: `no_text_names_focus`.
- `crates/rules/tests/saves`: `a_fight_saved_with_focus_in_it_goes_on`.
- `crates/game/tests/dragons.rs`, `camps.rs`, `bows.rs`, `lessons.rs`.

## Completion notes

Each creature's health went down by what focus added on average over a kill of it, from
the level its place opens at to a little past its own: 3% for a barn rat, 26% for the
backward knight. Great beasts lost 15 to 21%.

Kills an hour of the tests' fighters, over the creatures of their place, 400 hours each:

| Fighting | With focus | Without it, old health | Now |
|---|---|---|---|
| 5 | 60.8 | 60.5 | 61.5 |
| 15 | 15.6 | 15.0 | 15.4 |
| 28 | 15.1 | 14.2 | 14.8 |
| 35 | 28.8 | 26.4 | 28.9 |
| 42 | 17.8 | 15.9 | 17.1 |
| 56 | 19.8 | 17.9 | 18.6 |
| 70 | 16.7 | 12.9 | 14.9 |
| 95 | 75.3 | 70.4 | 82.0 |

One number a creature can't match both ends of its place: it is a little slower as the
place opens and a little faster later. The fighter bot reaches Fighting 50 in 1 day 22
hours, before 1 day 21 hours.

Found on the way: with no dressing held, the chance to win counted a bag of them as next
to nothing, so the Great beasts tab hardly ever named them as a help. It does now.
