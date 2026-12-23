# ADR-0009: A 960×540 console at 6×12 cells, mouse first with a key path for everything

- **Status:** Accepted; decision 2 (the key paths) partly superseded by ADR-0011
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0003, 0401, 0403

## Context

An idle game is played with the mouse but must stay fully playable by
keys and controllers (the engine's input rules). It shows many numbers at
once. The engine draws a cell console with pixel overlays; its UI can't
yet grow with the window (engine 3231, 2376).
([`docs/architecture.md`](../architecture.md) §13.5, §13.7.)

## Decision

1. `ConsoleSpec { cols: 160, rows: 45, cell_w: 6, cell_h: 12 }` with
   Terminus 12 at integer scale (crisp 2× on 1080p, 4× on 4K); fallback
   1280×720 scaled to fit if ticket 0401's proof fails. The screen size is
   also design question 0003, answered by Nick; this is its default.
2. Every clickable thing records a hit and has a focus path; the game's
   `ActionSet` is long-form with only the six UI actions required;
   right-click is an action bound to `MouseRight`; no key is written in
   code or text.
3. The look is our own (earthy palette, square frames, QL bands with the
   number always shown); Melvor Idle's trade dress (pill levels, rounded
   cards, pool bar, its Requires/Produces/Grants panel) is not used.

**Noted on 2026-12-22:** 0401 took the fallback's size, 1280×720 at 8×16
cells, at integer scale: the repository has no Terminus 12. Ticket 0003 is
still open.

## Consequences

- Dense, sharp text; black bars on odd window sizes.
- The game keeps its own layout, grid and 2D focus code until the
  engine's land (2329, 2354, proposals P9–P11).

## Alternatives considered

- **1280×720 fit as the default** — blurry at odd sizes; kept as the
  fallback and as a player option.
- **A growing console** — not available in the engine yet.
