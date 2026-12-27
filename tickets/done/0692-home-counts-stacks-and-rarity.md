---
id: "0692"
title: "Things at home may be stacks, and their rarity counts"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0692 — Things at home may be stacks, and their rarity counts

## Context

`crates/rules/src/home.rs` counts single things only, and doesn't read their rarity: a fabled chair gives what a plain one
does. Plates, teapots and vases (0693) are stacks, and stay stacks: as single things each would take a bank slot.

## Nick input

None.

## Scope

**In:**
- A stack whose item has a `home` part counts once in its spot, at its best unit's quality, locked or not.
- For every thing at home: one step of ten more for Rare, two for Masterwork, three for Fabled.
- The pages that read what stands at home, and the in-use role.

**Out (do not do):**
- The new things at home and `Lasts` (0693).

## Implementation steps

1. `home::best` and `home::stand` answer with a `Holding`.
2. The rarity's steps in the rarity tuning.
3. The readers: the yard, the goods and upgrade pages, the in-use role.

Estimated size: about 500 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] A stack and a single thing in the same spot: the better one stands.
- [x] Every thing at home gives more when it is rarer, and the page shows the number the rules use.
- [x] A world whose home things are all plain is as it was.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: a stack in a spot, a locked one, a rare one; a stack and an instance in the same spot.
- Over the whole content: `every_home_thing_gains_by_rarity`.

## Completion notes

- **The rule**: a thing at home counts once for each whole ten of its quality, and one, two or three times more when it
  is Rare, Masterwork or Fabled (`home` in `tuning/rarity.ron`, `home::times`). Thirteen times is the most. A chest's
  slots stay as they are.
- **One answer.** `home::best` and `home::stand` give an `AtHome`: which stack or single thing, its item, quality, rarity
  and times. The rules, the yard and the workbench read it; the page no longer works the tens out by itself. The
  bank's sheet asks the same `home::times`.
- **A stack** counts by its best unit, and so does its "At home" line in the bank, whose quality is the average. "Sell
  lower" leaves that unit while the stack is in use at home. The loader refuses a stack that adds bank slots. A stack that
  takes the place of another is told of the first time, as arrows are. No content has one yet (0693).
- **The pages.** A rare thing's sheet says "Counts as 10 quality more at home." (20, 30), where it said only that it
  sells for more, and "At home" has the number with it. The yard names it with its rarity. A share under 10%
  has a second decimal where there is one: the stool goes up by 0.05%, and 0.30% and 0.35% read the same before.
- **Old saves**: nothing new is stored. A rare thing at home gives more at once; with plain ones the world plays the same,
  step by step.
- A debug channel, `cheat_homestead_rare`, and four pictures of the gallery.
