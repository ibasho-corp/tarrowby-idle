---
id: "0653"
title: The bank marks what is in use
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0653 — The bank marks what is in use

## Context

Nothing told the thing in use from a spare in the bank, nor that the spare is safe to sell. "Sell lower" could take the
tool in use when a worn one had been better.

## Nick input

None.

## Scope

**In:** the check on the tile and the line on the sheet of what is in use; the line of a spare that names what is used, a
click away; the same check and words on the Upgrade tab and the Gear, Arms and Tools pages; what is in use asks before it is sold,
and is never taken by "Sell lower".

**Out (do not do):** sorting the bank.

## Acceptance criteria

- [x] Of two of every kind of thing the game picks, the better is marked and the other names it.
- [x] Selling everything of lower quality leaves all that is in use.
- [x] The GDD says it.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/in_use.rs`: over every role of the content.
