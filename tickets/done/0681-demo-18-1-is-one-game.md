---
id: "0681"
title: Demo 18.1 is one game, version 0.6.1
type: chore
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
---

# 0681 — Demo 18.1 is one game, version 0.6.1

## Context

Six pieces were built side by side on the engine at b8ca28e8 (0650): what is in use (0651 to 0653),
corpses and the log (0654, 0655), motions (0657 to 0659), small mends (0670 to 0672), fuel (0660 to 0662) and
fewer skills (0673 to 0678).

## Nick input

None.

## Scope

**In:** the six joined, and the version.

**Out:** the pull requests.

## Acceptance criteria

- [x] What is in use, corpses and motions are joined, and the version is 0.6.1.
- [x] Fewer skills are joined, and the small ones the reviews left are mended (0682).
- [x] Fuel is joined.
- [x] Small mends are joined.
- [x] A save of 0.6.0 goes on in it, on the desktop and the web.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The whole suite over the joined game.

## What came of it

- Copies of the real saves at hand went on, two of 0.5.0 and the newest of 0.6.0, each with the one
  before it. Each played an hour and a night of 12 hours, was saved, half way through the night too, and loaded
  twice. Loading the one of 0.6.0 changes the joined skills alone, which have the best of their levels. On the
  web, a game begun in 0.6.0 and that newest save went on after a reload.
- A creature's row on the Combat page left out "Skill / hr" where its share had no room beside it: the share is
  on the name's line now, so every row has the words, a great beast's too.
- The words for a goblin thrower were cut at their end: they are shorter.
