---
id: "0421"
title: The player is told what failed, what a level opened and how the save went
type: bug
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0420"]
nick_input: none
completed: 2026-12-22
---

# 0421 — The player is told what failed, what a level opened and how the save went

## Context

The audit of 2026-12-22 found things that happen without a word. A failed try
used up ore and only a sound said so. A level said its number, not the tree it
opened. Buying fat said "-8c". A file that wasn't a save, an autosave that
failed and an older save loaded in place of a damaged one said nothing at all.
The notifications turned off came back at every start. "New game" could write
over a save whose small head file was missing.

## Nick input

`None.`

## Scope

**In:** toasts, floaters and the log; what is told of saves, loads and imports;
keeping how the screens are set; the title's Continue.

**Out (do not do):** the words of the refusals; the pages' own notes.

## Acceptance criteria

- [x] A failed try floats "Failed", and the log counts each work's failures in
  one line.
- [x] A level names what it opened; a purchase says what came, for how much, and
  when it went to the pantry.
- [x] The quality of what came in is never cut off a toast.
- [x] Why something can't be done stays six seconds, longer under the pointer,
  and shows no missing-picture icon.
- [x] An import that worked or failed, a save that can't be written, a save from
  a newer version and an older save loaded for a damaged one are each told, and no
  switch hides it. While the game isn't saved, the hint row says so.
- [x] Notifications turned off and groups folded are kept, for every world.
- [x] An imported world brings its own guide; a save with no head is still a save.
- [x] The title doesn't name a dish that isn't found yet.
- [x] The ticket changes no game system: no GDD part.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `shell::toasts`, `shell::prefs`, `session::saves`.
- Integration: `tests/it/main.rs` (imports, the guide, the screens' settings).

## Completion notes

- The guide's place is in the save's envelope (`SaveFile::guide`), beside the
  world and out of its hash. An older save reads without it.
- The screens' settings are one storage entry, `screens`, written when they change.
