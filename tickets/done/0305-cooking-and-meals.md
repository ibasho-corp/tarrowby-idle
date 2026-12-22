---
id: "0305"
title: Cooking, and meals that help the work
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0305 — Cooking, and meals that help the work

## Context

Foraging, Digging and Fishing (0304) bring food nobody can use. Nick, on food:
"right reward for CCFP like Wurm has is a better idea" and, of the names Carbs,
Protein, Fat and Vitamins, "Switch to those"; then "Start Cooking".

## Nick input

None: `docs/design/food-and-cooking.md` decides. One stand-in to confirm: Fat
makes a meal last longer, since what it was to help (Rested, favor) isn't in
the game yet.

## Scope

**In:** meals (Nourishment, the four food values, a clock that runs only while
the character works or fights), auto-eat, live and away; the Cooking page with
Hot food, Baking and the Mill; the frying pan, the cooking pot and the quern,
with free crude ones; the food lines on the bank's sheet, the recipe and the
header; pictures and icons.

**Out (do not do):** meal Talents, discovering recipes, the oven, dairy, drinks,
butchery: each its own ticket.

## Acceptance criteria

- [x] With no meal every number is as before; an old save loads and is hashed
  the same until it eats.
- [x] Each food value helps its own part of the work, and shows on every card.
- [x] A meal never lowers what is gained, whatever it adds to the chance.
- [x] Auto-eat works the same away as at the screen.
- [x] What takes any of a kind says so when there is none ("needs any
  vegetable").
- [x] The GDD says what is built.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/meals.rs`; the bank's eating in `tests/it/bank.rs`.

## Completion notes

Also fixed: work stopped for want of a tool named a text key that didn't exist.
Rare or dear food is spent like any other of its kind: a recipe that takes any
fish takes the best there is.
