---
id: "0329"
title: "Boats and the places they reach"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0325"]
nick_input: defaults in docs/design/wood.md §8
completed: 2026-12-23
---

# 0329 — Boats and the places they reach

## Scope

**In:** Boatbuilding's parts; punt, skiff, lugger and coaster as projects; two places
for each, on the Fishing, Foraging, Digging and Woodcutting pages.

**Out (do not do):** trading trips, pictures of the new places.

## Acceptance criteria

- [x] Each boat can be built from what the game gives, and opens its places.
- [x] A place says which boat it needs once its level is reached.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The content's own checks: every input can be got, every requirement met.
