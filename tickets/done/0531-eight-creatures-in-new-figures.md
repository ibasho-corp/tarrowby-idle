---
id: "0531"
title: Eight creatures in new figures
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0530"]
nick_input: none
completed: 2026-12-23
---

# 0531 — Eight creatures in new figures

## Context

Ten battlers were judged good in a study: the red deer, web weaver, fen adder, crag
eagle, ember newt, glass spider, split stag, stonehusk, backward knight and sunder king.

## Nick input

Decided (2026-12-23): use the good ones, graded to the lamplight, over our own places.

## Scope

**In:** the ten, cut and graded by a script (private `docs/look/bought_creatures.py`): facing the
character, no larger than the window, in the creature's colors, with our rim of dusk
light. The split stag has antlers of ice, the stonehusk a gem of it, the sunder king a gold
helm and a blade of ice. `scripts/gallery.sh` draws each one's fight, a hit and a lunge.

**Out (do not do):** new places, new creatures, new motions.

## Acceptance criteria

- [x] Each was looked at in a real fight, beside ours.
- [x] The lunge and the white of a hit work as before.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `skin/art.rs`: every creature has a figure and a face.

## Completion notes

The fen adder and the stonehusk stay ours: the bought ones are smaller and lose
themselves in the place. Their lines in `figures.ron` say `false`. Figures face left,
toward the character, as ours always did.
