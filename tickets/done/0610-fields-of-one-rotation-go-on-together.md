---
id: "0610"
title: Fields given one rotation go on together
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0610 — Fields given one rotation go on together

## Context

Nick planned a rotation by hand, gave it to all fields that grew barley, and did
the rounds: one field got the second crop, one the third, two barley again. He
expected the same crop in every field at each step.

The cause, seen in his save and played again from it: *Buy seed* bought one field's
sowing of each crop. The first field took the clover, the second found none and was
sown with the step after it, the others with their own barley. Each field then went
on from the crop it got, so they never came together again.

## Nick input

`None.` The rule is his: fields given one rotation go on together.

## Scope

**In:**
- A crop sown for want of seed counts as the step that was due.
- A rotation given to all fields starts at one step in all; one dug up waits there.
- The page says how much seed is missing for all of them, and *Buy seed* buys it.
- The same fault in other orders given to several things: hay for all troughs.

**Out (do not do):**
- What *Plan it for me* plans: each field may have its own.

## Acceptance criteria

- [x] Four fields given one rotation grow the same crop at every step for two laps.
- [x] With seed for one field, or none, all stay at one step, and a notice says what
  was sown instead.
- [x] Fields an older save has out of step go on together once it is loaded, and one
  click sets right those that got out of step later.
- [x] A field given the rotation of another by itself goes on with it.
- [x] Too little hay is shared out so that every trough lasts alike.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/seasons.rs`, `tests/ranch.rs`.
- Integration: `tests/it/plots.rs`.

## Completion notes

- `Growing::step` is new in the save, left out where there is none: an older save
  loads as it was.
- There is no order to several stations or roads at once: a load and a stretch are
  one station's and one road's.
