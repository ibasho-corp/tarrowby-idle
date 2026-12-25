---
id: "0525"
title: The web build rests between frames
type: bug
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0525 — The web build rests between frames

## Context

The game shows 60 frames a second, and a browser asks for one at the screen's
rate. On each call too many the engine draws the unchanged picture again: at
240 a second, about 1.4 ms and 1.6 MB sent to the graphics card each, against
2.6 ms for a real frame (`engine-notes.md`). It also undoes on the web most of
what fewer frames without the focus save (0521).

The engine pinned on 2026-12-24 (`8518315`, ticket 0640) still does so: its page
and its loop didn't change.

## Nick input

**Sign-off:** an engine pull request, in a sentence: the page asks the game for
a frame only when one is due. *Default: with ticket 0524's, when the web build
is next worked on.*

## Scope

**In:**
- Engine: the page's `requestAnimationFrame` loop calls the game's `frame()` only
  when the next is due. If that can't be done, the finished frame kept as a
  texture and shown again.

**Out (do not do):**
- `preserveDrawingBuffer`: the canvas is cleared at the start of every frame run.

## Implementation steps

1. The engine change. 2. The pin. 3. The numbers again, in the engine's note's
   place.

Estimated size: about 100 changed lines, in the engine.

## Acceptance criteria

- [ ] On a 240 Hz screen a frame that isn't due costs no drawing.
- [ ] A click between two frames is not lost.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Engine: the page's loop, with a made-up clock.

## Completion notes

*(Filled in by the session that completes the ticket.)*
