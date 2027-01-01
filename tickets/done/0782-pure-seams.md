---
id: "0782"
title: "Pure seams"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0765"]
nick_input: none
completed: 2026-12-31
---

# 0782 — Pure seams

## Context

A sure material makes a thing Rare for certain (ticket 0765), but nothing gave one yet. Prospecting has no new
search after level 68.

## Nick input

**Decision:** Prospecting gives the one for metal: a pure seam, whose lump makes what is made of it Rare or better.
They come from Prospecting 92 (2026-12-31).

## Scope

**In:**
- A searched vein of metal may be a pure seam: its last ore also gives one pure lump.
- The level, the wait and the best chance are tuning (`Seams`). Without the private files there are none.
- The Mining page: the chance on a search's card, or the level they come from; an open seam is marked.
- The save keeps whether a vein is one; veins of older saves are not. `SAVE_VERSION` stays.
- `docs/design/progression.md` §8.

**Out (do not do):**
- The bank's sheet, the workbench's strap, Almanac pages and find notices of sure materials.
- What a pure lump is worth to a smith beside other work.

## Acceptance criteria

- [x] No pure seam below the level, at the rock face, or of stone or coal.
- [x] One lump comes, with the last ore, also with a full bank, and it is a Rare unit.
- [x] One lump takes about 8 hours of searching and mining at 92, and about 7 at 99.
- [x] Away and live bring the same.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/rules/tests/veins.rs`: where seams come, the chance, the lump, away, and a save in mid-seam.
- `crates/game/src/pages/veins.rs`: the cards below the level, with a chance, and of an open seam.

## Completion notes

- Measured with the `veins` example, 1,600 hours an ore, skills held: at 92 about 8 hours a lump for most metals
  (7.8 to 8.5; tin and dawnsilver near 10, hollowgold 12, whose veins are hard to find and mine at that level), at 99
  6.7 to 8.3.
- The wait in the tuning (22 and 19 hours) counts the work without tools or skill, so it is longer than the hours played.
- The chance on a card is the mean over the sizes the next vein may have.
- The lump has the quality of the last ore, and a lucky moment never falls on it.
- What gives a thing (`Givers`) names the searches, at the chance of a first vein at the start level, so links lead
  there.
