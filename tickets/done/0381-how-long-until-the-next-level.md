---
id: "0381"
title: How long until the next level
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0380"]
nick_input: none
completed: 2026-12-23
---

# 0381 — How long until the next level

## Context

Nick, after demo 14: "I want it to say how long until next lv somewhere".

## Nick input

None. Default he may change: it stands over the bar of the page's skill while
work there teaches it, and in the hint of a card and of a recipe's Start.

## Scope

**In:** the time to the next whole level at the work under way, also for the
parent of the skill it trains, a tool's skill and an upgrade; the same for a
card or a recipe not started yet.

**Out (do not do):** a time for fights and for loads that burn: neither has a
skill an hour yet.

## Acceptance criteria

- [x] The time said is near the time it then takes: within 8% in the test's
  three cases (`tests/formulas.rs`), at most 15% too short in a sample of the
  game's own work.
- [x] It says nothing where the work teaches the skill nothing, while a thing
  is only brought back to its best, and at 100.
- [x] All gates in the `run-gates` skill pass.
