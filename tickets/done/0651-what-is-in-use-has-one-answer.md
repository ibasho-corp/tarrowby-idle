---
id: "0651"
title: What is in use has one answer, and a notice when it changes
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0651 — What is in use has one answer, and a notice when it changes

## Context

The game works with the best tool owned, and with the best clothes, bow, bed and home things. Only the Tools
page said which. A player who found a better hatchet in a casket could not tell that it was used.

## Nick input

None: asked for by the owner after demo 17.

## Scope

**In:** `rules::in_use`: whether a thing is in use, for what, and what is used in its place, over everything the game
picks by itself; `Event::TookOver`, said once when something that came in or got better takes the place of another;
its toast, its line of the Log and its list in the away report, each with a click to the thing.

**Out (do not do):** changing what the game picks.

## Acceptance criteria

- [x] Making, upgrading, buying, a gift, a casket and a wish each tell of it once, live and away alike.
- [x] Nothing is said of the first of its kind, a poorer one, the one in use getting better, or a sale.
- [x] The GDD says it (`01-skills-and-quality.md`).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/in_use.rs`: every way of getting one; every kind of thing with a role.

## Completion notes

What was in use before is worked out again without what came in, so wear and repairs say nothing. Tools and Arms picked
their best by quality alone, without the rarity's help the rules count: they ask the rules now.
