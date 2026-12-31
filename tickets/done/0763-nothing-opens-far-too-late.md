---
id: "0763"
title: Nothing opens far too late
type: test
milestone: M4 Release
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0763 — Nothing opens far too late

## Context

Ticket 0747 made it a rule that nothing opens before its parts. Moving levels
up for it raised the other question: does anything open far too late now? Nobody
should have to look for that by hand.

## What was done

- `content/opens.rs` says how long after the last of its parts each made thing
  opens (`waits`), over whole chains, and at which levels each skill has something
  new of its own (`ladders`).
- `tests/ladders.rs` allows 50 levels for the first (a secret dish 75), and 12 for
  the second. About 99 of 100 things, and all but eight skills, keep within that.
- What doesn't is on a short list, each with a reason. The test fails on a new one,
  and on one that no longer needs its place there.
- No level was moved.

## Acceptance criteria

- [x] A thing that opens far too late fails a test that names it, with both levels.
- [x] So does a skill with a long stretch of nothing new.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
