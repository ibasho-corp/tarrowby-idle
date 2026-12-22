---
id: "0308"
title: The pantry, and 378 more dishes
type: content
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0307", "0412"]
nick_input: none
completed: 2026-12-22
---

# 0308 — The pantry, and 378 more dishes

## Context

Nick on the kitchen's size: "why only 38 recipes wurm has like 700+ recipes".
0307 used up what the game's own ingredients could make.

## Nick input

None: more of what 0305 built. A larger bank or a pantry of its own, and how
recipes are found, are his to decide and are not here.

## Scope

**In:** 38 ingredients (six new walks, five plants, rock salt, what beasts
leave, what the trader sells), 44 goods made from them (butter, cheese, dough,
stock) and 378 dishes and drinks; the Dairy tab opens. The table and its
script are in the private repository (`docs/cooking/`).

**Out (do not do):** farm animals, a pantry in the bank, finding recipes.

## Acceptance criteria

- [x] Every recipe's ingredients can be had, and no two recipes are the same.
- [x] A dear ingredient is never taken by an "any fruit" or "any fish" recipe.
- [x] Every recipe is our own combination and numbers (ADR-0002).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- None new: the content's own checks, and the table's script.

## Completion notes

688 recipes in all. The trader's food has no level: a good is often needed by
another cooking skill than the one that would have opened it.
