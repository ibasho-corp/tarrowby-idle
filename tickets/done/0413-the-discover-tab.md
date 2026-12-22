---
id: "0413"
title: "The Discover tab"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0215"]
nick_input: resolved
completed: 2026-12-22
---

# 0413 — The Discover tab

## Context

0215 made most recipes ones to find; this is where a player finds them.

## Nick input

As 0215: "Ok sure" (2026-12-22) to about ten dishes known and the rest found by
trying ingredients, with free hints. How the tab looks is the agent's.

## Scope

**In:** Cooking's last tab, Discover: the bank's ingredients, what to cook in,
six slots, what they come to in a line, the hint in the next slot, Cook, Save
recipe and Show recipe; how many are to find on the other tabs; the header not
naming a dish being found; two debug channels and pictures of each state.

**Out (do not do):** dish Talents, recipe scraps, the pantry page (0217).

## Acceptance criteria

- [x] From an ingredient to a learned recipe on its tab by clicks alone.
- [x] Each outcome has its line and its button: nothing in, part of a dish, a
  new one, too few, too hard, known, nothing here but elsewhere, nothing,
  cooking, learned, all found.
- [x] With every ingredient held, what goes with what is in the slots comes
  first.
- [x] A dish not found yet is named nowhere.
- [x] `docs/design/ui.md` and `look.md` say how it is.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/kitchen.rs`, by the mouse, on the rules' small kitchen.

## Completion notes

- The plan kept the trays in one order. With 187 of them, those that go with
  a mussel were rows apart, so they come first once something is in a slot.
- No `play.ron` scenario: the public files have no recipe to find, and
  `verify` must pass on them too.
- Pictures: `bash scripts/gallery.sh <folder> discover discover-hint ...`;
  `cheat_ingredients` stocks the bank, `cheat_find_all` finds every recipe.
- A frame with everything held: `--example speed`, "finding a dish".
- After a review: work goes on once a dish is done; the vessel nearest a new
  dish lights by itself; every hint for a thing not held says where to get it,
  the shop before work that isn't open yet; a dish learned while away is told.
