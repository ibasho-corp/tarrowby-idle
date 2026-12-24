---
id: "0351"
title: "The Farming page"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0350"]
nick_input: defaults in docs/design/farming.md §8
completed: 2026-12-23
---

# 0351 — The Farming page

## Scope

**In:** the page (`pages/plots.rs`, its painter), the list of crops, the crops' pictures and
the page's band by our scripts, the menu's mark, the toast, the away report's line, crops
named when a level opens them, and the page as an answer to where a plant is got.

**Out (do not do):** pictures of the ranch.

## Acceptance criteria

- [x] A crop is chosen, its seed bought, sown, tended and harvested by clicks alone.
- [x] What keeps a plot from its next job is said on its tile.
- [x] Digging up a field asks first.
- [x] The page draws on the public files alone.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/plots.rs`: the page by clicks, what the content owes the kitchen, a
  night on the fields with a full bank.
- `play.ron`: a field sown from the stall, a round that goes back to the work before.
