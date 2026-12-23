---
id: "0322"
title: The Gear page
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0320"]
nick_input: none
completed: 2026-12-23
---

# 0322 — The Gear page

## Context

What is worn needs a place to be seen, chosen and added up.

## Nick input

None. What was assumed is listed for him in `docs/design/smithing.md` §9.

## Scope

**In:**
- a page in the Combat group: the character with its slots, what is owned for each, what it comes to
- *Wear or hold* in the Bank, *Armour* in a fight, a click on the character opens the page
- what gear does, in words, in one place for the Bank, a recipe and this page
- a guide goal finds its tab by its recipe, not by a number

**Out (do not do):**
- A button that wears the best of everything; outfits.

## Acceptance criteria

- [x] Putting on, taking off, two rings and a two-handed weapon by the mouse (`crates/game/tests/it/gear.rs`).
- [x] With a ring on each hand, a third takes the place of the one picked, whatever the other is worth.
- [x] No word of the page is cut short.
- [x] The GDD parts this changes are updated.
- [x] All gates in the `run-gates` skill pass.
