---
id: "0504"
title: The look and its kit of primitives
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0503"]
nick_input: none
completed: 2026-12-21
---

# 0504 — The look and its kit of primitives

## Context

Nick wants a demo that looks beautiful (2026-12-21). Three looks were drawn
as real frames of the game; [`look.md`](../../docs/design/look.md) records
the one proposed, with what was taken from the other two. Pages will be
repainted by several agents at once, so the shared layer comes first
([ADR-0013](../../docs/adr/0013-one-kit-of-primitives-in-pixels.md)).

## Nick input

`None.` The look is a proposal he confirms or changes in his own time, with
the pictures on the private pull request.

## Scope

**In:**
- `docs/design/look.md`; the palette, the letters, the distances.
- The kit: materials, frames, trays with rarity, quality's hallmark,
  buttons with hover and pressed, tabs, bars, sections, facts, scenes, the
  lamp, light, motion.
- The look's own art, by script, in the private repository.

**Out (do not do):**
- The shell in it (0505); the pages' bodies and the title, after that.
- The level-up moment, the lamp's fade, a reduced-motion setting.
- The scale mode at 1080p (ticket 0003).

## Acceptance criteria

- [x] `look.md` is written, and the kit's primitives are listed a line each
  in `skin/mod.rs`.
- [x] The kit draws the same places without the private files.
- [x] The GDD's line on the look is updated (private pull request).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the kit (parts, cut words, paragraphs, buttons held, every material
  without pictures), the kit file's errors, the letters, motion, contrast.

## Completion notes

Done as scoped. The painters that draw in cells get the new frames and bars
through the picture skin, with no change of their own.

The two fonts were made from copies already on the machine; ticket 0112
should compare them with the authors' own downloads before a release.

Two things found and not changed, each for its own ticket: the skill tree
reads as the source MMO's own list, and "QL" is its shorthand (look.md asks
for the word). Both are content and need Nick.

GDD: part 05 updated (private pull request).

### For the next playtest

- The look itself: warm and dark, copper and leather.
- Quality's top bands are copper and gold; rarity is a tray's rim.
