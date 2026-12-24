---
id: "0422"
title: "Locks hold, sheets tell the truth, and less movement"
type: bug
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0422 — Locks hold, sheets tell the truth, and less movement

## Context

What was still open of the bigger findings of the audit of 2026-12-22 once
its four branches were joined. A lock kept a thing from being sold but not from
being used up; the best tool sold in one click; a page's head named another
skill than its tab's; the Arms sheet named a sword that was not in hand; two
cards gave a find that comes half the time as certain; drinks were never worth
drinking; and nothing could still the picture.

## Nick input

None. Defaults he may change: a drink lasts as long as a dish and gives a little
more of its best value than any dish of its level.

## Scope

**In:** `rules::state::bank` (what a lock keeps), the bank's question, the page's
head, the sheets, the cards' finds, the foot of a long list, the guide's first
goal, a switch for less movement, the program's icon, the drinks of the cookbook.

**Out (do not do):** larger letters, which wait until every new page is in; the
choice of best or worst materials first.

## Acceptance criteria

- [x] No work uses up what is locked, and what lacks it says that it is locked.
- [x] The best tool of its kind asks before it is sold.
- [x] The head shows the skill of the tab shown.
- [x] A sheet names what is in hand, and offers a better one from the bank.
- [x] Less movement holds the lights, the tools and the portraits still, is kept
  for every world, and changes no number.
- [x] The guide's first goal is met by the birch alone.
- [x] No drink is beaten by a dish of its level or a lower one.
- [x] The window and the program show the game's own icon.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- `rules/tests/world.rs` (locks), `it/bank.rs`, `it/sheets.rs`.
- The Upgrade tab counts nothing that is locked, and Discover says that an
  ingredient is locked: `it/upgrade.rs`, `it/kitchen.rs`.
- The icon is drawn by `files-src/icon.py`; `cargo shuyi app-info` makes the
  window's sizes.
- The version is 0.2.0: a build refuses a save that a later version wrote, so
  the version goes up with every build handed out.
