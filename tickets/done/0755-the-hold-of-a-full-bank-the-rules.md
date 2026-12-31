---
id: "0755"
title: "What a full bank has no room for waits in a hold: the rules"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0755 — What a full bank has no room for waits in a hold: the rules

## Context

A full bank left behind what it had no room for, and gathering stopped when nothing it gave had room. A rare thing
came in all the same, and then filled a slot.

## Nick input

Decided: `docs/design/economy.md` §3, *Rare things take no slot* and *The hold*.

## Scope

- Rare stacks count toward no slot.
- The hold (`crates/rules/src/hold.rs`): what gathers, finds or harvests brings its goods in there when the bank has no
  room. `Event::Held` and `Event::ThrownAway` take the place of `LeftBehind`, and the away report counts both.
- What can wait where it is (ore in its vein, a grown tree, a ripe crop, what an animal gave) does so while the hold is
  full and has none of its kind: it never pushes a kind out (`hold::takes`).
- `BankCmd::Take`, `TakeAll` and `Throw`, which names the kinds and how many of each, the worst first.
- `hold_kinds` in the start tuning, beside `bank_slots`.
- The hold in the save. An older save loads with an empty one.
- The notices and the away report's rows name the hold; its page is ticket 0756.

## Out of scope

The screens (ticket 0756).

## Acceptance criteria

- [x] Each rule has a test, a night away is the same as the time played, an older save loads, and no unit is lost or
      doubled by a random walk of commands (`crates/rules/tests/hold.rs`).
- [x] A notice says once what goes to the hold (`crates/game/tests/it/finds.rs`).
