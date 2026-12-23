---
id: "0389"
title: "A map in a casket starts a trail"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0388"]
nick_input: decided 2026-12-23
completed: 2026-12-23
---

# 0389 — A map in a casket starts a trail

## Context

Some caskets hold a piece of a map: a few steps of ordinary gathering that end at a better casket. The design is in `docs/design/progression.md` §8.

## Acceptance criteria

- [x] Every step is work the player can do when the trail starts, the last one a dig.
- [x] All steps are shown, with a button to the one to do now; other work neither counts nor waits.
- [x] A second map waits for the first to end.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- crates/rules/tests/veins.rs, crates/game/tests/it/veins.rs

## Completion notes

- Work that goes away in a later version drops its step on load; a trail left with none gives its map back.
