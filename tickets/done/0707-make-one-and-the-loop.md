---
id: "0707"
title: "Make 1, and Start as a loop"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: "2026-12-25, after demo 19"
completed: 2026-12-25
---

# 0707 — Make 1, and Start as a loop

## Context

Nick, after demo 19: some recipes need a button Make 1 beside Start, on every page. A tool, for example, is made once and then upgraded. Both should be offered, and Start should show more clearly that it is a loop.

## Scope

**In:**
- Make 1 and Start on every recipe, one view and one widget.
- Make 1 makes one success, then the character goes back to the work before, or stops. The same as the "Make one" of rare material.
- Start has the sign of a loop.

**Out (do not do):**
- Work that gathers, loads (Load 1 and Load all), buildings and roads: see `docs/design/ui.md`.

## Acceptance criteria

- [x] Both buttons on every recipe; what runs turns into Stop.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.
