---
id: "0333"
title: Great beasts turn up
type: feature
milestone: M2 systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0331"]
nick_input: none
completed: 2026-12-23
---

# 0333 — Great beasts turn up

## Context

A great beast opened after 100 to 300 kills in its place and was back 20 hours after
it fell: a kill count, and a chore. Now they come by themselves, one at a time
(`docs/design/combat.md` §10).

## Nick input

None asked. Kill counts for pay are gone by his ruling, and a great beast waits for
the player to start the fight.

## Scope

**In:** the clock of great beasts, which one comes, how long it stays; the Great
beasts tab with the one that is here; the toast, the log, the mark on the menu and on the
path; the away report's line; prizes three times what they were; no gain from
leaving a fight early.

**Out (do not do):** dragons (0334), blood and the wishbone (0395).

## Acceptance criteria

- [x] One great beast at a time turns up, stays 72 hours of game time, and never
  goes while it is fought or within 12 hours of its last bout.
- [x] Who looks in every 12 hours misses none, and never meets the same one twice
  in a row.
- [x] The same world finds the same ones live, away, cut anywhere and loaded again.
- [x] Wins, trophies and bonuses of an older save stay, and a fight under way goes on.
- [x] Leaving a fight never does a great beast more harm a blow than staying, with a
  quick weapon, with a bow, live and away.
- [x] Work that goes on or says why not holds with a great beast in it.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- The wear by hand was real: with a weapon quicker than the beast, blows before its
  first one were free. Now a great beast keeps the wounds it had when it last struck.
- `combat::pace::to_beat` tells how long one takes as the character is. The tab shows
  it, the threat word and the bots go by it. A great beast was "Deadly" to everyone
  before, as the word counted one bout.
- Its word in a list of a place is "Great beast" in place of a share, and only while it
  is here.
- GDD: part 03 updated.

### For the next playtest

- Whether one great beast every two days or so is too many, too few or right.
- Whether three days is long enough to get ready for one.
