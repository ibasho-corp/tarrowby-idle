---
id: "0380"
title: Choose which quality of material a craft uses
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-23
---

# 0380 — Choose which quality of material a craft uses

## Context

Nick, after demo 14: "there should be a way to select if u wanna use ur low ql
mats or high ql mats, sometimes u wanna train using a certain ql too". A stack
kept one average, so there was nothing to choose.

## Nick input

None. Defaults he may change: the best goes first until told otherwise; a
partial sale takes the worst first; the choice is kept per craft.

## Scope

**In:** units kept by quality band inside one slot; the choice per craft on
the workbench and the Upgrade tab; the same for loads and buildings; the
bands in the bank, each sold alone; saves.

**Out (do not do):** a stack of its own per quality; the stations' pages,
which show the same button once they are there (`pages/picks.rs`).

## Acceptance criteria

- [x] The plan, the live work, the time away, a load and an upgrade's forecast
  use the units picked (`tests/quality.rs`, `tests/ground.rs`,
  `tests/upgrade.rs`).
- [x] With one band only the work stops when it runs out and says so.
- [x] A save from before loads with each stack in the band of its average, and
  hashes as it did.
- [x] Averages stay exact whatever is put in and taken (`props/bounds.rs`).
- [x] All gates in the `run-gates` skill pass.
