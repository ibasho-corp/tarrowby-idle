---
id: "0218"
title: First finds, honest hints, skill an hour, and a drier pickaxe
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0413"]
nick_input: none
completed: 2026-12-22
---

# 0218 — First finds, honest hints, skill an hour, and a drier pickaxe

## Context

Nick, playing the demo: "I tried adding milk and it suggested oaks and linked
me to foraging", "why doesnt it show my skill / hr here" (the small cards),
"theres no way this is correct is it" (Worms: a worm at 2%), and "the +1 iron
ore sound sounds dumb like a clown horn".

## Nick input

None: fixes to what he decided.

## Scope

**In:** 15 easy dishes, so that all the trader sells for the kitchen leads to
one at once; a hint goes to what can be had soonest and names the level its
source waits for; the small cards say Skill / hr; the drops box lists what the
work always gives; the pickaxe and the knock under it have no note.

**Out (do not do):** recorded sounds; each work's own motion (0516).

## Acceptance criteria

- [x] Milk, eggs, fowl, mutton, pepper and raisins each lead a new player to a
  dish of cooking 8 or less.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- What a new player buys leads to a dish; the order of hints; the drops box.
