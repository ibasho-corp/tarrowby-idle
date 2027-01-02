---
id: "0791"
title: "Ancient trees"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0783", "0786", "0788"]
nick_input: done
completed: 2027-01-01
---

# 0791 — Ancient trees

## Context

Clear heartwood makes a wooden thing Rare for certain (ticket 0783). Any old tree could give it, from Forestry 1, while
the pure lump for metal waits for Prospecting 92.

## Nick input

Decided: the sure materials of wood and leather wait for level 92 too, and something new opens there that brings them,
as pure seams do for metal. The numbers are ours, to tune.

## Scope

- From Forestry 92 a tree can go one stage past old: ancient, at six times its growing time. Only an ancient tree that
  was tended four times may give clear heartwood. An old tree gives what it gave, without it.
- The words on a place that say when its tree is felled have a third turn: grown, old, ancient. Below 92 the place shows
  it with a padlock and its level. What was chosen before stays.
- An ancient tree is the old one's picture from nearer and darker.
- The Almanac: the padlock on the page of clear heartwood, of each tree and of Rare Items, where the pure lump has its
  own now too.
- The save has one new field for a place, left out where it isn't set. `SAVE_VERSION` stays.
- `docs/design/wood.md` section 3, `docs/design/quality.md` section 7.

## Out of scope

Trails (the same change for leather). The price of anything.

## Acceptance criteria

- [x] No clear heartwood below Forestry 92, nor from an old tree.
- [x] About one a day at 92 with every place on ancient trees, whatever the wood, for fewer logs an hour.
- [x] Nobody's grove changes by itself: a place keeps its choice, and trees and clear heartwood in a save stay.
- [x] Away and live bring the same.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests

- `crates/rules/tests/wood.rs`: the stage, the lock, the fourth tending, the chance, away and over a save, an older save.
- `crates/game/src/pages/grove.rs`: what a place says and what a click on its words does; `tests/it/wood.rs`: by clicks.
- `crates/game/tests/clear_heartwood.rs`: the days for one and the logs, in the game's own content, and none at 91.
- `crates/game/tests/almanac_rares.rs`: the padlocks.
- `play.ron`: "a place says when its trees can become ancient", "an ancient tree stands in the grove".
- `scripts/gallery.sh`: `grove-ancient`.

## Completion notes

- Measured over 600 days, the grove seen to every half hour: 0.97 days for one with stillwood and hornbeam, 1.03 with
  birch, for 66% of the logs of old trees.
- A tree left standing past its time becomes ancient too, whatever was chosen, as one left standing became old before.
- "Tend 3 times for heartwood" is "Tend 3× for heartwood" now, so that it has one line and the padlock the next.
- The padlock's line covered the second line of a long heartwood name, which only the test's longest names bring. Three
  lines stand closer on such a place now, and the words under them a little lower. All other places look as before.
