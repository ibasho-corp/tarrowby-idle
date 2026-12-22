---
id: "0215"
title: "Finding recipes: the rules"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0308", "0412"]
nick_input: resolved
completed: 2026-12-22
---

# 0215 — Finding recipes: the rules

## Context

688 recipes are listed from the start (0305, 0307, 0308): nothing is left to
find. The proposal in `docs/design/food-and-cooking.md` §5 was a few known
dishes and hints to the rest.

## Nick input

Asked "Should I build the separate pantry and recipe finding the way I've
described?", described as "I'd start players with about 10 dishes and let them
find the rest by trying ingredients, with free hints": "Ok sure" (2026-12-22,
open question Q7). Whether a dish trains a skill picked for each player is
still open and not here.

## Scope

**In:** what a player knows, one rule for the lists, the commands and the bots;
tasting ingredients put together, free, with a hint; cooking one of a new dish
to learn it, and writing one down that is still too hard; the save; what the
content may mark `hidden`; bots that find dishes.

**Out (do not do):** the Discover tab (0413), dish Talents, recipe scraps.

## Acceptance criteria

- [x] A dish is learned when it is done, burned or not, and not when stopped.
- [x] Hints followed from any ingredient lead to every dish it goes in, those
  with the same ingredients too, each hint keeping to one dish.
- [x] A hint goes first to a dish whose level is met and whose ingredients are
  held, then to one whose ingredients can be had.
- [x] At every level there is a dish to find.
- [x] What was chosen goes in, not the best of its kind.
- [x] A dish cooked in an older save stays known; the saves' hashes don't move.
- [x] The bots find dishes.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/kitchen.rs`; a bot that learns dishes (`src/bots.rs`).
- `crates/game/tests/it/cookbook.rs`, on the game's own recipes: every hint
  from every ingredient, and each level. It checks nothing on the public files,
  which have no recipes to find.

## Completion notes

- The plan asked that a hidden recipe need a tool or a fire. Some juices and
  salads need neither, so "no fire" is one more thing to make them in.
- A hint's order looks at the whole recipe and not at what is still missing.
  With only the missing part, putting an ingredient in could turn the hint to
  another dish.
- Tasting takes under 0.1 ms with 616 dishes to find, so nothing is cached
  (`--example speed`).
- A bot treats a dish it hasn't found as one it has, since hints lead there for
  nothing: it gets the ingredients, cooks one and learns it.
- The private files' part: `hidden: true` in `cooking.ron` and from
  `docs/cooking/build.py`.
- After a review: the eight dishes that others are made from are known too (608
  to find); a first cook never takes another of the kind for what was chosen.
