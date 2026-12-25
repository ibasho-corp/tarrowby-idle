---
id: "0620"
title: What is outgrown teaches little
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0620 — What is outgrown teaches little

## Context

Nick, after demo 17: "We can have a soft cliff / xp window where rats are only
effective to some arbitrary lv and then its much harder to lv off them". Six nights
of 12 hours on barn rats took Fighting from 1 to 59.9.

## Nick input

None: the shape is his, the numbers are the agent's (`docs/design/skills.md` §2).

## Scope

**In:** one rule for everything that teaches (`Lesson` in `work/gain.rs`), with a
curve for foes and a milder one for work. Every skill goes by its own level, and so
does the parent's share. The Combat page says how much a foe still teaches.

**Out (do not do):** focus, and a new content balance of any trade.

## Acceptance criteria

- [x] A foe teaches all it can to ten levels past it, then less with each level, and
  never nothing: Fighting, the weapon's, the style's and the shield's skill alike.
- [x] Six nights on barn rats end in the thirties, live and away alike.
- [x] At every level from 1 to 99 some foe of an open place teaches well.
- [x] Who moves on to fitting foes keeps about the pace there was.
- [x] The easiest work of a trade teaches a good hand at most half of the best.
- [x] The GDD says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/game/tests/lessons.rs`, over every creature and every trade of the content;
`a_lesson_outgrown_teaches_less_and_never_nothing`;
`every_creature_says_how_much_it_still_teaches`.

## Completion notes

- Fighting after six nights on rats: 59.9 before, 33.5 after.
- The fighter of the pacing bots who moves on (median of 12): Fighting 30 at 12h23m
  before and 13h33m after, 50 at 1d21h and 1d21h, 70 at 4d18h and 4d23h.
- The same fault was in Masonry and Stone cutting, whose first recipes taught a hand
  of 60 to 80 as much as 82% and 100% of the best. They are at 48% or less now. The
  masonry bot, which lived on them, takes longer: 50 at 1d16h before, 2d01h after.
- The strike of a tamed beast and the medicine bag go by the same rule.
