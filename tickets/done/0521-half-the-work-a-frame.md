---
id: "0521"
title: Half the work a frame, and less behind other windows
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0521 — Half the work a frame, and less behind other windows

## Context

An audit timed the frames, the days away and the builds. The page was built
twice a frame, the pantry made all of its 871 slots to show 48, and the game
ran as fast behind other windows as in front.

## Nick input

None.

## Scope

**In:** what the shell and the pages work out in a frame; the frames a second
without the focus; `examples/speed.rs`.

**Out:** the engine's part of it (0524, 0525); CI (0604).

## Acceptance criteria

- [x] A frame in which the player does nothing builds the view once, and the hint still follows the pointer in the same frame.
- [x] The bank and the pantry work out only the slots in sight; what is picked is sold from its sheet when scrolled away.
- [x] Without the focus the game shows 30 frames a second at most, and the player's own cap comes back with it.
- [x] Every page of `examples/speed.rs` is under its limit.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- `Shell::update` builds the view again only after the player did something.
- `pages/standing.rs`: the search, *Can make* and Discover keep their answers
  until what the player has or can do changes.
- The speed check refuses a "day fighting" that mostly stands still, and times
  the longest absence that counts.
- 30 frames and not 15: the game may be left open in sight on a second screen,
  and its bars should move evenly.

GDD: no system change.

### For the next playtest

Nothing for the playtest: the game looks and plays as it did.
