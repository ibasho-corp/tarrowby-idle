---
id: "0669"
title: Every metal is worth its tool
type: chore
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0665", "0668"]
nick_input: none
completed: 2026-12-25
---

# 0669 — Every metal is worth its tool

## Context

With the tools in the game, what each metal is worth has to be measured on the real content.

## Nick input

None.

## Scope

**In:** a table of what an hour brings with each metal at skill 25, 50 and 85, by a test; the bots' runs, and the
blacksmith's pace against the other crafts; the documents brought up to date.

**Out (do not do):** new effects.

## Acceptance criteria

- [x] Each metal beats iron of its quality in some work, and none is best in every kind of work at 50.
- [x] A new tool of the next metal doesn't beat an upgraded one of the last at once.
- [x] The bots that own no metal tool play as before; the blacksmith is within the bands of the other crafts.
- [x] `docs/design/smithing.md`, `quality.md` and `ui.md` and the GDD say what is built.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/metal_tools.rs`: the table; 12 hours away and live with all metals in use.

## Completion notes

- **The levels moved.** Hard silver, black bronze and sky steel tools, and bronze ones, opened before their metal could
  be made. The first tool of each is now at 8, 20, 42, 71 and 73 (was 4, 20, 40, 62 and 66). A test follows
  the whole chain, ores and stations included. Weapons and armor keep their levels. A scythe sells for 9 times the
  metal's worth, not 8: at the new levels two of them were under the band.
- **The table** is in `docs/design/smithing.md` §2. The least a metal's best kind of work gains is 2.6% (bronze at 85).
- **A new hatchet** is behind the last metal's upgraded one by the game's own pick and by what an hour of felling sells for.
- **The blacksmith bot** kept the best two of every single tool and head, in each metal, and spent 149,767 of the
  179,018 coins it made in 7 days on bank slots for them. It keeps two of a kind of tool now. Median of 8 seeds,
  without the metal tools and with them: level 30 in 1d02h and 1d12h, 50 in 4d01h and 4d02h, 60 in 5d02h and 5d13h;
  170,446 and 146,532 coins after 7 days. What is left comes from the bot's rule: it takes the recipe that
  teaches most an hour and doesn't count the time its lumps take. Tried with that time counted, it is at 60 in 3d12h
  with the metal tools and without them, so the tools cost no levels. They cost coins: 297,313 after 7 days, and
  398,128 without them. That rule changes the pace of most
  crafts, so it isn't in this ticket.
- Every other persona's levels and coins are the same with the metal tools as without them (4 seeds, 7 days).
- **From the review of the screens.** The window that picks a tool has two buttons on top, for the skill alone and for
  all work. From a skill's page it began with all work before; now it begins with the skill, where others use the tool too.
  The bank's "Use this" is "Use for all work", and opens the window where a skill has its own pick. "Clear filters" on the
  Tools tab goes back to the metal it begins with, which is the best one with half its recipes open. The metal
  chosen isn't kept over a restart, as none of the list's filters is.
