---
id: "0388"
title: "Digging turns up treasure caskets"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: decided 2026-12-23
completed: 2026-12-23
---

# 0388 — Digging turns up treasure caskets

## Context

Digging had small finds only. About once in three hours it now turns up a casket. The design is in `docs/design/progression.md` §8.

## Acceptance criteria

- [x] The chance is by time, so a faster spade finds as many an hour, live and away.
- [x] Caskets take no bank slot, and a full bank keeps one shut: nothing in it is lost.
- [x] The Treasure tab opens them and shows what the last one held.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- crates/rules/tests/veins.rs, crates/game/tests/it/veins.rs

## Completion notes

- Five caskets: wooden, iron, silver, gold and jeweled.
