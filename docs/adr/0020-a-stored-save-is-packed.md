# ADR-0020: A stored save is packed: deflate, in base 85

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related tickets:** 0723 (0402, 0207)

## Context

A save is compact RON (ADR-0007): about 23 KB a week in, up to 512 KB. It is
written every twenty seconds of play, in the frame, and three are kept. RON says each
field's name in each row, so it packs well.

The engine's `Storage` takes and gives text, a UTF-8 file on the desktop
and a `localStorage` string on the web. Packed bytes have to be written as
text.

## Decision

1. `session/pack.rs` packs the text of `save_auto` (and so of `save_prev` and
   `save_kept`, which are moved as they are): `packed1:`, a check of ten
   characters, and the body. `save_head` stays plain.
2. The body is raw deflate (`miniz_oxide`, already in the build under `png`),
   at level 6, or at level 1 for a text over 96 KB (below), in base 85 with Z85's characters: five characters for four
   bytes, none that needs escaping.
3. The check is the 64-bit FNV-1a of the kind (`1`) and the body, looked at
   before anything is unpacked. The world's own hash stays: it says whether a
   save was edited, the check whether the file is whole.
4. What doesn't start with `packed` is a plain save, and is read as before.
5. No more than 8 MiB is ever unpacked. A longer text is stored plain.
6. A refused save is `Unreadable`, so the game falls back to `save_prev` and
   keeps the damaged one in `save_kept`, as before. A whole one of an
   unknown kind is `Newer`: a later way to pack takes the next kind, and
   this build then refuses it untouched.
7. The save a player exports is plain. An import takes either. `cargo run
   -p tarrowby-idle --example unpack -- <file>` writes a stored one out plain.

### What was measured

These are from before ticket 0725. Since then a stack keeps its units by whole quality
(ADR-0021), so a full bank's save is longer and packs worse, and level 6 took it 65 to
94 ms, far more than a frame. Level 1 took 6.6 ms and stored 11% more (both at steps
of half a point; whole points are half as much text). A real save is
under 96 KB for a long time (a week is about 33,000 bytes) and stays at level 6. The
maxed save is another one now: 1,368,795 bytes plain, 325,715 stored.

Bytes, on three saves: one played for some days, a bot's (`chain`) after a
week, and the maxed one of `a_maxed_save_stays_under_512_kb`. The time is the median
of 200 runs in a release build on a desktop, in ms, to write / to read, without
the base 85.

| Method | Played: 23,168 | ms | Bot: 22,995 | ms | Maxed: 491,794 | ms |
| --- | --- | --- | --- | --- | --- | --- |
| `lz4_flex` | 10,956 | 0.02 / 0.00 | 9,801 | 0.02 / 0.00 | 31,922 | 0.07 / 0.03 |
| `ruzstd` (it has one level) | 8,756 | 0.21 / 0.05 | 8,051 | 0.21 / 0.05 | 23,504 | 2.07 / 0.22 |
| `miniz_oxide` 1 | 8,398 | 0.21 / 0.06 | 7,471 | 0.07 / 0.04 | 22,796 | 0.16 / 0.10 |
| `miniz_oxide` 3 | 7,340 | 0.26 / 0.04 | 6,620 | 0.13 / 0.03 | 19,492 | 0.64 / 0.08 |
| **`miniz_oxide` 6** | **7,098** | 0.34 / 0.04 | **6,379** | 0.24 / 0.03 | **18,271** | 1.05 / 0.06 |
| `miniz_oxide` 9 | 7,098 | 0.26 / 0.04 | 6,373 | 0.25 / 0.03 | 18,270 | 2.25 / 0.06 |
| `brotli` 5 | 6,818 | 0.67 / 0.06 | 6,074 | 0.89 / 0.06 | 7,485 | 2.42 / 0.10 |
| `brotli` 9 | 6,781 | 6.42 / 0.06 | 6,025 | 4.93 / 0.05 | 7,481 | 9.67 / 0.11 |

As stored, with the mark, the check and the base 85; the median and the
longest of 1,000 runs, in ms. The web's is the same code built for
`wasm32-unknown-unknown`, run by Node.

| Save | Plain | Stored | Pack, desktop | Unpack, desktop | Pack, web | Unpack, web |
| --- | --- | --- | --- | --- | --- | --- |
| Played | 23,168 | 8,891 (38%) | 0.39, 2.00 | 0.05, 0.90 | 0.30, 4.22 | 0.07, 0.84 |
| Bot | 22,995 | 7,992 (35%) | 0.25, 1.91 | 0.04, 1.23 | 0.28, 1.66 | 0.06, 0.12 |
| Maxed | 491,794 | 22,857 (5%) | 1.13, 3.56 | 0.13, 1.31 | 1.38, 4.38 | 0.24, 0.84 |
| A full bank | 223,752 | 22,117 (10%) | 1.63, 7.13 | 0.15, 0.47 | 1.62, 4.36 | 0.23, 1.18 |

The last is the hoard of the example `speed`, real items with real numbers: the
most work of all. A frame is 16.7 ms, so the longest pack seen, 7.1 ms on a busy
machine, is under half of one. In the game a store of that save takes 1.7 ms, and
6.8 ms every ten minutes, when the save it replaces is read first; that read
(about 5 ms) was there before.

## Consequences

- A stored save is about a third of what it was. Base 85 costs a quarter of
  the packed size.
- A changed or cut file is always refused. Before, one with a digit changed
  loaded, marked as edited.
- A build from before this one can't open a packed save: it takes it for a
  damaged one. The export opens there, if its version does.
- A stored save can't be edited in place: unpack it, edit it, and import it.
- The layout inside the save counts after packing: like values side by
  side, and numbers as steps, gain more than shorter names do.

## Alternatives considered

- **Brotli** — 4 to 5% smaller on a real save, for a new dependency with a
  large word list built in, and two to four times the time to write at level 5.
- **A word list of the game's own ids given to deflate first** — about 1,400
  bytes less on the played save (7,130 to 5,735). Every list ever shipped would have
  to stay in the game unchanged, or the saves made with it are lost.
- **LZ4, zstd** — bigger; the time they save isn't needed.
- **Base 64** — a third more than the bytes, not a quarter.
- **Characters past ASCII** — fewer of them in a browser, but two or three
  bytes each in a file, so bigger there.
- **Bytes in the engine's storage** — a quarter less, for a change of its
  trait and of both its backends. Not needed for this.
- **The export packed too** — it is how a player, or a bug report, looks
  inside a save, and an earlier build may still open it.
