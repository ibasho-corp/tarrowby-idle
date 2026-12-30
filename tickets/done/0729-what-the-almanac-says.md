---
id: "0729"
title: What each page of the Almanac says
type: feature
milestone: M6 Polish
model: opus-5.6 / gpt-6.1-terra
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-27
---

# 0729 — What each page of the Almanac says

## Context

`docs/design/ui.md` and `pillars.md` plan an Almanac made from the game's data: where a
thing comes from and what uses it. This is its first part: the pages as plain data
(rule 8), with no screen yet.

## Nick input

`None.` What the pages say is decided in `docs/design/ui.md`.

## Scope

**In:**
- An index of every page: what it gives and what it takes, and the same turned round.
- A page for each item, recipe, material kind, tool kind, skill, station, crop, animal,
  creature, place, shop and casket, as views whose every row leads to a page.
- An item's price table and bundle size, by the bank's own sums.
- The search, as data. Dishes to discover are told by nothing but a count.

**Out (do not do):**
- The screen with its history and search box; the buttons on other pages; fuller pages of
  skills, creatures, crops and places. Each is a part of its own.

## Implementation steps

1. `pages/almanac/index.rs`: the index, from `Content::givers` and what takes things.
2. `pages/almanac/{mod,prices,search}.rs`: the views.
3. `tests/almanac.rs` over the whole content; the example `almanac` prints a page.

Estimated size: about 1,800 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] Every item has a page, no row leads nowhere, and what leads to a page is led back to.
- [x] No name, icon or recipe of a dish to discover is on any page or found by a search.
- [x] Prices and bundles are what the bank pays.
- [x] The index takes a few milliseconds, a page under one.
- [ ] All gates in the `run-gates` skill pass: they run before the push.

## Tests required

- `crates/game/tests/almanac.rs`.

## Completion notes

Related items are, by rule, the same thing of other materials, then what the same skill
makes on the same tab, nearest in level; eight at most. The GDD changes with the screen,
when the player has it.
