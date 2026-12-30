---
id: "0735"
title: "Many things of the bank are chosen and sold together"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-27
---

# 0735 — Many things of the bank are chosen and sold together

## Context

Tools take no slot (ticket 0722), so a bank holds hundreds of trays, some with thousands of copies. Selling the
poor ones took a click or more for each. Design: `docs/design/economy.md` §2, *Choosing many*.

## Nick input

`None.` Decided on 2026-12-26.

## Scope

- `rules::choice`: `BankCmd::SellMany` and `BundleMany` take a list of slots, each with a span of quality and a
  count. They sell and bundle by the bank's own functions, and never what is locked or in use.
- The bank's and the pantry's Select, with filters by quality and rarity, a sheet of what is chosen, one question.
- Sorting by quality goes by a tray's best or worst copy.
- A large choice goes in portions, one in each frame.

## Out of scope

Any other action on a choice, a saved choice, tabs of the player's own.

## Acceptance criteria

- [x] No more goes than was chosen, never what is locked or in use (property test, `crates/rules/tests/choice.rs`).
- [x] Each step by clicks (`crates/game/tests/it/select.rs`), a scenario in `play.ron`, gallery states.
- [ ] A bank of 100,000 copies keeps to 4 ms a frame and 16 ms a click (`examples/speed.rs`).
