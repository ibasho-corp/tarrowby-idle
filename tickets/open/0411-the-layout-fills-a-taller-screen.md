---
id: "0411"
title: The layout fills a 16:10 screen, with no bars above and below
type: feature
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: blocked
blocked_by: ["0410", "engine#2376"]
nick_input: none
completed:
---

# 0411 — The layout fills a 16:10 screen, with no bars above and below

## Context

The game is 16:9. On a 16:10 screen (many laptops, the Steam Deck) it has
bars above and below. Nick, 2026-12-21: "def worth doing", before the Steam
release. Engine ticket 2376 (still open at the pin of 2026-12-24) lets a console grow by whole cells to the
window's shape: 1280 × 720 (160 × 45 cells) becomes 1280 × 800 (160 × 50).

## Nick input

None.

## Scope

**In:**
- The game says how far its console may grow: 45 to 50 rows, the columns kept.
- The shell and every page use the extra rows (more list, more bank slots),
  and the title's and the pages' painted scenes cover them.
- The gallery and the size tests run at both heights.

**Out (do not do):**
- Ultrawide screens, and phones.

Estimated size: about 800 changed lines.

## Acceptance criteria

- [ ] At 1280 × 800 and 2560 × 1600 no page has bars or an empty strip.
- [ ] At 16:9 every page looks as it did.
- [ ] The GDD needs no change: no game system changes.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- The layout's tests at 45 and 50 rows; the gallery's pictures at both.

## Completion notes

*(Filled in by the session that completes the ticket.)*
