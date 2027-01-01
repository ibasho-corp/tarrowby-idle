---
id: "0777"
title: "Traps that keep their worth"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0777 — Traps that keep their worth

## Context

A spike trap (ticket 0737) took a fixed number of wounds, so the best one did next to
nothing to a creature of its own level. A net was as good as a jaw trap or better in
nearly every fight.

## Nick input

**Decision:** spikes take a share of the creature's health (2026-12-31).

## Scope

**In:**
- Spikes take a share of the creature's health, by quality, at most 30%. A great
  beast takes a tenth of that.
- Jaw traps slow a little more, so that they are the best in a long, hard fight.
- The menu says the wounds for the creature in view, all else the share.
- The lines on a creature in a trap, and in the log, name what misses.

**Out (do not do):**
- Nets, prices, and which fights a trap is for.

## Acceptance criteria

- [x] In real fights at 12, 38 and 78 each trap of that level takes a tenth off
      what a kill of a Fair and of a Hard creature costs, in time or in wounds (an iron net
      in the Hard one, 9%).
- [x] Nets keep off the most wounds in the Fair fights, jaws in the Hard ones, and spikes
      make the Hard ones the shortest.
- [x] Spikes shorten a great beast's fight far less than jaws, about as a net does.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/game/tests/traps.rs`: `each_trap_is_the_best_at_something`.
- `crates/rules/tests/traps.rs`: the share, its most, and a great beast's tenth.
- `crates/game/tests/it/traps.rs`: the words, on the sheets and for a creature.

## Completion notes

- First meant were 10, 15 and 20% at quality 50. With what a smith of 12 makes, 10% took
  4% off a hard kill, so iron is 18%. Steel is 21% and sky steel 24%, so that a
  better metal is clearly better.
- With those spikes, and wounds that heal by bands (0773), spikes beat jaws at everything
  in the Hard fights. So steel jaws slow by 26% and sky steel ones by 38% (22% and 25%
  before), the least that puts jaws first there again.
- A fight saved with a spike trap in it loads: what the trap did is still kept in wounds.
