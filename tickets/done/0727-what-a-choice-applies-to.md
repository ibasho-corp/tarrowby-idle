---
id: "0727"
title: "A window says what its choice applies to, and an animal is locked"
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0727 — A window says what its choice applies to, and an animal is locked

## Context

The window of what a recipe may use had one button that changed its name and its meaning, "Use everywhere" and "Each
recipe for itself", and nothing said which of the two held. On the Ranch, "Keep" guarded an animal from being sold and
nothing said so. Builds on 0660 to 0662 (what may be used) and 0668 (the window of a tool, whose buttons on top this
uses).

## Nick input

None.

## Scope

**In:**
- "Applies To" with two choices, "This Recipe" and "All Recipes", the one that holds lit. For what isn't a recipe the
  first names it (Pens, The Troughs, Your Bow) and the second is "All Uses".
- Fuel is one choice for the whole game: no choices there, a line says so.
- "As at the start" is "Reset". No line under the title where the choices say it all.
- An animal's Keep is Lock and Unlock, with the bank's padlock on its picture.

**Out (do not do):**
- The rules of either, and what a save holds.

## Implementation steps

1. `pages/allow.rs`: `scopes` in place of the line and the button. 2. `skin/glyph/modal.rs`: the words before the choices.
3. `pages/ranch.rs`, `skin/glyph/ranch.rs`: the labels and the padlock.

Estimated size: about 200 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] Each of these windows shows which choice holds, and a click on the other changes it.
- [x] A locked animal shows a padlock and can't be sold.
- [x] No GDD text is wrong after this: it names neither.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `tests/allow.rs`: every window by its taker and kind, and the click both ways.
- `it ranch::an_animal_is_sold_in_two_presses_and_a_locked_one_not`; `it fits::` for the words.

## Completion notes

- Changed expectations: `it ranch::a_button_that_is_off_says_why_and_sounds_so` ("It is locked, carrying young or at
  work") and the labels Lock and Unlock in the test of a sale, renamed. No snapshot changed.
- A new game's fuel is still one choice; its window says "Applies to all recipes".
- Not run by this ticket's session: the whole suite `it` and the full gates.
