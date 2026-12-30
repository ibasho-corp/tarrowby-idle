---
id: "0750"
title: "Every work says when it ends and what comes then"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0750 — Every work says when it ends and what comes then

## Context

A recipe's sheet says when what it uses runs out (ticket 0708) and what goes on then (ticket 0741). Some work never
did: hunting with arrows, shoeing horses, the Upgrade tab, the rounds in the bar at the top. Nothing tested that new
work says it.

## Nick input

`None.` The rules are those of `docs/design/ui.md`, *When it stops* and *What goes on then*.

## Scope

- A card whose work can end says both in the slip beside it, while the pointer is on it. Shoeing horses counts its
  nails and iron.
- The Upgrade tab says what goes on when the quality is reached or something runs out.
- The bar at the top says what goes on then, where there is room, and nothing of it for work that never ends.
- A round of plots, trees or animals ends when none is due, which has no time that can be told: the bar says that.
- The report of a time away in which the work still goes on says what comes then.
- One rare thing put in a recipe: its sheet says what goes on after it.

## Out of scope

Loads in a station, which run beside the work.

## Acceptance criteria

- [x] Over every action of the content: work that can end says when and what comes then, before it begins and at work,
      on its page and in the bar at the top (`crates/game/tests/ends.rs`); upgrading and the report of a time away too.
- [x] Scenarios in `play.ron`.
