---
id: "0736"
title: "Every skill can reach 100 by its own work"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: done
completed: 2026-12-27
---

# 0736 — Every skill can reach 100 by its own work

## Context

A multiplier has four decimals. Above 99.95 the headroom curve comes to less than 0.0001 and was floored to nothing:
work taught nothing more, and a skill stood still. A quick, sure piece of work was floored to nothing a second time,
its gain being under a millionth. Design: `docs/design/skills.md` §1 and §2.

## Nick input

`None.` Asked for on 2026-12-27.

## Scope

- `gain::headroom`: at least 0.0001 below 100, for the gain, the pips and the time to the next level.
- An attempt that teaches at all gives at least 0.000001.

## Out of scope

The pace below 99.95, and what characteristics gain.

## Acceptance criteria

- [x] All work that teaches does so up to 100, and nothing does at 100 (`crates/game/tests/lessons.rs`).
- [x] A new game's first tree brings Woodcutting from 99.999 to 100 (the same file).
