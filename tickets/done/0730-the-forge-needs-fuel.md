---
id: "0730"
title: "Work at the forge needs fuel, and any log is the basic fuel"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-27
---

# 0730 — Work at the forge needs fuel, and any log is the basic fuel

## Context

A fire at the forge was a bonus chosen on the Homestead page, told on a recipe as a percentage beside the station's
name. `docs/design/stations.md` §3.

## Nick input

Decided: smithing needs fuel, and a log is the basic one. Only the forge: cooking, baking, drinks and dairy keep their
optional fire.

## Scope

**In:** the forge's fire in the rules, the forecasts, time away and the save; the fuel as a line of a recipe's needs and
the window that chooses it; the forge on the Homestead page; the words of notices, stops and the away report.

**Out:** the campfire, the oven and the smelter; the burn times and heat of the fuels; the kilns.

## Acceptance criteria

- [x] No work starts at the forge without fuel, and any log burns by itself, the plainest first: `rules/tests/forge.rs`.
- [x] A better fuel burns only when picked; any log takes over when it runs out, and then the work stops, out of fuel.
      Live and away come to the same: `rules/tests/forge.rs`, `forge_fuel.rs`.
- [x] "Runs out in" counts the fuel: `a_long_forecast_is_what_happens`.
- [x] Smelting and upgrading take only their own fuel, and no recipe has two lines of it:
      `a_recipe_of_the_forge_has_one_line_of_fuel`, `an_upgrade_burns_only_the_fuel_of_its_steps`.
- [x] The line opens the choice, and with nothing that burns it leads to logs: `forge_fuel.rs`.
- [x] A save with no fire at the forge goes on with any log: `a_save_with_no_fire_goes_on_with_any_log`.
- [x] The line and the window have room on every recipe of the forge, with every fuel, no log and no fuel:
      `the_forge_has_room_for_its_fuel` in `it/fits.rs`.
- [x] The notice and the away report say that logs took over: `logs_in_place_of_the_fuel_picked_are_told_as_that`.

## Taken as the plainest default

- Upgrading at the forge needs no fuel besides that of its steps.
- With another fuel held but no log, the fuel's line opens the choice, and the reason beside Start leads to logs.
- A log switched off for recipes doesn't burn by itself either; one picked for the forge does.
