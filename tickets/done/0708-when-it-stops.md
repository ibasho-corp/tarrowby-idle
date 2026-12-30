---
id: "0708"
title: "How long until the work stops, and why"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0707"]
nick_input: "2026-12-25, after demo 19"
completed: 2026-12-25
---

# 0708 — How long until the work stops, and why

## Context

Nick, after demo 19: the page should say how long until the materials run out or the work stops, for example with iron nails.

## Scope

**In:**
- One function in the rules, `work::ends`, for all work that uses something up or fills the bank.
- The sheet, the bar at the top of the window and the away report say it.
- A test over the whole content beside the same work really done.

## Acceptance criteria

- [x] The first thing that ends the work is named, with the time and about how many more.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.
