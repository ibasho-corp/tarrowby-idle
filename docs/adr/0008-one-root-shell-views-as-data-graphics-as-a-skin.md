# ADR-0008: One root Shell screen; views are data and graphics are a skin

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0401, 0403, T48 (`docs/plan/build-plan.md`)

## Context

The simulation must never stop while a dialog is open, but the engine's
modal screens pause what is under them (engine 2367, a modal over a
running simulation, is parked). Tests and `play.ron` must read what the
screen shows without reading cells. Art comes later from bought packs
that cannot enter the public repository.
([`docs/architecture.md`](../architecture.md) §13.4–§13.6.)

## Decision

1. While a world is loaded the only screen is `Shell`, which owns the
   `Session`; every modal, popup, tooltip and toast is drawn inside it.
   Engine screens are pushed only after an autosave, and their time is
   credited on return.
2. `Own = Arc<Content>` (hot reload re-maps the world through the save
   DTO); pages build `Serialize + JsonSchema` views that tests and
   `play.ron` read.
3. `GlyphSkin` paints now; `PictureSkin` swaps sprites per icon id from
   the private `skin/icons.ron` and falls back to glyphs; bought art
   never enters the public repository.

## Consequences

- Time keeps running under every dialog.
- The shell holds its own modal and focus code until the engine's lands.
- Art can arrive late (ticket 0008) without touching pages.

## Alternatives considered

- **One engine screen per page and dialog** — pauses the simulation.
- **Painting straight from the state** — tests would have to read cells.
