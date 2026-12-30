---
id: "0709"
title: "The free tools are of stone, and slower"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: "2026-12-25, after demo 19"
completed: 2026-12-25
---

# 0709 — The free tools are of stone, and slower

## Context

Nick, after demo 19: he asked whether the basic tools should say they are iron, or are something else with a limit to upgrading. Told that they are stone ones that stay at quality 5, he decided that they are named as stone and have a drawback, so that players want to upgrade to iron.

## Scope

**In:**
- Names by what they are of. Ids stay.
- Work 10% slower with them, as an effect of their material; the sword swings 10% slower, the shield blocks 10% less.
- Any other tool is used before them, unless the player picked one.
- Their sheets say they can't go past their best and lead to the recipe of a better one.

## Acceptance criteria

- [x] Each point above, with a test.
- [x] The first half hour measured before and after.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.
