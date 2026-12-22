---
id: "0506"
title: The skill pages in the look
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0505"]
nick_input: none
completed: 2026-12-21
---

# 0506 — The skill pages in the look

## Context

The shell is in the look of [`look.md`](../../docs/design/look.md) (0504,
0505), but the cards and the workbench, where the game is played, still
print in the console's font. Nick: "I want it to look beautiful"
(2026-12-21).

## Nick input

`None.` The look is a proposal he confirms or changes in his own time, from
the pictures.

## Scope

**In:**
- The Cards and Workbench painters, drawn with the kit.
- A painted place for each gathering action of the slice.
- What runs moves; the chance and the quality read at a glance; a locked
  card makes its action wanted.
- The views' fields the painters need, each from `Sim::plan`.

**Out (do not do):**
- The rules, the shell and the other pages.
- An icon for each material.

## Acceptance criteria

- [x] Every page and state of the gallery's skill pages is in the look, and
  reads without the private files.
- [x] The running action moves, from the time alone.
- [x] A locked card shows how far the skill is toward it.
- [x] More cards than the slice has still fit and scroll.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the grid's places, the swing, a picture's cut, the way to a level.
- Integration: the views' goldens; a `play.ron` scenario on a locked card.

## Completion notes

Done as scoped.

- `private/docs/look/cards.py` draws the seven places (three woods, four
  veins) with `kit.py`'s brushes. An action without one shows a stretch of
  its page's band, at twice the pixels on a tall card.
- A gain on a card has two decimals; the head has all six (`look.md`).
- The view keeps the fields scripts read; `ql_story`, `ql_why`, `tool` and
  an input's `text` are gone, since each part is drawn in its own place.

Left out, for its own ticket: every log shares one icon, and so does every
ore, lump and plank, so only the picture and the name tell iron from copper.

GDD: no system change.

### For the next playtest

- A tall card shows three or four actions; past four, cards are low, and
  eight show at once.
- The tool falls about every second, whatever an attempt's length is.
