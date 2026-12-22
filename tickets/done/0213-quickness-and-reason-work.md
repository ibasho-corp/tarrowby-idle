---
id: "0213"
title: "Bug: Quickness and Reason give nothing"
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0213 — Bug: Quickness and Reason give nothing

## Context

The Character page promises quicker work for Quickness and surer work for
Reason, and nothing read either: the modifier fold waits for ticket T18. Only
Might, Finesse and Endurance (0212) had an effect. Nick, 2026-12-21: "go for
it".

## Nick input

None. The numbers are the design's (`docs/design/skills.md` §7).

## Scope

**In:** a characteristic's `Speed` and `Chance` reach the plan of an action,
and `SwingSpeed` the character's swing.

**Out (do not do):** the general fold with its breakdown, and every other
source of modifiers (T18). Reason's work-order slots (with work orders).

## Acceptance criteria

- [x] Ten points of Quickness make work 2% faster; the card shows it.
- [x] Ten points of Reason add 2% to the success chance of crafting.
- [x] The GDD needs no change: it already says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `a_characteristic_makes_the_work_it_reaches_quicker`,
  `a_characteristic_raises_the_chance_of_the_work_it_reaches`,
  `quickness_makes_the_swing_quicker`.

## Completion notes

Reason's bonus is written as points of chance (`Add("0.002")`), as the design
says it, where the file had a share of it. Faster work gives more items an
hour and the same skill an hour, as tools do. Attunement and Resolve still say
"Nothing yet": favor and enchanting don't exist.
