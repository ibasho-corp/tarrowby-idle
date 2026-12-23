# ADR-0014: The music is private files, laid beside the game by the build

- **Status:** Accepted
- **Date:** 2026-12-21
- **Related tickets:** 0510

## Context

The engine plays a sound from the files a game embeds, and a music track
from a folder `music/`: beside the program, else in the folder it is run
from; on the web, beside the page. It decodes a track off the main thread as
it is about to play, so no more than two are in memory. The tracks are in
the private repository (AGENTS.md, *The private files*), whose `files/` are
embedded, never laid on the disk. So a track there is not found, and one
named in `audio.ron` must not break a build on the public files.

## Decision

1. The tracks the game plays are `private/files/music/<cue>.ogg`, made from
   the library's loops by the private `docs/look/make-music.sh`: one
   loudness (-20 LUFS, a fight's -18), Ogg Vorbis, every sample kept so a
   loop closes.
2. `crates/game/build.rs` copies them to `music/` in the game's folder
   (git-ignored), where a game run from there and `cargo shuyi web`
   (`web.music`) find them.
3. An export takes them from the checkout itself: `shuyi.ron`'s
   `export.beside`, named `music`, optional.
4. The cues, pools, volumes and credits are in the public `audio.ron`. A
   build without the tracks logs that a track isn't there and plays on in
   silence. A test holds each track's length to `audio.ron` where the
   private files are.

**Changed on 2026-12-22 (0520):** the tracks moved from `private/files/music/`
to `private/music/`. What is in `files/` is put inside the program, so every
build held the music twice. `cargo shuyi private-assets` (`copies`), the build
and CI's `private-files` action each copy them to `music/`, which is where an
export takes them from: its path must be `web.music`'s own, or a web export
ends with "the package already holds" it.

## Consequences

- A loose copy of the game's program with no `music/` beside it is silent
  but for its sounds: hand out exports, not `target/`.
- An export made from a checkout that never ran `cargo shuyi private-assets`
  or a build has no music: `music/` must be there first.
- A new track is two pull requests: its file and script line in the private
  repository, then its cue, pool, credit and row here.

## Alternatives considered

- **Play the tracks as looped sounds, which are embedded** - every one is
  decoded into memory at the start (about 200 MB), and the crossfade, the
  clock and the credits by track would be ours to write.
- **Commit the tracks here** - their licences allow it, but the private
  repository is where this game's sounds live.
- **A private `audio.ron` over the public one** - two copies of every cue.
