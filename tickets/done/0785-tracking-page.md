---
id: "0785"
title: "The Tracking page"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0784"]
nick_input: done
completed: 2027-01-01
---

# 0785 — The Tracking page

## Context

Ticket 0784 has the rules of trails, but no page showed them, so nobody could start one.

## Nick input

Decided: Tracking is a gathering skill that ends in a prime hide (ticket 0784), and what the player can't use yet
is shown with a padlock.

## Scope

- The page Wayfaring is the Tracking page, in the menu from the start. Its one tab is Trails.
- A card for each trail, the shared one of the gathering pages, with its level, the signs found over a bar, the time
  left and the prime hide. Its list of drops has the hide and the small finds, and how many prime animals were found.
- A trail the player left shows its signs. One above the level has a padlock.
- Links to where a prime hide comes from lead to this page, and work that ends may go back to a trail.
- A bot that trains Tracking follows trails. The others leave them alone.

## Out of scope

The bank sheet, the workbench strap, the Almanac entries and the notices of the special materials. Balance.

## Acceptance criteria

- [x] A new player has the first trail open and the seven others with a padlock.
- [x] A click starts a trail; a trail left keeps its signs on its card; one that ends begins again and counts.
- [x] Work that ends says "Then back to: Acorn boar trail".
- [x] The casual and the crafting bot play the same with trails in the game and without.

## Tests

- `crates/game/tests/trails.rs`: the page for a new player, on the way, left, done, and the way back to a trail.
- `crates/game/tests/it/pages.rs`: the clicks. `crates/rules/src/bots.rs`: who follows a trail.
- `play.ron`: "finish a trail". `scripts/gallery.sh`: `tracking`, `tracking-trails`, `tracking-drops`.

## Completion notes

- The time left counts what the tries teach (`trail::forecast`, which plays them in lumps as the upgrade's forecast
  does). By today's odds alone a new player saw 9 hours on the first trail, which takes about 4.
- The bots other than Tracking's own had followed trails since ticket 0784, though it says they did not: three ways they
  pick work never asked. Now each of them leaves trails out.
- The page's id is `tracking`. The picture `page.wayfaring` stays: treasure maps use it.
