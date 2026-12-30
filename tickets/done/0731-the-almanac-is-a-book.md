---
id: "0731"
title: The Almanac is a book to read
type: feature
milestone: M6 Polish
model: opus-5.6 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0729"]
nick_input: none
completed: 2026-12-27
---

# 0731 — The Almanac is a book to read

## Context

Ticket 0729 made every page of the Almanac as plain data. This is its second part: the
page in the menu that shows them.

## Nick input

`None.` What the screen has is in `docs/design/ui.md`, *Other pages*.

## Scope

**In:**
- "Almanac" among the menu's fixed pages: an open book, its chapters, a page for a thing.
- Back, Forward, Contents, the way here with a click on each step, and the search.
- Long lists by skill, the first few and "Show All"; "Go There" to the real work or shop.
- A way in from anywhere: `Intent::Almanac(Entry)`, or a hit of `widget::ALMANAC`.

**Out (do not do):**
- The buttons on items and recipes of other pages; fuller pages of skills, creatures,
  crops and places. Each is a part of its own.
- The mouse's back button: the engine tells only of the left, right and middle ones.

## Implementation steps

1. `pages/almanac/book.rs`: where the book is open, the way there, the view, kept until
   the player turns a page or the world has moved on.
2. `skin/glyph/almanac.rs`: the book, its blocks measured once a page.
3. The page's place in the menu, its intent, its search.

## Acceptance criteria

- [x] Ten clicks go ten pages deep, and ten Backs come out again.
- [x] A page is found scrolled as it was left.
- [x] No dish to discover is named in a search or a chapter.
- [x] Every page is drawn with its words whole.
- [x] An open page is not written again for each frame.

## Tests

`tests/it/almanac.rs`; two scenarios in `play.ron`; the pictures `almanac*` of
`scripts/gallery.sh`.
