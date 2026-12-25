---
id: "0641"
title: A click ends where it changes the screen
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0640"]
nick_input: none
completed: 2026-12-24
---

# 0641 — A click ends where it changes the screen

## Context

After New game the game said "You can't start this yet", as if the click had also hit the
card beneath. It was the hint of a locked card that came up under the pointer at rest. A
hasty second click did hit it.

## Nick input

None.

## Scope

**In:** every change of screen, window, page, tab, menu and list, by one rule
([ADR-0017](../../docs/adr/0017-each-screen-reads-the-pointer-through-a-gate.md)).

**Out:** nothing.

## Acceptance criteria

- [x] After a change the pointer at rest points at nothing that came up under it, and no
  hint shows.
- [x] The second press of a double click does nothing on what came up.
- [x] A press begun before a window came up by itself is no click on it.
- [x] What stays as it was (a sidebar row, the header, the tab) takes every click.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/pointing.rs`: each change between screens, each thing on every page and tab of
  a world that has everything, a window that opens by itself, and a look through the code
  for a screen that reads the pointer past its gate. On the code before, the pages alone had
  191 cases of the first and 151 of the second.
- The same walk compares the hand with what a click does: over what is off it is an arrow.
- `src/pointing.rs`: the rule by itself.

## Completion notes

The review found what changes within a page: a material of a recipe's sheet leads to its
own recipe on the same page, and a second click there went on to another page (some 30
places). The gate sees that by itself now. A window over a window (the game played
elsewhere, a time away worked through) is told apart too. The hand showed over buttons
that were off on the grove, the medicine bag, the pits and the homestead, and over things
in the yard that lead nowhere.

A second look found the rule too strict with a hand that rests: half a second after a
change its click counted, but the button didn't light, a scroll bar's track wasn't taken
and the right button opened no menu. A press that counts points at what it is on now
(`a_press_of_a_resting_hand_is_on_what_lies_under_it`).

The walk goes over a new game and a world with an empty bank too, and over a save of one's
own (`TARROWBY_SAVE`). It found the hand over "Butcher all" with nothing to butcher, and
"Click to" in the hints of what is off: loads, "Load 1", "Butcher all" and the farm's round.
Those have no hint now, and the walk holds that for everything that is off.

Two older tests clicked one spot twice within half a second, through two windows. They wait
now, and the one of the finds also holds that the hasty click leaves the next find open.
