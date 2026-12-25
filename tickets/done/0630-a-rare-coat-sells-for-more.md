---
id: "0630"
title: A rare coat sells for more
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0355"]
nick_input: none
completed: 2026-12-24
---

# 0630 — A rare coat sells for more

## Context

Each kind of animal has four coats, and nothing but its look came of a rare one.

## Nick input

None: asked for after demo 17 (`docs/design/ranch.md` §5).

## Scope

**In:** a price for each coat as tuning beside the coats' chances, for every kind of the pens; the
sale says why.

**Out (do not do):** the coats' chances, the rules of pairing, the bought prices.

## Acceptance criteria

- [x] The third coat sells for 40% more and the fourth for twice as much.
- [x] What is bought costs the same whatever its coat, and never sells at a gain, on average or with the rarest coat.
- [x] A perfect ranch bred from two of the rarest coat earns about twice what one of plain coats does (ticket 0633).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/coats.rs`: the price of each coat.
- `crates/game/tests/coats.rs`: every kind of the content, every level.
- `crates/game/tests/it/coats.rs`: the sale by the mouse.

## Completion notes

Six of the eight kinds paid about two to four times what work does before coats counted, horses
3.7 times. Ticket 0633 sets each kind's share of its price, and with it what breeding earns.
