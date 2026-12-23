---
id: "0387"
title: "Prospecting searches for one ore"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0385"]
nick_input: decided 2026-12-23
completed: 2026-12-23
---

# 0387 — Prospecting searches for one ore

## Context

Prospecting had no work. It now chooses the ore, and makes every vein better. The design is in `docs/design/progression.md` §8.

## Acceptance criteria

- [x] A search that succeeds opens a richer vein of its ore, which is mined, and the search goes on.
- [x] Prospecting raises the chance, the size and the quality of veins and the second ore.
- [x] Panning a brook, splitting geodes and sifting sand find gems.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- crates/rules/tests/veins.rs

## Completion notes

- A search is refused while its vein is open, so veins never pile up.
