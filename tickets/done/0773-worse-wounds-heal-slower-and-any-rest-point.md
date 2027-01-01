---
id: "0773"
title: "Worse wounds heal slower, and rest at any number"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0773 — Worse wounds heal slower, and rest at any number

## Context

Ticket 0757 let the player rest at 50, 70 or 90 wounds. 90 was as good or better against every foe, since a wound took as
long to heal at 85 as at 25. So it was no choice (`docs/design/combat.md` §7).

## Nick input

None. The bands, the free number and its end at 99 are decided.

## Scope

**In:**
- Healing by bands of wounds, in the tuning (`heal_bands`), for all healing over time and every forecast.
- Any rest point from 30 to 99, typed, beside three suggestions with a word on each.
- A fall brings the character back with 90 wounds, not 50.
- The bands under the wounds bar.
- A test that plays nights and keeps which rest is best against which foe.

**Out (do not do):**
- A "never rest" choice: 100 is a fall.
- Great beasts: a round still ends at 70.

## Implementation steps

1. The bands in `body.rs`, and one function for the time wounds take to heal.
2. The forecasts of `pace.rs` and `odds.rs` by it, falls included.
3. The menu, its number and the bar.
4. The test in `crates/game/tests/rests.rs`, then the design document.

Estimated size: about 800 changed lines.

## Acceptance criteria

- [x] A rest from 70 to 20 takes what it did, within 1%.
- [x] 50 is best for skill and against easy and fair foes, 70 against hard ones, 90 keeps the character at one almost too
  strong, 99 is never best for long.
- [x] The skill an hour told and the odds of great beasts hold within the margins they had.
- [x] An old save keeps its choice.
- [x] The GDD part this changes is updated: its combat part has the bands, the free number and the fall.

## Tests required

- Unit: `crates/rules/tests/hunt.rs`, the range and the saves.
- Integration: `crates/game/tests/rests.rs`; `it` `combat::`, the typed number.

## Completion notes

The first band numbers held in the real game and weren't changed.
