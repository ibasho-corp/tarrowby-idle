---
id: "0383"
title: Links without boxes and lines
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0380"]
nick_input: none
completed: 2026-12-23
---

# 0383 — Links without boxes and lines

## Context

Nick, after demo 14: "not a big fan of the style of highlighting for links in
the game".

## Nick input

None. Default he may change: plain words with a small arrow after them.

## Scope

**In:** every word that is a click: ink like the words round it, an arrow
after it, no line and no box; the whole row is the click and lights under the
pointer; what is missing has a mark on its tray and the word Missing, not only
a colour.

**Out (do not do):** the buttons, which look like buttons.

## Acceptance criteria

- [x] No page paints a line under words.
- [x] A missing need is told without colour.
- [x] Every page with a link was drawn and looked at.
- [x] All gates in the `run-gates` skill pass.
