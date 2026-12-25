---
id: "0332"
title: Goblin camps
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0331"]
nick_input: none
completed: 2026-12-23
---

# 0332 — Goblin camps

## Context

With the bounties gone, a fighter has nothing to come upon and little to earn.
Nick wants fighting to have more of the source game's variety. Goblin camps are
found now and then while hunting: a set of defenders, a chief, and chests.

## Nick input

`None.` He asked for camps found now and then, from small to strong, with better
loot in the stronger ones (2026-12-23).

## Scope

**In:** finding, clearing, giving up and leaving a camp; three strengths in all six
places; fighters, throwers and chiefs; chests with goods the game has; the Camps tab;
the away report.

**Out (do not do):** the other roles, and what only camps give (0312). The pictures,
portraits and icons of goblins and chests (the art of 0312 and 0334).

## Acceptance criteria

- [x] A camp is found by time spent fighting, never by kills: the first after 1 to 2
  hours, later ones after 3 to 7.
- [x] The character goes in by itself if the chief is not too much for it, asked again
  before each foe, and never leaves a great beast for it.
- [x] Defenders that fell stay fallen through rests, a death, other work and a save.
- [x] Three defeats in a row or six in all give the camp up, and the hunt is as it was.
- [x] The next camp found takes the place of one that waits.
- [x] Clear, from other work, goes back to that work; nothing ends idle unsaid.
- [x] Chests take no slot; a full bank refuses to open one and loses nothing.
- [x] The same world live, away, and split anywhere, and after a reload.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/camps.rs` (the above, with a property test), `going_on` (camps among
  all other work).
- Game: `tests/camps.rs` (a fighter of each level against each strength, what a chest
  is worth), `tests/it/camps.rs` (the screens and the news), `it/going_on.rs`.
- A scenario in `play.ron`.

## Notes

- The luck of camp number n is the stream `camp.<n>`, so it touches no other luck.
- A fight in a camp the player asked for is an errand (`work::is_errand`), as a dish
  or a round of the farm is: what waited goes on after it.
