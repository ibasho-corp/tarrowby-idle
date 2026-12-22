---
id: "0517"
title: Work is heard in recordings
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0516"]
nick_input: none
completed: 2026-12-22
---

# 0517 — Work is heard in recordings

## Context

Nick: "the +1 iron ore sound sounds dumb like a clown horn". Asked whether to
use two of Kenney's free packs for the work sounds: "Download them".

## Nick input

None left: he chose the packs.

## Scope

**In:** recordings for every kind of work, a blow, a block and a failure, mixed
from Kenney's *Impact Sounds* and *RPG Audio* (CC0) by `files-src/sfx/make.py`;
what is heard follows the work's motion (0516), so foraging rustles and digging
crunches; credits.

**Out (do not do):** the menus' sounds, the level's bells, the music.

## Acceptance criteria

- [x] Every motion has a sound, and none slides from note to note.
- [x] The packs are credited in the game and in `THIRD_PARTY_ASSETS.md`.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The manifest's own test: every cue is there and every cue is played.
