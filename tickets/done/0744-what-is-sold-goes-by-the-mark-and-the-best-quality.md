---
id: "0744"
title: "Nothing over the mark is sold, and a worn spare is judged as it is once mended"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-28
---

# 0744 — Nothing over the mark is sold, and a worn spare is judged as it is once mended

## Context

Two mistakes of selling, found by the review of tickets 0733 and 0735. Design: `docs/design/economy.md` section 2,
*Auto-Sell* and *Choosing many*.

- Goods saved up under a Sell Below of 50 were sold after it came down to 20.
- The quality filter of Select took a spare worn down to 25 for a poor one, though it is 80 once repaired. Sell Below
  spares it.

## Nick input

`None.`

## Scope

- A lower Sell Below puts what is saved up and not below it back in the bank, and Off all of it. Without room it stays
  saved up and is never sold under that mark, live and away, also where two recipes became one.
- A higher mark counts what still waits again, and sells it once there is enough.
- With goods over the mark in it, Saved Up says how many there are, not how many a sale takes.
- The quality filter judges a thing by itself by the best quality it had.

## Out of scope

Rare goods saved up before Keep Rare was turned on: they stay saved up, as before.

## Acceptance criteria

- [x] The lowered mark and Off, with room and without, live, away and over a save (`crates/rules/tests/autosell.rs`).
- [x] The worn spare in a choice (`crates/rules/tests/choice.rs`) and on the screen (`crates/game/tests/it/select.rs`).
