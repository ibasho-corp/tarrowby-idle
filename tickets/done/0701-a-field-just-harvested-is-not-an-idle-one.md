---
id: "0701"
title: "A field just harvested is not an idle one"
type: test
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0701 — A field just harvested is not an idle one

## Context

The property test `soil_stays_within_its_bounds_and_work_never_stops` (`crates/rules/tests/seasons.rs`, ticket 0352)
fails for some inputs: a field is planned but empty while there is seed for it. Either work passes a field by, or the
test looks between a harvest and the next sowing.

## Nick input

None.

## Scope

**In:**
- Which of the two it is, second by second, for a beginner and for a good farmer.
- The test asks the right question and no less than before; the input that failed is a test of its own.

**Out (do not do):**
- Any change of the farm's rules, unless a field with seed is passed by.

## Implementation steps

1. Play the input again and look at each second around the failure.
2. Measure every stretch a planned field stands empty, over many inputs.
3. Mend what is wrong.

Estimated size: about 150 changed lines (tests, this file).

## Acceptance criteria

- [x] The cause is known and measured.
- [x] The test fails when sowing is left out, or a crop's seed isn't found.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the input that failed.
- Property: the soil's bounds, and no planned field empty for longer than its sowing takes.

## Completion notes

- **The cause is the test.** It looked once every eight hours. In the input that failed a field is ripe two seconds before
  the last look and harvested in the very second of it; its sowing is the job in hand and done four seconds later.
- **Measured** over 300 inputs each for a farmer of 1, 20 and 80, second by second (932 days of planned field each): a field
  stands empty for 0.19%, 0.18% and 0.17% of the time, mostly 3 or 4 seconds at once, at the longest 49, 23 and 12. A long one
  is a sowing that missed, or another field's job before it. No field ever stood empty without its sowing due. So the
  rules stay as they are.
- **The test now** looks at every minute: the soil's bounds, that the work goes on, that an empty field has its sowing due
  (seed for it is found), and that no field was empty for a whole minute. It draws oats and rye too, which it left out:
  the numbers it drew were two field crops and two of the garden, which a field refuses.
- **Tests**: `a_field_just_harvested_is_sown_next` keeps the input. The property passed for 3,000
  inputs, 18 minutes of them. It fails with sowing left out for five minutes of every ten, and with one crop's seed not found.
- The game is unchanged.
