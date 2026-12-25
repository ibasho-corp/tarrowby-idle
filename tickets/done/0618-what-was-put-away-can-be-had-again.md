---
id: "0618"
title: What was put away can be had again
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0618 — What was put away can be had again

## Context

The guide, once closed, was gone for good.

## Nick input

`None.` His notes on demo 17 say what he wants.

## Scope

**In:**
- A switch in Settings, and a line where the guide was that says so.
- A home for every box the game shows by itself (`shell/again.rs`).

**Out (do not do):**
- New goals of the guide.

## Acceptance criteria

- [x] The guide comes back at the goal the player has reached.
- [x] Every box that closes is found again; a new kind doesn't build without a home.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: `the_guide_put_away_is_had_again_where_the_player_is`;
  `tests/it/modal.rs`: `what_was_closed_is_found_again`; `tests/it/opening.rs`.

## Completion notes

- Gone for good beside the guide: the notice that the save before the last was opened. It is in the log now.
