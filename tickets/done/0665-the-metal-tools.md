---
id: "0665"
title: The metal tools
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0663", "0664"]
nick_input: none
completed: 2026-12-25
---

# 0665 — The metal tools

## Context

The table and the rules are in `docs/design/smithing.md` §2 and `docs/design/quality.md` §4. The rules are built
(0663, 0664). There is no tool of these metals yet.

## Nick input

None: decided. Caskets hold bronze and steel tools, the jeweled one sky steel. Iron tools are named "Iron pickaxe".

## Scope

**In:** a tool of each kind the smith makes, in bronze, steel, hard silver, black bronze and sky steel, with its
heads, as templates over the five; recipes at the metal's rank plus the iron one's step, prices by lumps; a **Tools** tab on Smithing for these and the iron
ones; the iron tools' and heads' names with "Iron"; the caskets' tools; the test views.

**Out (do not do):** pictures (0666), the chooser (0667, 0668).

## Acceptance criteria

- [x] Every kind made in one metal is made in all six, and each can be made or found, by a test over the whole content.
- [x] The guide, the links and the demo's test find their recipes on the new tab.
- [x] An old save loads with nothing among its orphans.
- [x] No recipe pays more or less than the band of its level (`--example worth -- blacksmithing`).
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/metal_tools.rs`: the kinds and metals; `crates/game/tests/smithy.rs` and `upgrade.rs` stay green.

## Completion notes

- 23 items and 23 recipes, each in five metals. Needles, files, chisels and pans sell for less than the plan
  said: at three times the metal's worth they paid more than the band.
- Fitting a head is as hard as the metal's rank and 3, not 3 for all: work must be about as hard as the level it opens at.
- `tool.<kind>` came forward from 0668: with "Iron hatchet" as an item's name, "Needs a hatchet" had no name of its own.
- A carving knife's blade is a "knife blade": the longest name was cut in the list. On a recipe's sheet and in the
  steps of an upgrade a tool's long name is written small, or on two lines.
- In 20 hours of felling at the level its hatchet opens, each metal's logs sell for more than iron's: bronze 1.6%,
  steel 5.4%, hard silver 9.9%, black bronze 6.3%, sky steel 13.2%. `tests/metal_tools.rs` holds them above iron.
