---
id: "0634"
title: The road to the trader says it is for goods
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0634 — The road to the trader says it is for goods

## Context

The road to the trader said "You sell for 2% more". Animals have a price of their own, which it
doesn't raise.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** the three texts that say it, and the design documents.

**Out (do not do):** a bonus to the price of animals.

## Acceptance criteria

- [x] Every text of the bonus says "goods".
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/roads.rs`: the words on the page.

## Completion notes

None.
