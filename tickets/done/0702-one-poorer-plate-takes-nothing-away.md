---
id: "0702"
title: "One poorer plate more takes nothing away"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0692", "0693"]
nick_input: none
completed: 2026-12-25
---

# 0702 — One poorer plate more takes nothing away

## Context

A stack at home counts by its best unit (0692), but it keeps its units by bands of quality and knows only each band's
average. A plate of 79 counts 7 times. With one of 60 beside it, in the same band, the best unit read 69.5 and counted 6.
Making one more must never leave the player worse off.

## Nick input

None.

## Scope

**In:**
- A stack of something that helps at home knows its best unit for as long as that unit is in it.
- Sales, "Sell lower", the split by quality, saves, and stacks from older saves.
- The bank's sheet says the best one's quality.

**Out (do not do):**
- Stacks of anything else, which stay as they are.
- Things for home as single things: each would take a slot of the bank.

## Implementation steps

1. The best unit of each band in `Stack`, for the items the content says (`home::stacks`).
2. Taking out: that unit goes at its own quality.
3. The save, the sheet, the tests.

Estimated size: about 450 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] No unit put in a stack lowers what the stack gives at home, however it is filled, split, joined and saved.
- [x] The good unit can't be sold and what it gives kept.
- [x] A world without such a stack hashes and saves as before.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: one poorer more, "Sell lower", the split, an old stack, a save that says what can't be.
- Property: a stack beside a list of every single unit.
- Over the whole content: the bank's sheet and the question before a sale.

## Completion notes

- **The choice.** The best unit stays one of the stack's units and is remembered by its quality (`Stack::best_of`). It is
  taken first with the best first, else last of its band, and always at its own quality; the others go at the average of
  the rest. So quality is neither made nor lost: of 79 and 60, selling the best pays for 79 and leaves 60, which counts
  6 times. Remembering only the best ever put in would have let the good one be sold for an average and its effect be kept.
  Single things would have filled the bank: a kiln brings a dozen at once.
- **Where**: only stacks whose item helps at home, today the plate, the teapot and the two vases. `Bank::best_known` holds
  which, set from the content by `World::start` and by the loader, and never saved. All goes in through `Bank::put_lot` and
  `Bank::join`.
- **The limit**: one unit a band is remembered. Once it is sold, the best of the rest is their average again, never more
  than the best of them was. The question before a sale asks then, if home gives less.
- **Sales**: "Sell one" of 79 and 60 sells the 60, for what a 60 is worth; it was sold as a 69.5 before. "Sell lower"
  sells the 60 too, where the band's average had kept it. The question names the 79.
- **The bank's sheet** has a line "Best quality" for such a stack when its best one is better than the quality shown.
- **Old saves**: a stack says no more than its averages, so it counts as it did. From then on nothing put in lowers it. The
  save has one row more (`tops`) for such a stack, only when it says something new; an older game leaves it out.
