---
id: "0756"
title: "What a full bank has no room for waits in a hold: the screens"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0755"]
nick_input: done
completed: 2026-12-30
---

# 0756 — What a full bank has no room for waits in a hold: the screens

## Context

The rules put what a full bank has no room for in a hold (ticket 0755). The player is told of it by a notice, and
has no page yet to take it from.

## Nick input

Decided: `docs/design/economy.md` §3, *The hold*.

## Scope

- The bank's page shows the hold while there is something in it: each kind with its picture, amount, quality and worth
  (`rules::hold::worth`), with **Take**, **Take All**, **Throw Away** and Throw All Away. Take is off with its reason
  where the kind has no room (`rules::hold::fits`).
- A way from there to the shop's bank slots.
- The away report shows what went to the hold and what was thrown away, and leads to the hold.
- The notices lead to the hold. A pile thrown away is told of at once, what goes a few at a time every five minutes
  with all that went since. A time away too short for a report tells of the hold in the log and by notices.
- What is thrown away is what the question showed; what comes while it is open stays.
- What the Almanac and the guide say of a full bank speaks of the hold.
- `FarmEvent::NoRoom`, `VeinEvent::NoRoom` and their words stay: ore, trees, crops and animals' goods wait where they
  are while the hold is full too (ticket 0755).

## Out of scope

Any change of the hold's rules.

## Acceptance criteria

- [x] Each button does what it says, by mouse alone, in a full bank and in one with room.
- [x] The away report counts what went to the hold and what was thrown away.
- [x] Scenarios in `play.ron`: a full bank, a taken kind, a kind thrown away.
- [x] A text says that something has no room only where it waits: in its vein, on its plot, in the grove or the pen.
