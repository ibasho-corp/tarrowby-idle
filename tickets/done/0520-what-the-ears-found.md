---
id: "0520"
title: Blows heard apart, work that stops says so, and more music
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0520 — Blows heard apart, work that stops says so, and more music

## Context

An audit measured every sound over the music, and the sounds of whole fights
and hours of work ([`docs/design/sound.md`](../../docs/design/sound.md)). Your
blow and the foe's sounded at the same instant; a kill was as loud as a level;
work that stopped by itself was as quiet as Stop.

## Nick input

None.

## Scope

**In:** the cues, their volumes and when each is heard; the music's pools, turns
and folder.

**Out:** any rule of the fight or the work.

## Acceptance criteria

- [x] Two blows of one step are heard 200 ms apart, and a miss of yours and one of the foe's are two sounds.
- [x] A level in a fight doesn't clip at the default volumes.
- [x] Work that stops by itself has a sound of its own, louder than Stop.
- [x] What is off or locked answers a click with "can't be done".
- [x] No build holds the music twice.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- The foe's blow, when it lands with yours, is said 12 ticks later. Fights have
  a volume of their own in Settings.
- Quieter: a killed foe, a telling blow, the foe's blow, the bells. Louder: a
  miss, the plain craft knock (three takes now). `make.py` sets the carving, saw,
  pan and knock takes to one loudness as heard, and dough no longer starts with
  a tick.
- An upgrade's pass that made a thing better has a soft note of its own; the
  glint is a rare find's alone. Smelting sounds like bellows. The report of the
  time away opens with two bells.
- Music: a tune holds through 20 seconds on another page, then goes silent for a
  minute after its turn. Four tracks more, from the free music already in the
  private library. King's Feast no longer ticks as it goes round. The tracks
  moved to `private/music/` (ADR-0014).

GDD: part 05 updated (the header, the sound).

### For the next playtest

The sounds were measured, not listened to. To judge by ear: the new notes (work
that stops by itself, a better pass, the foe's miss), the minute of silence
between tunes, and the two battle tracks, which end and begin again instead of
looping.
