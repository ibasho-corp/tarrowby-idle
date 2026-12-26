---
id: "0693"
title: "Plates, teapots and vases stand at home"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0691", "0692"]
nick_input: none
completed: 2026-12-25
---

# 0693 — Plates, teapots and vases stand at home

## Context

With 0692 a stack can stand at home. Plates, teapots and vases have no use yet.

## Nick input

None.

## Scope

**In:**
- `Lasts`, a target for dishes and for drinks: how long a meal's effect lasts, read by eating and by the food pages.
- Plate: dishes last 2% longer for each ten of quality. Teapot: drinks 3%. Vase: 0.1% more skill from all work.
  Porcelain vase: 0.2%, in the same spot.
- Their places in the yard's picture, their texts, the news of the version (the four wares too).

**Out (do not do):**
- Lights and garden pieces.

## Implementation steps

1. `Lasts` in `mods.rs` and one function in `body.rs` that all readers ask.
2. The content's three spots, the yard's pictures, the texts, the news.

Estimated size: about 700 (300 of them private) changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] What a food page shows is what eating gives.
- [x] A meal eaten before keeps its time. Food that is neither dish nor drink is unchanged.
- [x] Each of the four can be seen and pointed at in a full yard.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: how long a dish, a drink, a rare meal and a berry last with and without each thing.
- The yard's three tests.

## Completion notes

- **One rule for the time.** `body::lasts` says how long a meal of an item and a rarity lasts now: its own time, or a rare
  meal's, times what `Target::Lasts(Dish)` or `Lasts(Drink)` adds. Eating, the bank's sheet, a recipe's line and the line
  of a rare meal ask it. A meal under way keeps its time.
- **The wares** stay stacks: a glazed plate (2% for each ten of quality), a porcelain teapot (3%), a glazed vase (0.1%
  more skill from all work) and a porcelain one (0.2%), the vases in one spot. Rarity counts as 0692 made it.
- **The breakdown of skill gained** wasn't built, so it is now: the pointer on the skill of a page's head opens a slip that
  names the meal, Rested and each thing at home or worn, and all together (`rules::fed`). Its parts always come to what the
  rules multiply by.
- **A sale asks** before a stack at home loses its best unit, or as much as it gives there; one of the poorer units goes at
  once. "Sell one" and "Sell all" each ask for themselves.
- **The kiln's sheet** says what a ware does at home. The four recipes show with a padlock and their level before they
  open; a spot at home with nothing in it stays without a mark in the yard, as `docs/design/stations.md` §6 has it.
- **Old saves**: nothing new is stored. Wares in the bank give their share at once, and none is used up.
- **The yard**: a shelf of plates over the table, the teapot on a bracket under it, the vase before the door. All are drawn
  in code (`private/docs/look/yard_house.py`).
- **The news of the version.** The game has no page of release news. For whoever writes it: "Plates, a teapot and vases now
  help at home: dishes and drinks last longer, and all work gives a little more skill. Point at a page's skill to see
  what adds to it."
