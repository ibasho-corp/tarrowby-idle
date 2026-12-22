---
id: "0304"
title: Foraging, Digging and Fishing
type: content
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0304 — Foraging, Digging and Fishing

## Context

Nick, after the first demo: "just adding more skills and such", then "Start
the new skills". The big content set (private pull request 17) holds every
area at once; this takes the first three skills out of it, with new texts in
the plain voice and pictures of their own.

An action's `extra` loot table was read and never rolled, so a walk or a cast
would have brought nothing.

## Nick input

None: the skills are the roster's (`docs/design/roster.md`).

## Scope

**In:** work that finds things (`extra`), in the rules, the plan and the
cards, with a slip on the card under the pointer that says what may drop and
what is used up; 12 places to forage, 13 plants, 14 grounds to dig, 14 waters;
about 100 items; the shovel, the sickle and fishing tackle, forged or carved,
with a free crude shovel, sickle and rod; their icons, cards' pictures and
bands.

**Out (do not do):** uses for most of what is gathered, which come with
cooking, pottery and cloth; new sounds; the rest of the content set.

## Acceptance criteria

- [x] A success rolls its table once and puts the finds in the bank at the
  attempt's quality; one with no room stops a walk or a cast, and is passed by
  when it is only beside what a dig brings.
- [x] A card's hourly count and its slip come from the same table.
- [x] Nothing asks for a thing that can't be had by then.
- [x] A player with an old save can take the new crude tools for nothing.
- [x] Every place pays within a third of its level's wage.
- [x] The GDD needs no change: content inside its skills and loot.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/finds.rs`.

## Completion notes

The content is in the private files (`content/*/foraging.ron`, `digging.ron`,
`fishing.ron`, `actions/tackle.ron`); the tools and the smithy's recipes are
public beside the slice's. With the guide's note open the sidebar is one row
too long and scrolls.
