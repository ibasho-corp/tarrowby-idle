---
id: "0674"
title: A pet of a skill that is no more stays
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0674 — A pet of a skill that is no more stays

## Context

When two skills became one, a save with both their pets lost one of them.

## Nick input

None: what a player has won is never taken (`docs/design/pets.md` §3).

## Scope

**In:** a pet's row can be `old`: it comes to nobody new, and who has it keeps it. It is on
the Collection page after the others, can be shown beside the work, and stands in
the yard. It helps the work its skill joined until that skill's own pet comes, never
beside it.

**Out (do not do):** the pets of the skills joined by tickets 0350 to 0393, whose
rows are gone.

## Acceptance criteria

- [x] It is kept through a save, shown and put away.
- [x] No work is made faster by two pets.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/pets.rs`, `crates/game/tests/it/collection.rs`.

## Completion notes

The save's shape is as it was: an old pet is saved by its skill's old id.
