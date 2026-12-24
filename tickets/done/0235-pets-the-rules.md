---
id: "0235"
title: "Pets: the rules"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0309"]
nick_input: decision
completed: 2026-12-22
---

# 0235 — Pets: the rules

## Context

One very rare animal a skill, that stays and helps a little for good
(`docs/design/pets.md`).

## Nick input

**Decided:** 360 hours on average, a chance from the first hour on.

## Scope

**In:** the pets as content; the hours worked in each skill; when a pet comes;
3% faster work; the pet shown; the event, the away report, the save, the
cheats; what the bots say of them.

**Out (do not do):** the page and the pet in view (0416), the art (0518).

## Acceptance criteria

- [x] Over 20,000 seeds: 360 hours on average within 2%, none past 1,080, about
  4% within 16 hours.
- [x] Live, away and any split find the same pet at the same step.
- [x] Adding a pet changes no other luck.
- [x] Every skill with work of its own has one pet.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the two ends of the draw, the chance. Rules: whose hours count, the
  bonus, the save with a skill the content lost. Property: split and away.

## Completion notes

- `crates/rules/src/pets.rs` has all of it. The bonus is a row of
  `mods::lasting`, so it adds to every other bonus to speed.
- The world counts hours from the first job on, so every world that worked has
  a new hash: the three fixed saves that hold work were written again.
