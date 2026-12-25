---
id: "0611"
title: No word or price leaves its box, on any page
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0611 — No word or price leaves its box, on any page

## Context

The price buttons of a hen and a rooster lay over each other on the ranch. The
page painted the price itself, over a button that had measured no words.

## Nick input

`None.`

## Scope

**In:**
- One place that measures words, prices and buttons (`skin/measure.rs`), used by the
  kit's buttons, facts, prices, straps, menus and rows of buttons.
- What a frame lays where, kept for a test (`skin/laid.rs`).
- A test over every picture of the gallery and every page with its things picked, as
  they are and with the longest names and the dearest prices.
- Everything it finds.

**Out (do not do):**
- Names cut with an ellipsis in a narrow list, where the sheet has them whole.

## Acceptance criteria

- [x] The test fails on the old ranch page and passes now.
- [x] A button's label is written smaller, then its price under it, before it is cut.
- [x] The GDD part this changes is updated (none: it has no word on it).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Integration: `tests/it/fits.rs`.

## Completion notes

Found and mended besides the ranch: a find's card under a notice; the farm's facts and
the pantry's, too close together; a meal's line under the trays of rare material; the
names of skills over a fight's straps; a foe's name over its condition; a menu
narrower than its words; the bar over the guide's last line.

The review found the window of a great beast beaten in no picture, with a line on its
first tray, and some twenty lines of the game cut short: the grove's notes, a card's
name, a long line of the log, what clothes help, what a recipe takes, a report's line.
Now each kind of window must have a picture, only the kit may draw letters, and a word
that is cut fails the test on any panel, but for a recipe's name in its list, whose
hint says it whole.

`TARROWBY_GALLERY=all` looks at four times as many things on each page, and waits as
long as the gallery does.
