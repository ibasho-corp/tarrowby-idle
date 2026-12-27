---
id: "0682"
title: The small ones the reviews of demo 18 and of fewer skills left
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0676"]
nick_input: none
---

# 0682 — The small ones the reviews of demo 18 and of fewer skills left

## Context

- With one skill on several tabs (0673, 0676), Joinery, Beverages and Dairy opened at a level with no
  "New" anywhere: only pages and skills were marked.
- "N to find" stands under a short list of recipes, and was cut at the page's foot at nine of them.
- A road's material was marked as lacking whenever there was too little for the whole stretch, while the
  laying went on. A building's was too.
- The test that nothing leaves its box missed a word left out whole and a panel laid over words.

## Nick input

None.

## Scope

**In:** the four, each for every place of its kind, and the gallery's pictures of the mill and of
baking, which showed other tabs.

**Out:** what is bought or built at once (a pen, a field): there the whole is needed.

## Acceptance criteria

- [x] A tab that opens later than its skill is marked New on its page's row and on itself until it is
      looked at. A save from before has no news of tabs that were open.
- [x] The line of what is to find is whole under a list of every length.
- [x] A road's or a building's material is marked as lacking only when there is too little for the next
      load or piece.
- [x] The boxes' test finds a word left out and a panel over words; the whole gallery has none.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `it`: `news::a_tab_that_opens_later_than_its_skill_is_marked_until_it_is_looked_at`,
  `fits::what_is_to_find_has_its_line_under_every_length_of_list`,
  `fits::a_covered_line_and_a_word_left_out_are_faults`,
  `roads::a_material_is_lacking_only_when_the_next_load_is`.
