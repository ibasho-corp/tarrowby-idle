---
id: "0350"
title: "Farming: the rules and the crops"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0326"]
nick_input: defaults in docs/design/farming.md §8
completed: 2026-12-23
---

# 0350 — Farming: the rules and the crops

## Scope

**In:** `crates/rules/src/farm/` (plots, what grows, tending, harvest, seed kept back,
soil, compost, one more plot, rounds), the `crops` content kind, the farm's tuning and
save, Gardening made part of Farming, the 43 crops, the Seed stall, rake and scythe,
sugar and raisins; the bots farm.

**Out (do not do):** an orchard, greenhouses, seasons, the ranch's manure.

## Acceptance criteria

- [x] What grows needs no clock: live, away and any split give the same world.
- [x] Nothing dies or gets worse; a harvest with no room waits, is said, and the rest
      goes on.
- [x] A round ends in what it took the place of; working the fields never ends.
- [x] A crop the content forgot is kept in the save and comes back.
- [x] A world that never farmed saves and hashes as before.
- [x] Every crop is used by something, and its first seed can be bought.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/farm.rs`: ripening, rounds, seed, soil, the garden's age, the save,
  the property tests of any split and of units in and out.
- `crates/rules/tests/going_on.rs`: farm work among what goes on or says why not.
