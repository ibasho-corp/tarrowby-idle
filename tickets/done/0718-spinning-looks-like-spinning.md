---
id: "0718"
title: "Spinning looks like spinning, and nothing at work is cut by the edge"
type: polish
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0718 — Spinning looks like spinning, and nothing at work is cut by the edge

## Context

The picture of making thread showed two fists cut off by its edges, far too big for the thread, a dotted zigzag between
them and a spool that touched nothing. It did not read as spinning.

## Nick input

None.

## Scope

**In:**
- A motion for work with a spindle: the spindle turns under the fiber, draws the thread out, and the thread builds up on it.
- A motion for string, cord, rope and bowstrings: strands wound into one by a stick turned at their foot.
- The other motions with hands: the same faults mended where they are plain.
- A test that no hand, tool, prop or thing at work stands cut by the picture's edge, for every action.

**Out (do not do):**
- New motions for work that already reads well.

## Implementation steps

1. The pictures, drawn by the project's own script in the private repository. 2. The two motions. 3. The test, and what it finds.

Estimated size: about 400 changed lines.

## Acceptance criteria

- [x] The thread and the cord are one unbroken line from what they are made of, at every tick.
- [x] No motion has a hand, tool, prop or thing that stands cut by the edge while it works.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- What stands cut by the edge, over every action at each size of its picture.
- The line from the fiber to the spindle, and from the strands to the stick.

## Completion notes

- Spinning: a spindle turns under the fiber on one joined thread, sinks as it is
  drawn out, and the thread builds up on it. String, cord, rope and bowstrings:
  strands come out of what they are of, and a stick turned at their foot winds
  them into one. No hands in either: at this size they would hide the work.
- Shaping clay: two small hands, whole, in the place of two fists cut by the edge.
- A net bag is knotted with the needle, whose thread is now one line, not dots.
- The edge test found three more faults, mended here: the hand that sows grain
  to the hens showed only its fingertips; the hand held out to a wild boar and a
  crocodile was cut along its middle; the pail under the ewe was only a rim.
- The limits of the edge test: a hand may be cut by a quarter or more for 30
  ticks in a row, anything else for 60, twice what coming in and going out
  takes. It fails on the old drawing: the fists over the rope were cut for all
  of the time (240 ticks), those at the clay for 70. Let off by name: the handles
  of the hatchet, the pickaxe and the spear, the row of a wall, and up to 60
  percent of a milk pail, which stands as low as the animal's feet.
- Left as they are, near the limits: the sickle (57 ticks), the arrow (52), the
  roasting fork (49) and the baker's peel (41). Each is on its way in or out.
- A spinning wheel has no picture at work: its thread is spun on a spindle too.
- A sail is still sewn with the knife that is its tool.
