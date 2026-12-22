---
id: "0510"
title: The sound of the workshop
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0505"]
nick_input: none
completed: 2026-12-21
---

# 0510 — The sound of the workshop

## Context

The look and the shell are in (0504, 0505), and the game is silent but for
four template beeps on its title. Free loops under CC0 and CC BY were filed
in the private repository's library, sorted into skilling, village and
combat. Nick's goal is a demo that is playable and beautiful; a demo with no
sound is half of one.

## Nick input

`None.` [`sound.md`](../../docs/design/sound.md) is a proposal he confirms
or changes in his own time, by listening.

## Scope

**In:**
- Music by page, crossfaded, from pools of the filed loops.
- Effects of our own (`.sfx.ron`) for clicks, starting and stopping,
  each tool's work, levels, finds, coins, spoils and the fight.
- A volume and a switch for each kind of sound, and the settings page's
  body in the look.
- The credits screen, and the licences' rows and notices.

**Out (do not do):**
- The title's look and a way to the credits from it (0509's screen).
- Music in the engine's bundle (an engine change).

## Implementation steps

1. The tracks by a script in the private repository; laid out by the build
   (ADR-0014).
2. `audio.ron`, the effects, `sound.rs`; the shell asks for them.
3. The settings page; the credits screen and its painter.

Estimated size: about 700 production lines, 1,900 changed.

## Acceptance criteria

- [x] Every cue the game names is in the manifest, and every cue there is
  played by something.
- [x] The music follows the page after a second and a half, crossfading, and
  a tune gives way to its mood's next.
- [x] Each volume can be set by a click or a drag, silenced, and brought
  back as it was, by the mouse alone; it is kept.
- [x] Every track's title, author and licence are on the credits screen and
  in the packages' notices.
- [x] The game plays without the private files, in silence but for its
  effects.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the settings' items; the credits' columns.
- Integration: the cues, the music, the volumes and the credits through the
  Harness; the tracks' lengths where the private files are.
- Scenario: the music's switch; the credits open.

## Completion notes

Done as scoped. The settings page's body is repainted here, since its volumes
are this ticket's; it takes the place of 0507's patches. It also says what is
playing and by whom.

- **Not listened to.** The effects were shaped by their numbers and checked
  by spectrogram and level, the loops' seams by their samples, and the tracks
  picked by their lengths, loudness and titles: nobody has yet heard the game.
- The tracks' files are embedded as well as laid beside the game, 8 MB twice
  (ADR-0014).
- The title plays the home's first tune, by one line in `title.rs`.

GDD: part 05 updated.

### For the next playtest

- Whether the seven tunes fit, and which should go. The library has
  more songs.
- Whether a stroke of work every few seconds is pleasant for an hour; its
  volume is a line in `audio.ron`.
- How loud the music starts against the effects.
- The mood follows the page, not what is running: fighting while on a skill's
  page plays the work's music.
