---
id: "0660"
title: What is switched off is never used
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0660 — What is switched off is never used

## Context

A recipe that takes any of a kind (any fuel, any plank, any meat) picked by quality alone. The
player couldn't keep the logs for carpentry and burn only coal.

## Nick input

None. It was asked for after playing demo 18.

## Scope

**In:** one rule in `crates/rules/src/allow.rs` that says what may be used of a kind, asked by every
system that uses a thing up by its kind: recipes, bait, building, loads, roads, upgrades, repair,
plots, pens, compost, troughs and the bow. Fuel is one choice for the whole game, the others are
each taker's own or one for all. The stop that says so, and the save.

**Out:** the list (0661); which fuels are off at first (0662).

## Acceptance criteria

- [x] What is off is never used, live, away or in slices.
- [x] Work that runs out of what is on stops, and says what is off.
- [x] The counts, the forecast, the most that can be made and "Can make" count what is on alone.
- [x] An old save loads with nothing switched off. An id the content lacks is dropped.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/allow.rs`: every action, load and upgrade of the content with one thing on.
- `whoever_takes_any_of_a_kind_asks_the_rule`, there too: it is named with a reason, or it fails.
