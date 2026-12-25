---
id: "0648"
title: Each thing in a full yard is seen
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0648 — Each thing in a full yard is seen

## Context

With everything built, the marble hearth hid part of the bed, the spinning wheel and the best
chest. The check asked for twelve dots of each thing, which a corner of it has.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** the hearth beside the house and the jar shelf up the slope behind it; the chest, the wheel, the
strongbox, the bench and the small chests moved in the house; a check of the pictures themselves.

**Out (do not do):** new drawings.

## Acceptance criteria

- [x] At least half of each thing is in sight, whichever grade it and the others are, scaffolds too.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/yard.rs`: `half_of_each_thing_is_in_sight_in_a_full_yard`.

## Completion notes

On the pictures before, the check names the workbench (33% in sight), the best chest (40%), a small
chest (36%), the cash box (47%) and the spinning wheel (49%). The bed was at 50%. The least now is 52%.
The tag of what the pointer is on keeps clear of the page's name, which the jar shelf now stands near.
