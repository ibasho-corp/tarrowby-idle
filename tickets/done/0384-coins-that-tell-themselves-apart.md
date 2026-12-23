---
id: "0384"
title: Coins that tell themselves apart
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0380"]
nick_input: none
completed: 2026-12-23
---

# 0384 — Coins that tell themselves apart

## Context

Nick, after demo 14: "should be more clear its silver and copper and not
silver and gold - the hovering doesnt even let u know".

## Nick input

None.

## Scope

**In:** three coins of their own shape, mark and colour: copper small, red-
brown, with a hole; silver larger, with a bar; gold large and round, with a
cross. Each number in its coin's tint, on leather and on vellum. The pointer
on a price or on the purse names the coins and says what they are worth.

**Out (do not do):** what anything costs.

## Acceptance criteria

- [x] The slip names every coin there is of (`it/shell.rs`).
- [x] The tints read on every ground they are used on (`skin::tests`).
- [x] All gates in the `run-gates` skill pass.
