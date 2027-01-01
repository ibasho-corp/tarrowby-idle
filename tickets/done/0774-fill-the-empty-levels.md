---
id: "0774"
title: "Fill the empty levels"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0774 — Fill the empty levels

## Context

Ticket 0763 counts where a skill has nothing new for more than 12 levels, and named nine such stretches.

## Nick input

None. What fills them is decided: the additions and moves below, all but the larger ship.

## Scope

**In:**
- Prospecting: the search for hollowgold at 68, a search for star sapphires at 80.
- Bowcraft: a cedar arrow at 58. Digging: the lake bed at 92, with a dredge. Archery: bison at 94.
- Moved: skyiron to Mining 68, the stone road to the trader to Roadbuilding 88.

**Out (do not do):**
- A larger ship, its rudder and helm, and the fish it reaches (after 1.0).
- Pure seams at Prospecting 92 (the ticket of the special materials).

## Implementation steps

1. The content, words and pictures in the private files.
2. The list of long stretches in `crates/game/tests/ladders.rs`, the glyphs, `docs/design/`.

Estimated size: about 200 changed lines.

## Acceptance criteria

- [x] No skill goes more than 12 levels with nothing new, but for the stretches named.
- [x] Each new thing has a name, a description, a picture, a price, a source and a use or a sale.
- [x] The ticket changes no game system: the design document has only a level corrected.

## Tests required

- `crates/game/tests/ladders.rs`: the list of long stretches, shorter by five.
- `crates/game/tests/ladders.rs`: what each new thing opens at, what it asks for and gives.

## Completion notes

- Left: Boatbuilding 60 to 74 and 74 to 99, Butchering, Prospecting 80 to 99.
- The dredge is one tool, in steel alone (Blacksmithing 70). The coaster has to be built to use it.
- A star sapphire is cut (Jewelry making 80) and sold; no ring holds one.
- The cedar arrow does a little more damage instead of helping the aim.
