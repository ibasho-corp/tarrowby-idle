---
id: "0673"
title: Joinery is Carpentry work, on its own tab
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0673 — Joinery is Carpentry work, on its own tab

## Context

Joinery had one tab on the Carpentry page and a level of its own.

## Nick input

Decided (2026-12-25): "make joinery use carpentry skill. can keep its own tab
though."

## Scope

**In:** the skill goes. Its sixteen recipes use and train Carpentry, on the Joinery
tab, which opens at Carpentry 8 as before. An old save keeps the higher of the two
levels, once, and the hours of both.

**Out (do not do):** new furniture; Boatbuilding, which stays a skill.

## Acceptance criteria

- [x] Everything a player could make is still open to them.
- [x] An old save keeps the higher level and the hours of both.
- [x] No skill of the menu is without work, and nothing opens before what it is
      made of (`crates/game/tests/ladders.rs`).
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/ladders.rs`, `crates/rules/tests/saves/main.rs`.

## Completion notes

From level 11 up every recipe kept its number: whoever had it had Joinery that
high, and now has Carpentry that high. The chair leg, side table and barrel
staves, which opened at Joinery 1, 4 and 7 beside Carpentry 8, open at Carpentry 8,
8 and 9. A carpenter who never did joinery finds everything up to their level
open at once.

The furniture gives a little less skill than it did (a base gain of 0.06, from 0.075),
because its legs, staves and wheels now train the same skill. A test player reaches
Carpentry 50, 70 and 80 after 43, 122 and 270 hours; before it was 43, 120 and 276.

The padlock of a tab went by whether its first work waits for another skill. It now
also shows where that skill is the page's own and other tabs can raise it.

After a review: 90 comes after 552 hours for the test player, 468 before. With a base gain of
0.04, 0.05 and 0.075 it is 516, 541 and 684 hours, and 80 comes later with each (313, 313 and 360
hours, from 270), so 0.06 stays. The hours at the bench fell, from 59 to 53: the rest is
fetching what the furniture takes.
