---
id: "0394"
title: American English in all a player reads
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0394 — American English in all a player reads

## Context

The texts were in British spelling here and there ("Armoursmithing").

## Nick input

Decided (2026-12-23): "unless it is a proper noun use American English".

## Scope

**In:** every text of `en.ron` and of the content, public and private: spelling
(armor, color, defense, fiber), and the words that would puzzle an American
(biscuits are cookies, or crackers with cheese; beetroot is beets, broad beans fava
beans, mince ground meat, plaited braided). A test over all of it.

**Out (do not do):** ids, code, documents.

## Acceptance criteria

- [x] The test finds no British word in any text.
- [x] No game system changes, so the GDD's text is as right as before.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/names.rs`: `all_a_player_reads_is_american_english`.

## Completion notes

The Grey Matriarch is a name and keeps its spelling; greylag geese are called so in
America too. Pease pudding stays, as an old dish.
