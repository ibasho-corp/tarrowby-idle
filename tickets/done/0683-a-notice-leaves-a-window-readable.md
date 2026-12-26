---
id: "0683"
title: A notice leaves a window's title and close mark free
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
---

# 0683 — A notice leaves a window's title and close mark free

## Context

Notices come at the top right, over whatever is there. With a window open (the list of what may be used, the
report of a time away) a notice lies over the end of a long title and over the close mark, until it goes: a click
meant for the mark goes where the notice leads. The boxes' test (`tests/it/fits.rs`) left notices out for this.

## Nick input

None.

## Scope

**In:** notices wait while a window is open, and all of them show after it.

**Out:** what they say and how long they stay.

## Acceptance criteria

- [x] With one notice up, no window's title or close mark is covered, at every width of window.
- [x] `fits.rs` no longer leaves notices out.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `it`: `modal::notices_wait_until_the_window_is_closed`; every kind of window in `fits`.
- `toasts`: `what_comes_while_none_shows_all_shows_after_it`.
