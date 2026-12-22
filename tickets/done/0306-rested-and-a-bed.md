---
id: "0306"
title: Rested, a bed to earn it, and what Fat is for
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0306 — Rested, a bed to earn it, and what Fat is for

## Context

Cooking (0305) let Fat make a meal last longer, a stand-in for what the design
gives it. Nick: "not rly ok for now bc that makes no sense so just implement
those things as a quick followup".

## Nick input

None: `docs/design/actions-and-time.md`, *Beyond the cap: Rested*. Its numbers
are ticket 0002's defaults, which only data holds.

## Scope

**In:** Rested: earned past the away cap by who owns a bed, double gain for
every skill and characteristic, drained by work, kept for later by a click; the
bed; Fat makes it drain slower, and no longer lengthens a meal.

**Out (do not do):** favor, which needs the Shrine (a deity, prayer, something
to spend it on): its own tickets.

## Acceptance criteria

- [x] Time past the cap gives a minute for ten with the best bed, 5 hours at
  most, none without a bed; the time away itself doesn't spend it.
- [x] It doubles skill gained and changes nothing else.
- [x] It drains only at work, and not while it is kept.
- [x] Any split of the time gives the same world; a save from before loads and
  hashes the same.
- [x] The GDD says how a bed is made.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/rested.rs`.

## Completion notes

Rested is kept in ten-thousandths of a step, so a slower drain stays exact.
