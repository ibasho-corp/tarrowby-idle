---
id: "0615"
title: Whatever is needed leads to where it is had
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0615 — Whatever is needed leads to where it is had

## Context

The next pen asked for 24 nails with 2 held, and nothing on it could be clicked. Seven pages
each painted their needs in their own way, five with a link and only while something
lacked, two with none.

## Nick input

`None.` His notes on demo 17 say what he wants.

## Scope

**In:**
- One view (`NeedView`), one widget (`Kit::need`) and one hit (`NEED`) for whatever a page asks for:
  materials, tools, stations, cures, levels.
- Every page uses it; the shell alone follows the link.

**Out (do not do):**
- What the pages ask for.

## Acceptance criteria

- [x] A need leads to its source whether it lacks or not, on every page.
- [x] The line that says why something can't be done leads to what ends it.
- [x] A link brings what it is for in sight: picked, or lit in the grid.
- [x] A page that says a material lacks, or counts what is held of it, with no link fails a test.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: `whatever_is_needed_leads_to_where_it_is_had` (every page, tab,
  recipe and what two clicks show, in about 60 worlds), `a_link_goes_to_a_page_that_has_the_thing`.
- Unit: `pages::need`.

## Completion notes

- Had no link before: the next pen and widening one, hay, a new field and bed, seed in the list of
  crops, compost, bait and arrows on cards, the quiver in fights, the medicine bag, out of fuel,
  the tool of a recipe, a pan or pot Discover asks for, a shop's level, why work stopped (header).
- The hit's item says what is wanted, not its place in a list, so no page counts its hits.
- `serde_json` is a test's dependency now, to walk every view as plain data; it was in the lock file.
- Found by the review: notices of what ran out or can't be done, a station out of fuel in the away
  report, no food and no weapon in fights (food led to an empty pantry), the grove's cuttings, and a
  room of a station that waits for a level. The check now reads a level another page raises, and any words
  that say there is none ("Cuttings: 0"), and looks at worlds with an empty bank.
  `TARROWBY_SAVE=<path>` puts a save among them.
- Tests: `a_notice_of_what_is_out_leads_to_where_it_is_had`, `a_fighter_with_nothing_is_led_to_food_and_a_weapon`,
  and `it::modal` for a click on a notice and on the away report's line.
