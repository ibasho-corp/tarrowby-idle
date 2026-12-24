---
id: "0342"
title: The medicine bag
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0341"]
nick_input: none
completed: 2026-12-23
---

# 0342 — The medicine bag

## Context

A fight had one way to heal: to step back. `docs/design/combat.md` §7 asks for
First aid that works by itself.

## Nick input

None. Defaults: the best dressing at 50 wounds, the best salve, no tonic until
one is picked.

## Scope

**In:** dressings, salves and tonics as a part of an item; the bag that uses
them in a fight, after a kill and at a retreat; its tab on the Apothecary; what
was used in the combat log and the away report, with when it ran out.

**Out (do not do):** curing venom, medicine for beasts.

## Acceptance criteria

- [x] Cut anywhere, live or away, a fight with the bag in use gives one world.
- [x] A save in the middle of it comes back whole; one from before loads as it was.
- [x] A locked stack is never used, and running out is said once.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/cloth.rs`, `crates/game/tests/it/cloth.rs`.

## Completion notes

Each dressing and salve draws once from the world's own stream, so work and
fights roll as before.
