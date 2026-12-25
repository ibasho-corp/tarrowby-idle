# ADR-0017: Each screen reads the pointer through a gate

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related tickets:** 0641

## Context

A click on New game showed "You can't start this yet": the hint of a locked
card that came up under the pointer. The engine looks a press up in the frame
last shown, so one click never lands twice. Two things still went through a
change of screen: the pointer at rest was taken to point at what came up under
it, and the second press of a hasty double click landed there. A walk over
every page found the first in 191 places and the second in 151.

## Decision

1. `crates/game/src/pointing.rs` has a `Gate`. Every screen keeps one and reads
   the pointer as `self.gate.pass(input.pointer(), input.ticks())`, never
   `input.pointer()` itself.
2. A screen tells its gate of each change of what it shows (`Gate::change`).
   The shell does so in one place, `came_up`, when `UiState::shown` is another:
   the page, its tab, the window over it, the menu or the list open on it. A new
   menu or list of a page goes into `Shown`.
3. A screen opened over another, and one uncovered, goes on from the gate of the
   one before (`Gate::next`; `Left` carries it back).
4. After a change nothing is pointed at until the pointer moves or its wheel
   turns; a press begun before it is no click; a press on the same spot counts
   half a second later, or at once on what is still there. A press that counts
   points at what it is on, though the pointer rests, and so does another button
   of the mouse (`Gate::other`).
5. What a click changes within a page needs no telling. The gate keeps what the
   last press was on. While the pointer stays there, another thing in its place
   came up under it, and point 4 holds for it until the pointer moves, half a
   second has passed or the wheel turns.

Point 5 came from the review: a material clicked in a recipe's sheet showed that
material's own recipe, and the second press of a double click went on from there
to another page. So did a button that went and let the next one up.

## Consequences

- New pages, tabs and windows have it with nothing to do.
- A test that clicks one spot again after a change waits `pointing::WAIT`.
- The tools' `click_` channels don't pass the gate: they name what they click.
- `tests/it/pointing.rs` walks every page and tab, and fails for a screen that
  reads the pointer past its gate.

## Alternatives considered

- **Dropping one frame's input after a change.** The second press comes 100 to
  300 ms later, and the pointer still rests on the card.
- **A wait on every press after a change.** It would slow a player who knows
  where the next button is.
- **In the engine.** It sees a pushed screen but no page, tab or window drawn
  inside one screen. It could still do it for the screens it knows.
