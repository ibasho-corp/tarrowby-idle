# ADR-0012: The Menu button opens the game's own menu

- **Status:** Accepted
- **Date:** 2026-12-21
- **Related tickets:** 0408, 0601
- **Supersedes:** the clause of ADR-0011 decision 1 that the header's Menu
  button pushes the engine's `PauseMenu`, and nothing else of it

## Context

ADR-0011 gave the header a Menu button that autosaves, then pushes the
engine's `PauseMenu`. That screen offers Resume and back to the title and
nothing more, resumes on Cancel, moves on the arrows, and has no close
mark, no room for a line on how the save went and the engine's own look.
Nick wants the game played by the mouse alone and good to look at.

## Decision

1. The game draws its own menu, `shell/pause.rs`'s `PauseMenu`: an overlay
   screen, still named `pause`, with Resume, Settings, Save, Back to the
   title, and Quit where `ctx.platform.can_quit()`; a close mark; a click
   outside resumes; a line says how the last save went.
2. It declares no action (`actions()` gives an empty list) and reads the
   pointer alone.
3. It holds no world: it pops with a `PauseChoice`, which the shell carries
   out when it is back on top. The shell saves before it pushes the menu.
4. It is a screen, not a modal of the shell, so the world holds still under
   it; the wall clock credits the time, as before.

## Consequences

- The engine's `PauseMenu` and `RunOver` are not shown; their text keys
  stay in `en.ron` only because the engine asks for them.
- The skin paints it like the game's other boxes, so the picture skin
  dresses it too.
- `play.ron`'s `ship:` bar still finds a screen named `pause`.

## Alternatives considered

- **Keep the engine's menu** - no Settings, Save or Quit, no close mark,
  and it answers to keys.
- **A modal inside the shell** - the world would run on under a menu that
  says it is paused, and a save made there would be stale as it is read.
