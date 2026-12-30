---
id: "0710"
title: "Bowls, jars, jugs and crucibles never break"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0690", "0691", "0700"]
nick_input: none
completed: 2026-12-25
---

# 0710 — Bowls, jars, jugs and crucibles never break

## Context

Tickets 0690 and 0691 made work better with a bowl, a jar, a jug or a crucible, which broke about 1 time in 33. Nick
decided on 2026-12-25, after playing demo 19, that they don't break: they are optional in a recipe already, and
players would dislike it.

## Nick input

None: his decision above settles it.

## Scope

**In:**
- Work uses the best ware held and keeps it, always. The breaking goes whole: the tuning, `Event::WareBroke`, its draw,
  the notice of the last one, the count in the report of a time away and its saved field, and every text that spoke of it.
- What was there only because of the breaking is decided anew (below).

**Out (do not do):** what a plain ware adds, which recipes take one, and new uses for clay.

## Acceptance criteria

- [x] No ware is ever used up: live, away, in a load, whether the try works or not.
- [x] No text speaks of breaking, of Lock as a way to keep one, or of how many are left.
- [x] A save from before loads whole.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [x] All gates in the `run-gates` skill pass.

## Completion notes

**Decided anew:**
- *A load*: one jar does for all its units, as it did for each in turn. The sheet says what the jar adds.
- *Lock*: a locked ware is used too. Lock only keeps it from being sold.
- *Rare ones*: used like any other. One adds what its quality says and 3, 6 or 10 more, a rare tool's own numbers
  (`gives::tool`). In play none can come yet: the kiln gives no rare things and takes no rare raw ones.
- *How many are held*: gone from the recipe and the load. They say what the ware adds.
- *The notice of the first use* stays. It says that work now uses it and that it is never used up.
- *The best one is what counts now*, so a ware's stack knows its best unit as a plate's does (0702): one more, poorer,
  takes nothing away. "Sell lower" leaves it, the bank's sheet says its quality, and a sale that takes it asks first.

**Is a better one worth making?** Yes. At skill 60 a soup, a salve and steel each bring a little more an hour with any
ware than with none, and more again the better the ware is. Steel gains the least, since prices are whole coppers.

**Bands.** `--example worth` counts no share of a broken ware now, and marks a line that is over its band only with one
of quality 100. Three are, all first dishes that sell for little: bone broth, warm milk and milk pudding. Their prices
are left as they are.

**What Pottery is worked for after the first of each:** better ones as the skill grows, bricks, glazed tiles, glaze and
firebricks for building, plates, teapots and vases for home, and goods to sell. Nothing was added for it.

**Tests that spoke of breaking:** `the_last_one_breaks_and_work_goes_on`, `as_many_break_as_the_plan_says`,
`the_report_of_a_time_away_counts_what_broke` and `the_last_one_is_told_of_and_the_report_counts_them` tested only what is
gone. `none_is_ever_used_up` stands in their place: 100,000 tries and over a hundred loads. The tests that locked and
rare ones are left now say that they are used, and the load's that one jar does for eight. The test that a draw is made
for each ware says that none is. `a_world_without_a_ware_is_as_it_always_was` leaves out which stacks know their best
unit, which the content says, not the world.
