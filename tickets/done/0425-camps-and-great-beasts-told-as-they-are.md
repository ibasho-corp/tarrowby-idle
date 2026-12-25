---
id: "0425"
title: Camps are gone into at good odds, and great beasts and camps are told as they are
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0425 — Camps are gone into at good odds, and great beasts and camps are told as they are

## Context

Two reviews of camps (0332, 0312), great beasts (0333, 0334), draughts (0395) and
focus (0396) played them for weeks of game time. The rules held; one number sent a
growing fighter into camps at its worst odds, and much of the news was cut off, wrong
or as quiet as a level gained.

## Nick input

`None.` His rules hold: a rare thing is an event, nothing ends without a word.

## Scope

**In:**
- When a camp is gone into by itself, and tried again.
- Bows at Fighting 5 and 70.
- Every wrong, cut or missing word the reviews found, and the news of a great
  beast beaten and of what only camps give.

**Out (do not do):**
- New rules, new things to find.

## Acceptance criteria

- [x] At the first level at which a fighter goes into a camp by itself it clears
  nearly every one, in all six places and three strengths.
- [x] A camp that beat it is tried again by itself once it is clearly stronger; one
  the player left is not.
- [x] The time to beat a great beast counts the dressings held.
- [x] A great beast beaten has a box of its own, and leads what a time away found.
- [x] The away report tells of a great beast that moved on and of a camp that was too
  strong and is gone, and no line of it is cut.
- [x] What a brew takes is told as taken; armor tells every kind of blow it stops.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit and integration: `crates/rules/tests/camps.rs`, `crates/game/tests/{camps,dragons,bows}.rs`,
  `tests/it/{great,camps,bank,news,names}.rs`.

## Completion notes

- **Camps:** gone into at 66% of the retreat line, not 80%; again at 50% and three
  quarters of what it was (`hunt::camps::dares`).
- **Bows:** the hedge bow, the yew bow and the lantern bow hit a little harder. The test
  tries a light and a two-handed weapon too.
- **Told:** toasts of camps have a line each for the place and what follows, and lead to
  the Camps tab. The Camps tab says from which level camps come, and why the
  character is out of one.
- **Two texts had one key** (`refused.not_sold`): a test looks for that now.
- **Fields nobody has touched** no longer ask for seed in the away report.
- **The graphics budget** (0535) has the new pages; a fight may upload twice what other
  pages do, as focus and the blows change there all the time.
- The goblin maul has a hammer's picture.
