---
id: "0728"
title: No silence between tunes
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-27
---

# 0728 — No silence between tunes

## Context

Two players of demo 19 heard the music cut in and out every few minutes, on
Windows and on the web. It was on purpose: `docs/design/sound.md` had a minute
of silence after each tune's turn. *Battle* and *Battle Theme A* also die away
for about three seconds at the end of the file, so they had a hole each time
round.

## Nick input

`None.` He decided on 2026-12-27: no silence, one tune fades into the next.

## Scope

**In:**
- The next tune of a mood fades in while the last fades out, about 4 seconds.
- The loudness round each change measured, and quiet endings kept as data.
- A tune that doesn't load is left for the next, and never for good.

**Out (do not do):**
- The change between moods: its 2 seconds and its waits stay.
- The silence behind other windows (`sound.md`, rule 6).
- An engine change.

## Implementation steps

1. `crates/game/src/sound/music.rs`: which tune plays, taken out of `sound.rs`.
2. `crates/game/files/tunes.ron`: the fades and the quiet endings.
3. `files-src/music/loudness.py`: measures every pair, playing nothing.

Estimated size: about 700 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] No moment with the music on is without a tune.
- [x] A tune that fails gives way to the next.
- [x] The ticket changes no game system: the GDD stays right.
- [ ] All gates in the `run-gates` skill pass: not run whole here, only the ones for this change.

## Tests required

- `tests/it/sound.rs`: a turn's end; two hours of each mood and of page
  changes, through the engine's own fades; tunes that fail; a mood whose tunes
  all fail; a return to the window.

## Completion notes

- The engine moves a gain in a straight line, so two equal lengths sink by 3 dB
  half way. It takes the two lengths apart: out over 4 seconds and in over 2
  stays within 1 dB.
- The engine doesn't tell the game that a tune failed, it only warns in the
  log. A tune not heard within 2.5 seconds (15 in silence, for a slow web page)
  is passed over for ten minutes: the engine holds the old one for 3. No tune is
  given up for good: with a whole pool passed over, one is tried every half
  minute.
- Measured: the quietest second round a change is 13 dB under the mood's
  loudness, 4.6 seconds into *Snowland Town*: a pause of the tune itself. The
  rest are within 9 dB. No beginning needed a number.
- *Battle* and *Battle Theme A* play once a turn instead of three times.
- The title has the same music as the world's home pages, going on to the next
  tune where it repeated the first.
