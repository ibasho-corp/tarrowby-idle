---
id: "0646"
title: What loses a load's time asks first, a game just begun doesn't
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0646 — What loses a load's time asks first, a game just begun doesn't

## Context

A click on *Take out* gave up hours of burning without a word. A save imported over a game
of a few seconds asked whether to replace it.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** the one rule for what asks (`shell/asks.rs`): a load that has been in for a minute or more, on
every page with loads; a save imported over a game of a minute or more, in the world and on the title.

**Out (do not do):** other questions.

## Acceptance criteria

- [x] Taking out a load says how much time is lost; within its first minute it is done at once.
- [x] Importing over a game under a minute old is done at once; one that can't be read still asks.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: every page of a world with every station loaded.
- `crates/game/tests/it/homestead.rs` and `saving.rs`: by the mouse.

## Completion notes

`Sure` (pages/draughts.rs) asks for a page now, so that no page builds the question by itself.
