---
id: "0672"
title: The colors of the animals are in the herd book
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0632"]
nick_input: decided 2026-12-25
completed: 2026-12-25
---

# 0672 — The colors of the animals are in the herd book

## Context

The Collection page had a tab of its own for the coats of the animals (ticket 0632). The
herd book of the ranch had a line for each kind already.

## Nick input

Another name than coats, and no tab of its own. The name "color" and the place are the agent's.

## Scope

**In:** the word *color* in all a player reads (ids, code and saves keep `coat`); the herd book in
the pens' place, a row for each kind with its best numbers, four colors and what the set gives; every
notice, sheet and report leads there; the Collection opens as it did before coats.

**Out:** what a color is worth and what a set gives.

## Acceptance criteria

- [x] No text calls a color a coat.
- [x] Every kind, the tamed beasts included, has its row in the book, which can be reached and leads on.
- [x] The Collection has Pets and Finds, and an animal alone doesn't open it.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/names.rs`: `no_text_has_a_thing_do_what_a_person_does` reads every text for the word.
- `tests/it/coats.rs`: `the_colors_of_every_kind_are_reached_in_the_book` goes over every kind of the
  content; `an_animal_does_not_open_the_collection`.

## Completion notes

- The book takes the whole page under the tabs, its button closes it, and its list scrolls by itself.
- A click on a row shows the pen or the den that holds the kind; with none, where one is bought or tamed.
- What the mark on an animal's bars means was a line of the old book. It is the hint of those bars now.
