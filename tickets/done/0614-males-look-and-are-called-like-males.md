---
id: "0614"
title: Males look and are called like males
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0614 — Males look and are called like males

## Context

Nick took his rooster for a hen: the males differed from the females by a tail or a
comb. It had a name for a girl, as one list of names served both.

## Nick input

`None.`

## Scope

**In:**
- New pictures of the males of all eight kinds, in every coat.
- A small sign of the sex by each animal in the pen, the list and the sheet.
- Names for females, for males and for either; 44 new ones.
- A name that fits for each animal of an older save whose name doesn't, once.

**Out (do not do):**
- Pictures of the females and the young.
- Pets: they have no sex.

## Acceptance criteria

- [x] In every kind and coat a quarter of the two pictures differs, and their outlines
  do; those from before fail it.
- [x] Every animal bought, born or loaded has a name that fits it.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/ranch.rs`.
- Integration: `tests/it/ranch.rs`.

## Completion notes

- A save holds a name by its place in the list: new names go at its end.
