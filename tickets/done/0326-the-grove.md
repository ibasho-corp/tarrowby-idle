---
id: "0326"
title: "The grove: trees planted, tended and felled"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0325"]
nick_input: defaults in docs/design/wood.md §8
completed: 2026-12-23
---

# 0326 — The grove: trees planted, tended and felled

## Scope

**In:** `crates/rules/src/grove.rs` (places, wishes, ages, tending, felling), its save,
the Grove tab of Woodcutting with its list of woods, a mark on the page while a tree
is ready, a round that goes back to what it took the place of.

**Out (do not do):** fruit trees, hedges, rarer cuttings.

## Acceptance criteria

- [x] A tree's age needs no clock: live, away and any split give the same world.
- [x] Nothing dies; a tree with no room in the bank stands.
- [x] Tending missed can be made up; care shows in the quality.
- [x] A wood the content forgot is kept in the save and comes back.
- [x] A world that never used it saves and hashes as before.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/wood.rs`: ages, yields, wishes, errands, the property test of any
  split, the save.
- `crates/game/tests/it/wood.rs`: a grove planted and seen to by clicks.
