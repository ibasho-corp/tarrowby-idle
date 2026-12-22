---
id: "0302"
title: Item descriptions in a plain voice
type: content
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0302 — Item descriptions in a plain voice

## Context

Nick, after playing the first build: "for some of the item descriptions they
are obviously AI written". They leaned on one trick, an object with feelings
("waiting for a shaft", "swung in anger, it bites").

## Nick input

None to merge. He judges the voice in the next build.

## Scope

**In:** every item description of the slice (29), and the voice's rules in
`docs/design/naming.md`.

**Out (do not do):** the private content packs' descriptions, about 1,000 in
the same voice as before: they follow once Nick likes this one.

## Acceptance criteria

- [x] Each description says what the item is for, and is true in the slice.
- [x] The GDD needs no change: no game system changes.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The existing content and page tests.

## Completion notes

Written by hand against the recipes, tools, loot and improve steps. Tickets
0410 and 0411 filed from the same playtest.
