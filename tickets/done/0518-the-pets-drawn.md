---
id: "0518"
title: "The pets, drawn"
type: content
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0235"]
nick_input: none
completed: 2026-12-23
---

# 0518 — The pets, drawn

## Context

Each pet needs a picture of its own, at the size of a page's head.

## Nick input

None. The defaults are Q27 to Q30 of `docs/design/open-questions.md`.

## Scope

**In:** 47 animals of 32 x 32 in four poses, a face each, and the pets' mark, all from
`docs/look/pets.py` in the private repository.

**Out (do not do):** more than one pet in view; a sound for each.

## Acceptance criteria

- [x] Every pet has its four poses and its face; a test checks it.
- [x] Each is told apart from the others at the size it is seen.
- [x] Without the private files a mark stands for every pet.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`every_pet_is_drawn_where_the_art_is_there`.

## Completion notes

The skills that became part of another (0390, 0391, 0393) have no drawing: their pet
is the other's.
