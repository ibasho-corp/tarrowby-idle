---
id: "0764"
title: What is said of the end of work is true for every kind of work
type: test
milestone: M4 Release
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0764 — What is said of the end of work is true for every kind of work

## Context

Pages say when work ends ("Runs out in 2h 14m") and what comes then ("Then back
to: Nettles"). Tests held that against real play for crafts, dishes and loads, but
not for upgrades, stations, bait, or a full bank.

## What was done

- An upgrade's forecast counts the skill it teaches on the way. To the limit it
  used to say about twice the time it took, and for the best grades that it would
  stop at the limit when it reached its goal.
- That forecast plans at most 70 passes, one for each stretch in which little
  changes, where it planned up to 1,600: within 2% of all of them played one by one.
  The page keeps it until something it rests on changes. Tests count both.
- With a full bank, making single things (tools, clothes, packs) said no end at all.
  It does now: single things take no slot.
- `tests/ends.rs` plays every way of upgrading there is, stations too, against what
  the page and the bar say, live and away; bait in every water; all gathering with
  a full bank and a full hold, which never ends it and is never said to; and what
  comes after other work, for each gathering there is.
- The test of what the grades of a station cost still measures one skill, not one
  that grows, so it reckons pass by pass.

## Acceptance criteria

- [x] For each of these the time told is the time played, within a few percent.
- [x] "Then back to" names what really comes, live and away.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
