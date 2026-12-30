---
id: "0749"
title: "A foe that is fought shows its own wounds"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0749 — A foe that is fought shows its own wounds

## Context

In a fight the foe's health seemed to stand still until its picture was clicked. The fight page tells of the creature
the pointer is over in the foe's place, unhurt. A click on a creature's row begins the fight and leaves the pointer
there, so the page went on to show the unhurt one over the foe that was fought.

## Nick input

`None.`

## Scope

- A creature that is fought, or that may come next in the fight, is not told of in the foe's place: the foe itself
  stands there, or the rest, the wait or the time left while dead.
- A creature that is not fought is still told of while the pointer is on it.

## Out of scope

What the page tells of a creature.

## Acceptance criteria

- [x] With no input for half a minute, every frame's wounds of both sides are those of the rules, wherever the pointer
      rests, and in a camp too (`crates/game/tests/it/combat.rs`).
- [x] A scenario in `play.ron`.
