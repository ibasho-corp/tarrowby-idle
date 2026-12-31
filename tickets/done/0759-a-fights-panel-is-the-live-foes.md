---
id: "0759"
title: "A fight's panel is the live foe's"
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0759 — A fight's panel is the live foe's

## Context

A player saw a creature unhurt in the panel on the right of Combat while the
fight went on. The panel told of any creature the pointer was over in the
foe's place, also during a fight.

## What was done

- While a fight runs, its waits and its rest among it, the panel is the
  fight's. No hover or click puts another creature there.
- With no fight the pointer still tells of the creature under it.

## Acceptance criteria

- [x] With the pointer still on the row that is fought, on another row and off
      the list, the health drawn is the fight's over many frames.
- [x] The same in a great beast's fight, and on Places while it goes on.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
