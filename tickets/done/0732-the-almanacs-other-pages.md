---
id: "0732"
title: The Almanac's pages of all but items are full
type: feature
milestone: M6 Polish
model: opus-5.6 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0731"]
nick_input: none
completed: 2026-12-27
---

# 0732 — The Almanac's pages of all but items are full

## Context

Ticket 0731 made the Almanac a book. An item's page was full; the left page of a skill, a
creature, a crop or a place was nearly empty.

## Nick input

`None.` What the pages have is in `docs/design/ui.md`, *Other pages*.

## Scope

**In:**
- The facts of each kind of page (`pages/almanac/facts.rs`), from the content and the
  functions the game's own pages go by.
- Characteristics have pages. A camp's defenders and chests have pages.
- A skill's work goes by level, with what comes next.
- The left page has the facts and the short lists; what doesn't fit goes to the right.

**Out:** the buttons on other pages that open the Almanac.

## Acceptance criteria

- [x] Every page of every kind is written, leads nowhere dead and is led back to
      (`tests/almanac.rs`).
- [x] No page tells of a dish to discover.
- [x] Every page is written within 1 ms.
- [x] A skill's page has only its own work, and says the level alone; work that asks for
      some of another skill says so on its own page.
- [x] An animal's work is what the rules do with it, tested for every kind.
- [x] Work that needs a fire (0730) names any log as its fuel, and the page of any log lists
      that work under Fuel For.
- [x] A creature's lines say whose damage and against what, its weakness first.
- [x] A skill has the menu's picture everywhere.
- [x] No number is alone on a line, and no time has an empty second unit.
- [x] A frame of a skill, a place and a shop is within 4 ms (`examples/speed.rs`).

## Test plan

`tests/almanac.rs`, `almanac::`, `names::`, `fits::`, `pages::` and `closed::` of `it`.
