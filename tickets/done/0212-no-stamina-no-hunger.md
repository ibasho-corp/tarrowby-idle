---
id: "0212"
title: No stamina and no hunger; food only rewards
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0212 — No stamina and no hunger; food only rewards

## Context

Nick asked what the stamina bar did, after playing the first build. It paused
felling and mining for 2 minutes in about 16, and nothing the player did
changed that. His answer: "right reward for CCFP like Wurm has is a better
idea...... stamina, hunger, thirst prob not good" (2026-12-21).

## Nick input

None left: decided above. The numbers of the food bonuses are proposals in
`docs/design/food-and-cooking.md`, for when cooking is built.

## Scope

**In:** stamina, hunger, the forced rest and their meters out of the rules,
the content's shape, the bots, the saves and the screen; the design docs.

**Out (do not do):** the food bonus itself (T25, with cooking); faster healing
or longer meals from Endurance, open in `skills.md` §7.

## Acceptance criteria

- [x] Felling and mining run without a break until something else stops them.
- [x] A save from before loads, and one saved during a rest goes on working.
- [x] The GDD part this changes is updated in the private repository.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `a_save_that_rested_goes_on_working`; the golden saves written again.

## Completion notes

Endurance raises the time away that counts, 15 minutes a point (Nick:
"probably inc offline idle limit"); the Character page shows the limit.
Reason, Quickness and Attunement still wait for the modifiers (T18), as before. The private content
packs write `stamina` and `hunger` on their actions, which the loader now
refuses: they come out before that content is used.
