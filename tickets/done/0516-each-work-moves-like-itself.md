---
id: "0516"
title: "Each work moves like itself"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0506"]
nick_input: resolved
completed: 2026-12-22
---

# 0516 — Each work moves like itself

## Context

Every page swung its tool's icon and threw chips, foraging too.

## Nick input

"when I start foraging ... I notice the foraging animation looks kinda dumb,
like mining the berries basically, somehow it would be good to show like a hand
picking stuff or something instead. keep the animations flavorful" and "make
the shovel animation move like a shovel would" (2026-12-22, after playing).

## Scope

**In:** a small scene for each kind of work, on the cards and the workbench;
the pictures it needs; every tool's working end on its work.

**Out (do not do):** the Discover tab's cooking, combat, sounds.

## Acceptance criteria

- [x] Every action of the real content has a motion that isn't the fallback.
- [x] Foraging is a hand that picks what the walk can find; no jolt, no chips.
- [x] The spade goes in blade first, is levered, and tosses what is dug.
- [x] Each motion comes round where it began and never leaves its window.
- [x] `docs/design/look.md`, *Motion*, says how they are.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `view/work.rs`: each action's motion. `skin/glyph/work/tests.rs`: each
  motion's ends, window and pictures, at every tick.

## Completion notes

- A scene is a list of bits worked out from the tick, then painted, so tests
  read the list without a picture.
- The props are the private files' `skin/props.png`, drawn by
  `docs/art/own_props.py` there, each placed by its middle. Without them a prop
  is its `prop.*` letter in `glyphs.ron`, and a tool its icon.
- A flung clod, crumbs, petals and juice are cut from the thing's own icon, so
  they have its colours.
- Smelting was in no list: it has a crucible and bellows.
- The pictures of `dig_dirt`, `dig_clay`, `dig_sand` and `dig_rock_salt` have a
  painted spade beside the moving one, and should lose it.
