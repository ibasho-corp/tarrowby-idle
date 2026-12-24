---
id: "0423"
title: What the reviews of early demo 16 found
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0423 — What the reviews of early demo 16 found

## Context

Farming, the ranch, roads, pets and new creature figures were joined on
2026-12-23. Two reviews of the joined game, and those of demo 15's pull
requests, left a list of faults to mend before the next build.

## Nick input

`None.`

## Scope

**In:** the faults below, each with a test where the rules or a view changed.

**Out (do not do):** the pace of a player's first week (0603).

## Acceptance criteria

- [x] The rounds bring in what every owned animal gives, from the level it is
  sold at.
- [x] Two away reports read as one keep all of both: animals, pets and roads too.
- [x] Endless work on the farm says once that it passes a plot by, for want of
  room or of seed.
- [x] The away report says what waits on the ranch and the farm, that a load
  waits or a station ran dry, and that the fight changed to an easier foe.
- [x] Work goes to the station that is best for it, so building one only adds.
- [x] What was laid of a lower grade comes back when a better one is finished.
- [x] Pigs and geese bred to be sold don't pay more than work.
- [x] A day away is caught up within its budgets.
- [x] Text that was cut short, wrong or British, icons that showed another
  animal, and a few pictures.
- [x] Opening a fight with a good bow of the fighter's level gives about 10 to
  30% more kills an hour at every level, the arrows' work counted.
- [x] A hurt great beast is met with arrows only after a rest, live and away.
- [x] A chick or a gosling has a face of its own until it is grown.
- [x] The GDD says how bows work now.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `away` (a full report joins whole), `farm`, `fires`, `ground`, `ranch`.
- Rules: `hunt` (fleeing from a great beast and coming back).
- Game: `tests/bows.rs` (what a bow is worth); `tests/it/ranch.rs` (each animal sold can be emptied), `modal.rs`,
  `names.rs`.

## Completion notes

- `AwayReport::join` takes the second report apart by name, so a new field that
  isn't joined doesn't compile.
- An attempt goes through what is owned once for its bonuses, not six times: a
  day away took 0.8 to 1.0 s and takes 0.2 to 0.5 s.
- Bows were far too strong late and a loss at first. A foe is four seconds on its
  way (it was six), bows and arrows have damage on a flatter ladder, a shot takes two
  thirds of the time, and three arrows in four are found again (it was six in ten).
