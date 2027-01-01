---
id: "0766"
title: "Advancing by nothing changes nothing"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0766 — Advancing by nothing changes nothing

## Context

The property `single_steps_match_one_advance` failed now and then, at 0 steps (found while working ticket 0765, and
older than it). After every command the rules count the plain copies of single things together. A new game's tools
aren't counted yet, so an `Advance` of 0 steps counted them, and the hash changed while no time passed.

## Nick input

None.

## Scope

- `Advance` leaves the counting to the time loop, which does it after each pass: with 0 steps nothing changes. Every
  other command counts at its end as before.
- `World::gather` is public. Three test files of the game used an `Advance` of 0 steps to count what they had put in a
  world by hand; they call it instead.

## Out of scope

When a new game's tools are first counted: with its first step or command, as before.

## Acceptance criteria

- [x] `no_steps_change_nothing` (`crates/rules/tests/props/split.rs`) has the found case and one with things put in.
- [x] The property is as it was, its found seed kept in `crates/rules/tests/proptest-regressions/split.txt`, and it
      holds for 2,000 cases.
