---
id: "0703"
title: "A bank full of tools does not slow the time away"
type: perf
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0703 — A bank full of tools does not slow the time away

## Context

With tools and parts of ten metals the test kit holds 1,353 single things in place of 479, and players will hold more
too. Every plan, attempt and blow went over all of them, so `examples/speed` failed its budgets for the time away.

## Nick input

None: nothing a player sees changes.

## Scope

**In:**
- Single things found by their item (`Singles`), and the content's lists of what is a tool, a weapon, a home thing (`Uses`).
- What was worked out many times over for one answer: the bonuses of a blow, the prices of the bank page, the cuts there are.

**Out (do not do):**
- Any change of a budget, of the test kit or of a result.

## Implementation steps

1. Measure where the time goes.
2. The index, kept with the map and not saved.
3. The lookups that went over everything ask it.

Estimated size: about 400 changed lines.

## Acceptance criteria

- [x] Every budget of `examples/speed` is met, none changed.
- [x] The worlds are equal to the last bit before and after.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Property: the index finds what a walk over all things finds, whatever came, went, was replaced or was saved
  (`crates/rules/tests/singles.rs`).

## Completion notes

- **`examples/speed`**, one machine, before and after:

  | | Before | After | Budget |
  | --- | --- | --- | --- |
  | A day away, gathering | 507 ms | 160 ms | 250 ms |
  | The longest away, gathering | 922 ms | 295 ms | 1 s |
  | A day away, fighting | 1.8 s | 509 ms | 600 ms |
  | The longest away, fighting | 3.2 s | 946 ms | 1 s |
  | A frame of a full bank | 3.9 ms | 3.8 ms | 4 ms |
  | A frame of a full pantry | 4.2 ms | 3.9 ms | 4 ms |

- **Equal results:** 1,646 hashes and answers, taken before and after over a new world, the test kit, a hoard and seven
  real saves: live, away and split in two, with the plans, the clothes and the tools in use.
- **Little room is left** for the longest fight and for the frames of a full bank and a full pantry. The frames' cost is
  the page itself, not the single things.
- The test kit was not trimmed.
