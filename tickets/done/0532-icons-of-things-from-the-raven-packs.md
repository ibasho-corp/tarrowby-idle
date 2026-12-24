---
id: "0532"
title: Icons of things from the Raven packs
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0502"]
nick_input: none
completed: 2026-12-23
---

# 0532 — Icons of things from the Raven packs

## Context

Metal goods, cloth, leather, gems, pottery and remedies had icons our scripts drew,
while the bought packs have most of them.

## Nick input

Decided (2026-12-23): bought icons wherever they fit, except herbs, ores and any set that gets hard to tell apart.

## Scope

**In:** 309 icons change: bars of metal, most weapons, shields, mail and plate, rings, gems, cloth
and leather goods, hides, salves, dyes, tonics, pottery, bricks, lights, chests and
hunted animals. One shape takes a color for each metal, cloth or clay; a ring keeps the
color of its stone. The list is private `docs/art/raven_picks.py`: a line taken out
brings our drawing back.

**Out (do not do):** food, herbs, ores; pictures on cards and in motions.

## Acceptance criteria

- [x] Each family was looked at side by side in the bank at its true size.
- [x] No two items have one picture, checked as the sheet is built.
- [x] The registry and the private list of picks have the true counts.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The sheet's own check in private `docs/art/build_skin.py` (`alike`).

## Completion notes

Stay ours, though the pack has something near: logs and boards (the woods look alike in one
shape), necklaces (the stone is three pixels), banded armor, mitts and bracers (a bundle),
bows, arrows, clays, ashes, coals, blocks of stone, the maul and the sledge, and what the pack
shows as another thing. Of 1,781 icons, 487 are bought and 1,294 ours.
