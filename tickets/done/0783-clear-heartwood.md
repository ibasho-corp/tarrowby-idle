---
id: "0783"
title: "Clear heartwood"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0765"]
nick_input: none
completed: 2027-01-01
---

# 0783 — Clear heartwood

## Context

A sure material makes a thing Rare for certain (ticket 0765). Pure seams give the one for metal (ticket 0782);
nothing gave one for wood.

## Nick input

**Decision:** Forestry gives the one for wood, from the grove's old trees (2026-12-31).

## Scope

**In:**
- An old tree tended three times may also give one clear heartwood. Ordinary heartwood stays as it is.
- The chance is the tree's age when old, of one time in the content (`clear` of a `tree`), for every wood.
- The Grove tab: what a tree felled old gives, or that it must be tended three times. Each line leads to the
  material's page.
- `docs/design/wood.md` section 3. `SAVE_VERSION` stays: nothing new is saved.

**Out (do not do):**
- The bank's sheet, the workbench's strap, Almanac pages and find notices of sure materials.
- What a clear heartwood is worth beside other work.

## Acceptance criteria

- [x] None from a tree that is not old, or was not tended three times.
- [x] It is a Rare unit, and comes with a full bank.
- [x] One takes about 3, 1.5 and 1 days at Forestry 1, 40 and 80, with every place full of old trees.
- [x] Away and live bring the same.
- [x] Saves with heartwood and growing trees load as they were.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/rules/tests/wood.rs`: which trees give one, the chance, a full bank, away and over a save, an older save.
- `crates/game/src/pages/grove.rs`: what a place says in each state; `tests/it/wood.rs`: its link.
- `crates/game/tests/clear_heartwood.rs`: the days for one, in the game's own content.

## Completion notes

- Measured over 600 days, the grove seen to every half hour: 3.05 days at Forestry 1, 1.50 and 1.55 at 40 (two woods),
  0.97 at 80.
- The round makes up a tending that was missed before it fells a tree, so a tree felled old was always tended three
  times. The card's line tells what is still to do.
- The leaves and the bar of a place moved into its picture, which is a little narrower, to make room for two lines.
- The five finest woods had no kind a sure material could stand for, so they have one now (`fine_wood`), which no
  recipe takes.
