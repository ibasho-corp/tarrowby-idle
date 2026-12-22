---
id: "0307"
title: The cookbook, 227 more recipes
type: content
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0307 — The cookbook, 227 more recipes

## Context

Nick, on Cooking's first 38 recipes: "why only 38 recipes wurm has like 700+
recipes".

## Nick input

None: more of what 0305 built. How recipes are found is its own ticket.

## Scope

**In:** 130 hot dishes, 45 bakes, 43 drinks (the Beverages tab opens) and 9
mill goods, made only from what the game already gives, each with its icon;
their table and the script that writes the content from it, in the private
repository (`docs/cooking/`).

**Out (do not do):** new ingredients (milk, honey, salt, cheese) and the dishes
that need them; finding recipes.

## Acceptance criteria

- [x] No id or name is there twice, every ingredient exists, and every recipe
  opens when its ingredients can be had.
- [x] Every recipe is our own combination and numbers (ADR-0002).
- [x] The GDD needs no change: content inside the kitchen.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- None new: the content's own checks, and the table's script.

## Completion notes

Merge after 0412 (long recipe lists): the Hot food tab has 147 recipes.
