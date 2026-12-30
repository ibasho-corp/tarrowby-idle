---
id: "0751"
title: "The bank's pictures stay in place when Show changes"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0751 — The bank's pictures stay in place when Show changes

## Context

Show turns the names under the pictures of the bank and of the pantry into qualities (ticket 0738). The pictures moved
six pixels down with it, which drew the eye from what was looked for.

## Nick input

`None.`

## Scope

- A picture has one place on its tray and one size, three times the art's own, whatever is written under it: the higher
  place it had over a name.
- `docs/design/ui.md`, *Show*, says so.

## Out of scope

Other grids, and the size of the trays.

## Acceptance criteria

- [x] The pictures drawn are at the same places in both views, in the bank and in the pantry
      (`crates/game/tests/it/bank.rs`).
- [x] A scenario in `play.ron` turns Show and back.
