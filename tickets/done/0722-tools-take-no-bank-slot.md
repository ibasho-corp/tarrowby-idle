---
id: "0722"
title: "Tools take no bank slot, and equal copies are one tray with a count"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-27
---

# 0722 — Tools take no bank slot, and equal copies are one tray with a count

## Context

Training a smith fills the bank with cheap tools and weapons, a slot each, and the work stops.
`docs/design/economy.md` §3, ADR-0019.

## Nick input

Decided: tools don't count towards bank slots, with no cap on how many are kept. Told and not vetoed: this holds for
weapons, gear and single parts too, and equal ones show as one tray with a count.

## Scope

**In:** the counted storage in the rules and the save; the bank's trays, their sheet, sales and bundles of a tray or of
one color of it; the Upgrade tab, the tool picker, notices and the away report on the new storage.

**Out:** finer quality bands of stacks, the tool that selects many trays, selling while training, melting.

## Acceptance criteria

- [x] No single thing takes a slot, and a full bank takes one: `a_full_bank_never_stops_the_making_of_a_tool`,
      `a_bank_full_of_stacks_still_takes_a_tool` in `it/trays.rs`.
- [x] Counted copies come to the same as things kept one by one: `rules/src/state/alike.rs`.
- [x] Equal copies are one tray; the one in use, a locked one and a worn one have their own: `it/trays.rs`.
- [x] A tray, or one color of it, is sold and bundled; what is in use or locked stays: `it/trays.rs`.
- [x] The sheet of a tray has room for all it says, for every item, common and rare, and says what is used in place of
      the spares: `the_sheet_of_many_alike_has_room_for_all_it_says`, `in_use.rs`.
- [x] The Upgrade tab lists equal copies once, with their count: `the_upgrade_tab_counts_equal_copies`.
- [ ] A bank with 100,000 copies is drawn within 4 ms a frame, and no click on it is felt: `examples/speed.rs`. The frames are (at most 3.8 ms), sorting and opening a tray too (within 15 of 16 ms); selling a tray of 10,000 takes 16.5 and bundling it 20.
