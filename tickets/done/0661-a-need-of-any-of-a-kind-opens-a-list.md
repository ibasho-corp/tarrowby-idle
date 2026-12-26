---
id: "0661"
title: A need of any of a kind opens a list
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0661 — A need of any of a kind opens a list

## Context

The rule of 0660 needs a place where the player sees and changes it.

## Nick input

None.

## Scope

**In:** a click on a need of any of a kind opens a window with everything that fits: picture, name,
how many are held, where it is had, quality and a switch. Buttons for all off, as at the start, and one
choice for everything that takes the kind. A mark on a need the player chose for. Notices, the line in the
head and the away report's button lead to the list.

**Out:** needs of one thing, which lead to where it is had as before.

## Acceptance criteria

- [x] Every need by a tag of the content opens the list with all that fits.
- [x] Each thing in it leads to where it is had.
- [x] A dish nobody has found is left out.
- [x] It fits at 1280 by 720 with the longest names, and is used with the mouse alone.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `every_need_by_a_tag_opens_a_list_of_all_that_fits`, and the window in the gallery's list for `fits`.
