---
id: "0612"
title: No list leaves rows out without a word
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0612 — No list leaves rows out without a word

## Context

The sheet that pairs animals listed the best four males, so a fifth with a rare coat
could not be chosen, and nothing said there were more.

## Nick input

`None.`

## Scope

**In:**
- All males in the pairing sheet, which scrolls; every coat the young may have.
- A scroll bar for the sheet beside a page's list.
- The other lists that left rows out: fuels, rare material on the workbench, where a
  skill is trained, what a thing goes into, the kinds of ingredient.
- A test that a list which may end early says why nothing is lost.

**Out (do not do):**
- Sorting or filtering the males.

## Acceptance criteria

- [x] The ninth of nine males can be scrolled to and paired.
- [x] The test names every place where a list is cut without a reason.
- [x] The GDD part this changes is updated (none: it has no word on it).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Integration: `tests/it/ranch.rs`, `tests/it/fits.rs`.

## Completion notes

None.
