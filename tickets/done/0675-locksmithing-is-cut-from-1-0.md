---
id: "0675"
title: Locksmithing is cut from 1.0
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0675 — Locksmithing is cut from 1.0

## Context

A lock guards nothing where there are no other players.

## Nick input

Decided (2026-12-25): "lets just cut it from 1.0".

## Scope

**In:** the skill, the Locks tab, its recipes with their upgrade, and its items go: lock
parts, locks and the five boxes that made the bank bigger. An old save is paid what its
things sold for, once, with a line in the log. Its level is set aside.

**Out (do not do):** Lockpicking, Thievery, Stealing and Traps stay as they are.

## Acceptance criteria

- [x] A bank that is over its room without its box loses nothing and takes nothing new
      until there is room.
- [x] A pet that came stays (0674).
- [x] Nothing in the game lacks an ingredient or a use by it.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/ladders.rs`, `crates/rules/tests/saves/main.rs`.

## Completion notes

A thing that is no more can say that it didn't stack, and what a Rare one sold
for, so that it is paid for as the shop did.
