---
id: "0512"
title: What the second critics saw
type: tuning
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0511"]
nick_input: none
completed: 2026-12-21
---

# 0512 — What the second critics saw

## Context

Three critics (an art director, a first-time player and an originality
check) went through the gallery again after ticket 0511 and listed what still
breaks it: a display face whose 1 reads as a capital I, a weapon list kept
whole from the game this one is inspired by, gains drawn over a bar, pages
that are mostly empty leather, and bank slots that say too much at once.
Nick's goal is a demo that is playable and beautiful
([`look.md`](../../docs/design/look.md)).

## Nick input

`None.` The new names of the weapon and fighting skills and the
characteristics' starting number are the agent's proposals, as the ones they
replace were ([`naming.md`](../../docs/design/naming.md),
[`skills.md`](../../docs/design/skills.md)); ids and saves don't change, so
both stay his to change.

## Scope

**In:**
- The critics' findings, worst first.

**Out (do not do):**
- New content (a recipe, a creature, an item) to fill a page.
- The names of the skills the demo can't show yet (smithing's and cooking's
  families): the open part of `naming.md` §2.

## Implementation steps

1. Lining figures in the display face, by script.
2. The Arms, Tools and Skill tree pages: tiles beside a sheet of the skill
   picked, and what comes next, dim.
3. The bank's slots, the cards, the workbench, the fight, the guide, the
   toasts, the away report, the shop.
4. In the private repository, by script: the fighter's axe, the creatures'
   faces, the title's birches, the tool roll.
5. The gallery, before and after.

Estimated size: about 1,300 production lines, 2,700 changed.

## Acceptance criteria

- [x] No display figure reads as a letter: 0 to 9 are lining and one width in
  every display atlas.
- [x] The arms the player reads are our own set; no skill id changed.
- [x] A gain never crosses the skill's bar.
- [x] Arms, Tools and the Skill tree fill their page on a new save, and say
  where each skill rises.
- [x] A slot's count reads over any icon; what is new is a corner, never on a
  whole bank.
- [x] The guide's light stays in its row, and never asks for a recipe that is
  locked.
- [x] No recipe name is cut.
- [x] A line that takes any log counts and names any log.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the figures' widths, the toasts' queue, the guide at a locked goal,
  the input that takes a tag, the names' lengths.
- Integration: a skill picked on a sheet and the way to where it rises.
- Scenario: a skill's sheet names the page it rises on.

## Completion notes

Every finding was taken up. Where one was met another way, or in part:

- **The forge's short list**: the content has three things to smelt, so there
  is no locked recipe to show under them. The space says what the picked thing
  goes into, a click away; copper goes into nothing yet, so its stays blank.
- **The bank's green corner** is never shown on more than half of what is held.
- **Many skills at once** (the `arms-all` picture, a cheat): past what two
  columns hold, the lines take the whole page and there is no sheet. A sheet of
  every arm used to drop the last group; it doesn't now.
- **The opening's test** plays one seed, and its promise of something new every
  minute leans on that seed: with a player who goes back to the crate three
  seconds after it opens, a minute without news turned up (minute 6 or 8, by the
  attempt). The test's player is the one it had. Worth its own ticket if the
  opening is tuned (0603).

GDD: parts 01, 03, 05 and 06 updated.

### For the next playtest

- Are these the names (open question Q20)? Hand axe, Broadaxe, Greataxe,
  Greatsword; Bludgeon, Maul, Sledge, Cudgel; Pike; Skinning knife; the six
  shields; Footwork, Onslaught, Guard, Bare hands, Shield blows, Goading.
- The characteristics start at 10 in place of the source game's 19.5 (Q21), their
  curves moved by as much: nothing is faster or slower. A world begun before
  keeps its 19.5, and so a head start.
- Does the guide's arrow in the sidebar draw the eye enough?
- Two notices at once, the rest waiting: is a broken tool seen in time?
