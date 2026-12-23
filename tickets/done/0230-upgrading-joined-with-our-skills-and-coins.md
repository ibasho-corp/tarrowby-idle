---
id: "0230"
title: Upgrading joined with our skills and coins
type: chore
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0220", "0221", "0226"]
nick_input: none
completed: 2026-12-22
---

# 0230 — Upgrading joined with our skills and coins

## Context

Tickets 0220 and 0221 (upgrading and repairing) were built beside 0222 to 0226
(the skill list, the numbers, the coins, Rested). This joins them, here and in
the private repository.

## Nick input

None.

## Scope

**In:** the merge and what it hid.

**Out (do not do):** tuning (0603).

## Acceptance criteria

- [x] Content, tests and documents have both: upgrading and repairing, and the
      85 skills, weights and coins.
- [x] Every price is worth the same in base units as on both sides before.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- None new: both sides' tests, on the joined content.

## Completion notes

- Repairing is a started skill with no parent. A crude file weighs 400 g, as an
  iron one is 300 g now.
- `lard` and `nut_oil` count as fat or oil in the cookbook's table too, so its
  script keeps the tag.
- The Tools page names 3 skills not started and has room for 2 of them.
- The casual bot's longest wait in the week, over 1,000 tries (p10 / p50 / p90):
  31m26s / 40m20s / 1h15m with 0224 alone, 32m00s / 41m49s / 2h07m with 0226, 31m30s / 41m40s / 1h22m here. The target holds; the
  slowest tenth is for 0603 to look at.
