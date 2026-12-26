---
id: "0662"
title: Charcoal and other dear fuels can be switched on
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0662 — Charcoal and other dear fuels can be switched on

## Context

Charcoal was no "any fuel", so that smelting never burned it by accident. With the switches of 0660 the
player can say so.

## Nick input

None.

## Scope

**In:** charcoal, hard and white charcoal, briquettes, tar, pine resin, tallow and nut oil fit any fuel, and are
off until switched on, in new and old saves (`asked` on an item). A hearth's own fuel stays its own
choice, and its line says when the player switched that fuel off for recipes.

**Out:** kindling and pitch. One log makes three kindling, and three tar with one fuel make six pitch:
fuel would come out of fuel.

## Acceptance criteria

- [x] None of them is burned in a recipe before the player says so.
- [x] No recipe makes more fuel than it takes out of fuel alone.
- [x] The worth of goods and the pace are as before.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `charcoal_is_a_fuel_only_where_it_is_asked_for`, `no_fuel_is_made_out_of_fuel_alone`.
