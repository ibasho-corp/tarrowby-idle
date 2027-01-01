---
id: "0769"
title: "A window picks which log the planks are of"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---


# 0769 — A window picks which log the planks are of

## Context

Ticket 0768 made planks one entry. This is how the player says which wood, in the look of the window of what a
recipe may use (ticket 0661).

## Nick input

None.

## Scope

**In:**
- A click on the sheet's log opens **Which log** (text `entry.<id>.pick`): every wood by level, with what is held, its
  quality, the planks it makes, its level, a padlock while it is closed, and one pick. The wood in work is marked.
- A closed wood can be picked, to read its sheet. Each log leads to where it is had.

**Out (do not do):**
- Switches, and a choice for all recipes: each wood has its own level, experience and planks.

## Implementation steps

1. `Want::OneOf`, `ModalOpen::OneOf` and `pages/one_of.rs`.
2. The level and the padlock of a row in `skin/glyph/modal.rs`.

Estimated size: about 300 changed lines.

## Acceptance criteria

- [x] The log line opens the window, and a pick shows that wood's sheet.
- [x] A pick never changes the running work.
- [x] Levels are shown, with a padlock where a wood is closed.
- [x] The ticket changes no game system.

## Tests required

- Integration (`crates/game/tests/it/one_of.rs`): the window's rows, a pick, a closed wood, the way to a log.
- Scenario (`play.ron`): another log is picked for planks.

## Completion notes

A pick closes the window, so its sheet is seen at once.
