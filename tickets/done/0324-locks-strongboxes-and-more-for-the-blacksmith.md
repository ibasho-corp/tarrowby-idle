---
id: "0324"
title: Locks, strongboxes and more for the blacksmith
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0320"]
nick_input: none
completed: 2026-12-23
---

# 0324 — Locks, strongboxes and more for the blacksmith

## Context

Locksmithing had no work, and Blacksmithing opened nothing past level 14.

## Nick input

None. What was assumed is listed for him in `docs/design/smithing.md` §9.

## Scope

**In:**
- twenty-one lock parts, locks and boxes; five boxes add 3 to 18 bank slots
- eight more things for the blacksmith, four of which help at home while owned

**Out (do not do):**
- Lock picks and locked chests.

## Acceptance criteria

- [x] Only the best box counts, and selling it drops nothing.
- [x] The GDD parts this changes are updated.
- [x] All gates in the `run-gates` skill pass.
