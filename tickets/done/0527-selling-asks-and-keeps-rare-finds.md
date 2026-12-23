---
id: "0527"
title: "Selling keeps rare finds, and says how many go"
type: bug
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0527 — Selling keeps rare finds, and says how many go

## Context

Selling a rare find asks first, but "Sell worse" sold every lower one of its kind
with no question, rare ones too. And the question before a sale read the same for
one and for all 240.

## Nick input

None.

## Scope

**In:** `BankCmd::SellBelow`, its button and its label; the question's title.

**Out (do not do):** what a thing sells for.

## Acceptance criteria

- [x] Sell lower never sells a rare find, and isn't lit for one alone.
- [x] The question says how many are sold: "Sell one?", "Sell all 240?".
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- `crates/rules/src/bank_cmd.rs` tests that a rare stack stays.
