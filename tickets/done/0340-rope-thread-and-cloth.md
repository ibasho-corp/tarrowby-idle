---
id: "0340"
title: Rope, thread and cloth
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-23
---

# 0340 — Rope, thread and cloth

## Context

Plants grew and nothing was made of them. Ropemaking and Cloth tailoring are
the first of six skills built together (0340 to 0343).

## Nick input

None. Default: the trader gives the five new tools away as crude ones, each
once there is work for it.

## Scope

**In:** Ropemaking (15 recipes) and Cloth tailoring (36): thread, cloth,
bandages, three sets of cloth armour, goods to sell. Spindle, loom, needle, flat
iron and mortar, made in Carpentry and Smithing. Wool and pelts at the trader.
Bands and icons drawn by our own scripts.

**Out (do not do):** the animals that give wool, metal armour.

## Acceptance criteria

- [x] Every recipe is worth more than what goes in it, and a miss never takes a
  single thing.
- [x] Everything but silk and the great hides can be had without a fight.
- [x] No ingredient leaves the pantry for it.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/cloth.rs`: the content as the game builds it.

## Completion notes

The recipes are written by a script in the private repository (`docs/cloth/`),
priced by the same minutes as the `worth` example.
