---
id: "0623"
title: What the review of lessons, great beasts and sounds found
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0623 — What the review of lessons, great beasts and sounds found

## Context

A review of tickets 0620 to 0622 looked for ways round their rules and for places they
had missed.

## Nick input

None.

## Scope

**In:** the ways round, mended in the shared rules.

**Out (do not do):** focus, and new content for Stone cutting, which has nothing new
between 65 and 83.

## Acceptance criteria

- [x] Leaving a great beast that stands costs the round. Stepping back by hand just
  before the retreat line gave as many rounds as one liked.
- [x] A vein found while mining teaches Prospecting by the ore's level. It taught a
  master as much as a search at even odds.
- [x] The skill of a tool gets its share of a lesson by its own level, as a parent does,
  and the time told to the next level of either counts it.
- [x] Nothing teaches without saying how hard it is: `Lesson` has no default and no
  value without a level.
- [x] The chance to win counts a tamed beast beside the character, and so does the time
  to beat.
- [x] What would help goes by how far a thing is below the character's level. A shield is
  not advised to who holds a weapon in both hands.
- [x] A tree felled in the grove is not heard over a fight. Every event says where it is
  heard, or the game doesn't build.
- [x] The words with a foe say the level it teaches well up to.
- [x] All gates in the `run-gates` skill pass.

## Tests required

`leaving_a_great_beast_that_stands_costs_the_round`,
`a_find_far_below_the_skill_teaches_little`,
`the_shares_of_a_lesson_go_by_the_level_of_who_gets_them`,
`the_odds_count_the_beast_beside_the_character`, and more in
`what_would_help_is_told_and_helps`, `each_place_keeps_its_own_sounds` and
`old_work_teaches_a_good_hand_little`, which goes over every old piece of work now and
not only the easiest.

## Completion notes

A great beast that can't be won against no longer has a line for the time it would take:
the chance says it.
