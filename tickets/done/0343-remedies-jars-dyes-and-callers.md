---
id: "0343"
title: Remedies, jars, dyes and callers
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0342"]
nick_input: none
completed: 2026-12-23
---

# 0343 — Remedies, jars, dyes and callers

## Context

The bag needs something in it, and First aid and Healing a way to be trained
without a fight.

## Nick input

None. Default: callers are recipes, people who come with a hurt and leave a
small gift.

## Scope

**In:** Dyes and salves (20 recipes and 7 tonics that steep in jars), First aid
(10 callers) and Healing (8), dyed cloth to sell.

**Out (do not do):** named callers with a story, dyeing what is worn.

## Acceptance criteria

- [x] Each of the skills has something new every few levels from 1 to 80.
- [x] No tag of the kitchen's is asked for.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/cloth.rs`.

## Completion notes

Yellow dye is ground from ochre earth; every other dye is boiled from a plant.
