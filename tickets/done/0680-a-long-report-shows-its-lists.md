---
id: "0680"
title: A long report of a time away shows its lists
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0680 — A long report of a time away shows its lists

## Context

With what was butchered (0654) and what is in use now (0651) both in the report, a long fight had
so many lines at the top that no row of the lists under them was left in the window, or half of one. Each
worn thing without a lump to repair it had a line of its own.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** one line for all that waits for the same repair material; two rows of the lists at least, with
the lines that find no room above them after them, in the same scroll; a picture of such a report.
A bow is said to open fights only while there are arrows for it.

**Out (do not do):** other modals.

## Acceptance criteria

- [x] However much there is to say, two rows of the lists show, and every line can be read.
- [x] A bow with no arrow it may shoot is not said to open fights; it stays the tool of the hunts it is best for.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/src/skin/glyph/modal.rs`: any number of lines over any number of rows.
- `crates/game/tests/in_use.rs`: a bow with arrows, without, and with locked ones.
- `scripts/gallery.sh`: `away-full` and `away-full-end`.
