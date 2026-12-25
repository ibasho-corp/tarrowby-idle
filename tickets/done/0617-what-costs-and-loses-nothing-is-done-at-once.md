---
id: "0617"
title: What costs and loses nothing is done at once
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0617 — What costs and loses nothing is done at once

## Context

A free tool in the shop opened the box for how many, with a price of 0 to confirm.

## Nick input

`None.` His notes on demo 17 say what he wants.

## Scope

**In:**
- One rule for what asks first (`shell/asks.rs`).
- Free things are taken with one click, and the notice says so.

**Out (do not do):**
- The picker for what costs.

## Acceptance criteria

- [x] A click on Take gives the thing.
- [x] Every question of the game is about something `asks::loss` names, and everything it names is asked about.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: `what_costs_and_loses_nothing_is_done_at_once`,
  `what_is_free_is_taken_with_one_click_and_what_costs_shows_its_price`.

## Completion notes

- One more needless question dropped: digging up what was just sown. Importing a save still asks, as it
  replaces the game.
- After the review `asks::loss` has a line for every command, so a new one doesn't build until it is said
  whether it asks, and a question with no command behind it fails the check.
