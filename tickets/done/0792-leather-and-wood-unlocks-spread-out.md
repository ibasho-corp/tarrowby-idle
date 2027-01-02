---
id: "0792"
title: "Leather and wood open a few things at a time"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0774"]
nick_input: done
completed: 2027-01-01
---

# 0792 — Leather and wood open a few things at a time

## Context

Two whole armors, dragonhide and scaled leather, opened side by side at Leatherworking 45 to 63. At 78 and at 92 the
wood skills opened several things at once, and level 92 is where special veins, trails and trees open.

## Nick input

Decided: the other leather and wood unlocks are spread out, so that not too many things open near each other.
Dragonhide becomes armor for the later dragons.

## Scope

- Levels, with difficulty to match (private files):
  - Leatherworking: dragonhide boots 61, gloves 65, bracers 74, cap 78, leggings 82, jacket 84; scaled cap 54; frame
    pack 67; thick cap 76, bracers 80, leggings 86, jerkin 88; saddle 94.
  - Woodcutting: Drift bay 83. Forestry: lantern sap 73, stillwood cones 85.
  - Carpentry: long table 41, cask 49, wagon 74, carved cabinet 95.
  - Bowcraft: lantern arrow 74, star arrow 85.
- A star arrow sells for 1.4c, not 1.3c: harder at its later level, it left Bowcraft too far behind at 90.
- A test: above level 35, no more than two things of these skills open within 3 levels, but for the crowds it names.

## Out of scope

Levels under 38, the woods' own levels (one number fells, plants and saws), the places of the grove and the tanning
pit, and the trails (their own ticket).

## Acceptance criteria

- [x] No crowd above level 35 but the one around the tanning pit's third place (`crates/game/tests/ladders.rs`).
- [x] Nothing opens before its parts, nor far too late, and no skill goes long with nothing new (the same file).
- [x] An old save at work that opens later now goes back to its last gathering and loses nothing (the same file).
- [x] The best work of each skill stays within the price limits (`crates/game/tests/prices.rs`).
- [x] `docs/design/` and the game design document say where dragonhide belongs.
