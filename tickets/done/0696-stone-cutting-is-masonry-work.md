---
id: "0696"
title: Stone cutting is Masonry work, on its own tab
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0696 — Stone cutting is Masonry work, on its own tab

## Context

Stone cutting had one tab on the Masonry page and a level of its own, as Joinery had on
the Carpentry page until ticket 0673.

## Nick input

Decided (2026-12-25): a tab of Masonry instead of a skill of its own, like Joinery in
Carpentry.

## Scope

**In:** the skill goes. Its twelve recipes use and train Masonry, on the Stone cutting
tab, which opens at Mining 7 as before. An old save keeps the higher of the two levels,
once, and the hours, familiarity and collection of both. The pet that came by it stays
(0674). What Masonry teaches is set anew for both kinds of work.

**Out (do not do):** new recipes; new prices; Pottery; the scene and the motion of the
chisel, which stay as they are.

## Implementation steps

1. The skill's row, words and icon go; an old id leads to Masonry.
2. The recipes, the work gloves and the pet's row.
3. Test players before and after; the gain set by them.
4. Old saves, tests, design documents, the GDD.

Estimated size: about 400 changed lines, most of them documents and tests.

## Acceptance criteria

- [x] Everything a player could make is still open to them.
- [x] An old save keeps the higher level, the hours, the familiarity and the collection.
- [x] A tool picked for Stone cutting, its work under way, waiting or away, and its pet go on.
- [x] Nothing opens before what it is made of, stations too (`crates/game/tests/ladders.rs`).
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/ladders.rs`; `crates/game/tests/it/news.rs`.

## Completion notes

No recipe opens at another level. From level 8 up, whoever had Stone cutting that high has
Masonry that high now, and everything built opens later than the stone it takes: the ladder
test looks into the courses of the stations too. A mason who never cut stone finds the stone
up to their level open at once, after Mining 7.

What the Stone cutting tab teaches is three quarters of what it was (a base gain of 0.106,
0.076, 0.051 and 0.063, from 0.142, 0.101, 0.068 and 0.084), because the stone goes into what
is built, which trains the same skill. The Masonry tab and the stations teach as before. The
median of eleven test players who train Masonry alone, in hours:

| | 30 | 50 | 70 | 80 | 90 |
|---|---|---|---|---|---|
| Before | 12 | 48 | 132 | 216 | 341 |
| Now | 12 | 49 | 135 | 205 | 312 |
| With the gain left as it was | 12 | 30 | 82 | 181 | 276 |

An old save keeps the higher level, the hours of both and every count of what was done. A
piece of stone under way, or waiting behind an errand, goes on. A chisel picked for Stone
cutting is picked for Masonry. The pet of Stone cutting stays with who has it, helps Masonry
until Masonry's own comes, and comes to nobody new.

What the save kept as known or new by the old skill's name is read as Masonry's: a player who
knew the page by its stone alone would have been told of Masonry as something new.
