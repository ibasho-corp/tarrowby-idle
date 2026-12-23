---
id: "0526"
title: "Item lines say what a thing is for"
type: content
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0526 — Item lines say what a thing is for

## Context

The audit of 2026-12-22 read every item's line against `docs/design/naming.md`
§5. Many said where a thing grows, or what it is made from, and not what it is
for; some named one use of four, and a few promised a use the game hasn't.

## Nick input

None: the rules for item lines are his, 2026-12-21. The free tools were called
Basic in the shop's line and Crude on the item; they are Basic now.

## Scope

**In:** the lines of the public items, and of the private ones; the free tools'
names; the cards that put a tool together, named after the tool. In the private
repository also the recipes that made no sense: cold dishes, wines and ciders that
needed a fire, dishes that shared one mix, crabs and mussels taken as fish.

**Out (do not do):** ids, numbers of the public items, the icons.

## Acceptance criteria

- [x] Every line says a use that the game has today, in one or two plain sentences.
- [x] The free tools have one name and the line of the tool they stand in for.
- [x] No two recipes make their dish from the same things in the same pan.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- Tin and copper have a line of their own beside iron's, as no recipe forges them
  yet: a new metal in `metal.ron` needs its `item.lump_<metal>.about` too.
- The private commits are on the branch of the same name.
