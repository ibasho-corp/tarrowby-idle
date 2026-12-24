---
id: "0330"
title: More places to fight, and butchery
type: feature
milestone: M2 systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-23
---

# 0330 — More places to fight, and butchery

## Context

Combat was one place with four creatures. The character fled at 70 wounds and
the fight ended, so a night away was a few minutes of fighting
(`docs/design/combat.md` §7, §10, §11).

## Nick input

None asked. Nick, 2026-12-23: a carving knife is for butchering and no weapon of
the Arms page. Defaults he may change: the character butchers between fights by
itself; food only speeds up healing in a rest; a full bank never ends a fight.

## Scope

**In:** stepping back, healing and going on; falling and going back; an easier foe
after three defeats; defense that grows with the fighting style; five more places
with 25 creatures; kinds of damage a creature takes more of; a club and a spear;
13 kinds of corpse, their cuts and the Butchery page; the path of places.

**Out (do not do):** great beasts, alphas, bounties and styles (0331); armour (its own
ticket); focus, stances and special moves.

## Acceptance criteria

- [x] Live, away, split and saved in between give the same world, with rests,
  cuts and falls in the span (`tests/hunt.rs`).
- [x] Every corpse is cut or still held; a miss keeps it.
- [x] A night against too hard a foe ends in a fight.
- [x] Saves from before load; a pelt saved single joins its stack.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

The carving knife is the butchering tool; no skinning knife was made. It is on
the Tools page now, and the Skinning knife skill waits on the Butchery page. Bots:
a fighter with the starting sword and no food reaches Fighting 10 in 1 h 10, 30
in 12 h, 50 in 2 days and 70 in 5 days, and is never idle at night.
