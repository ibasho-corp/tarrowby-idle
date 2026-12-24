---
id: "0312"
title: Goblins with roles, and what only camps give
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0332"]
nick_input: none
completed: 2026-12-24
---

# 0312 — Goblins with roles, and what only camps give

## Context

A camp's defenders so far only differ in numbers, and its chests hold goods the
game has already. Each place should teach one thing more, and a strong camp should
be able to give something found nowhere else.

## Nick input

`None.`

## Scope

**In:** shields, healers, brutes and poisoners, one role more to a place; the order
they come in; three weapons, a dressing, a tonic, a dish and three things for the home
that only chests hold; the screens and the threat words that show it.

**Out (do not do):** the same rules for other creatures (breaches, 0397).

## Acceptance criteria

- [x] A shield blocks a quarter of the blows that hit.
- [x] While a healer stands behind it, the goblin in front gets 1% of its health back at
  each of its swings; two healers give no more than one.
- [x] A brute's critical hits hold the next swing back by a second and a half.
- [x] None of it draws luck of its own, and a camp of every role is the same live and away.
- [x] Shields come first, then healers, the others, brutes and the chief.
- [x] How hard a foe is counts what its role does.
- [x] A small camp's chest holds something found only there 1 time in 8, a camp's 1 in 4,
  a stronghold's always. It is told as a find.
- [x] A goblin's weapon hits 5% harder than ours of its metal, is never made, and can be
  upgraded.
- [x] A fighter clears every strength of every place it goes into by itself.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/roles.rs`.
- Game: `tests/camps.rs` (what only camps give; every role at every place),
  `tests/it/camps.rs`.
