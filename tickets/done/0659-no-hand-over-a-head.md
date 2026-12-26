---
id: "0659"
title: "No hand over a head"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0516"]
nick_input: resolved
completed: 2026-12-25
---

# 0659 — No hand over a head

## Context

The ranch's care cards all showed one large hand from the left. It covered the
hen's head and the goose.

## Nick input

"this reads weird, poultry is the harvested meat" (2026-12-25, after playing),
on the card's name; and on its picture, the hand over the hen.

## Scope

**In:** the care, taming, milking and gathering cards of the ranch; the names of
its jobs.

**Out (do not do):** the jobs' ids, times and gains.

## Acceptance criteria

- [x] Birds peck at grain that a hand over them throws.
- [x] The other animals are brushed along the back by a brush of a size with
      them, and wild ones are offered something to eat.
- [x] Where a hand picks something up, the animals stand back from it.
- [x] No name of a job uses a word for the food instead of the animal.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `skin/glyph/work/tests.rs`: `no_hand_covers_an_animals_head`, over every card
  and every tick.

## Completion notes

- The names are in the private texts. The jobs that brush, wash, make the
  rounds, look for truffles, tend the grove and put a scythe together have
  plainer ones too.
