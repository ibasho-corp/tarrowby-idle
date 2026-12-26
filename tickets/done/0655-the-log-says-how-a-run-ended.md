---
id: "0655"
title: The log says how a run ended
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0655 — The log says how a run ended

## Context

A game was gone and nothing told why: the log had its first line, there was no crash report
and no error in the system's log. A game closed by its window leaves the same.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** a line in the log as the player quits or the window is asked to close, one for five seconds or
more without a frame, and at the next start one for a run that ended without closing, with when
it last saved, the page and the work (`session/run.rs`). What the engine lacks is in
`engine-notes.md`.

**Out (do not do):** anything shown to the player; a change of the engine.

## Acceptance criteria

- [x] Each way out has its line, and a run that ended without one is told of at the next start.
- [x] The lines name ids and times only.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/src/session/run.rs`: the lines and the calendar.
- `crates/game/tests/it/saving.rs`: each way out, and none, through the game.

## Completion notes

The lines are warnings because a release build keeps no lesser ones. On the web nothing is
said of the last run: a page never hears that it is closed.

What is known of the game that was gone (2026-12-25, about 00:42:49): its last save was no
autosave. It was made 300 steps after the one before, where an autosave comes every 1,200,
and written 10.5 seconds after the last frame. So the computer gave the game no frame for that
long, and the first thing it heard then was that the window lost the focus or was to close:
both save. Explorer was closed as hung in that second. A panic would have left a report and a
log line, and no save. Neither the last save nor the one before could be brought to a panic,
an endless loop or a deep recursion: 24 times six hours by the frame with stalls of up to 20
minutes, 50 long runs of any legal command, and every page drawn, on a stack as small as
the program's. What ended it can't be told, which is what this ticket mends for the next.
