---
id: "0734"
title: A book on every picture opens the Almanac
type: feature
milestone: M6 Polish
model: opus-5.6 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0732"]
nick_input: none
completed: 2026-12-27
---

# 0734 — A book on every picture opens the Almanac

## Context

Tickets 0731 and 0732 made the Almanac. It was only reached by the menu: who looked at a
thing on a page had to search for it by name.

## Nick input

`None.` Where the book is and what it does is in `docs/design/ui.md`, the row Almanac.

## Scope

**In:**
- `Kit::book`: one small book at the top left corner of a thing's picture, or after its name.
  A picture under 48 pixels is the button itself.
- `IconRef::book` says which page a picture's book opens; `pages/almanac/links.rs` says which
  page a thing or a piece of work has, and none for a dish to discover.
- The trail begins with the page of the game the book was opened from
  (`pages/almanac/left.rs`), and leads back to it as it was.

**Out:** the list rows of the bank, the menu and the log; what a click on a material does.

## Acceptance criteria

- [x] Every book on every page and tab opens the page of its thing, and the trail's first
      step leads back to the page as it was.
- [x] The sheet of every recipe and of every thing held has its book.
- [x] No book on a dish to discover, over all items and all work.
- [x] A material still leads to where it is had.
- [x] Work that runs goes on.
- [x] Every page fits with its books, in every world of `fits::`.

## Test plan

`links::`, `almanac::`, `fits::` of `it`, `tests/almanac.rs`, three scenarios in `play.ron`.
