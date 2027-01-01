---
id: "0779"
title: "The save counts what achievement diaries will ask for"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---


# 0779 — The save counts what achievement diaries will ask for

## Context

Achievement diaries are planned. What a save doesn't count can't be proven later, so the counts come first.

## Nick input

None: nothing on screen changes.

## Scope

**In:** new counts in `World.records` (`crates/rules/src/records.rs`), saved, each starting at none in an old save:
- `opened`: treasure caskets and camp chests opened, by casket (`caskets.opened` stays the count of all).
- `trails`: map trails finished, by the casket the map was in.
- `upgraded`: the best quality upgrading brought one to, by item. Bringing a worn thing back doesn't count.
- The deeds `won_hurt` (a fight won with 85 wounds or more), `grove_felled` (a tree of the player's own grove felled) and
  `animal_born` (a young animal born on the ranch).

**Out:** the diaries, their page and their rewards. Stations: they are never sold, so their quality can be read as it is.

## Notes

An old save gets no credit for what it did before: a tool still owned doesn't say whether it was made, bought or
upgraded to its best quality.

## Acceptance criteria

- [x] Each count goes up where it should and only there, the same live, away and saved on the way.
- [x] Old saves load; what the content no longer has is kept aside and comes back.
- [x] A save with as much as a save can hold stays within its size.
