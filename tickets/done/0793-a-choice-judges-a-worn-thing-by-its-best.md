---
id: "0793"
title: "The random test of a choice judges a worn thing by its best quality"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: ["0735"]
nick_input: none
completed: 2027-01-01
---

# 0793 — The random test of a choice judges a worn thing by its best quality

## Context

`no_more_goes_than_was_chosen` (`crates/rules/tests/choice.rs`) failed at times. Its case: a thing worn from quality
14.00 to 13.99, chosen from 14 to 15. The rule sells it, since a worn thing goes by the best it had
(`docs/design/economy.md`), and the bank's page says the same. The test counted it at its worn quality, 13, and so
held that it wasn't chosen. The rule was right and the test wrong; the game doesn't change.

## Scope

- The test's count goes by the best quality of a thing, as a choice does. All its checks stay.
- The failing seed is kept in `crates/rules/tests/choice.proptest-regressions`.

## Out of scope

Any change to what a choice sells or bundles.

## Acceptance criteria

- [x] The kept seed passes, and so does a run of many more cases than usual.
- [x] A plain test has the case
      (`a_thing_worn_just_below_a_whole_point_goes_by_the_point_it_had`).
