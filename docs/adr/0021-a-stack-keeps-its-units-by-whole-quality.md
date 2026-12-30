# ADR-0021: A stack keeps its units by whole quality, and saves them in columns

- **Status:** Accepted
- **Date:** 2026-12-27
- **Related tickets:** 0725 (0380, 0702, 0719, 0722, 0723)

## Context

A stack kept its units in the six colored quality bands, of each a count and a sum. A band
is up to 20 points wide, so "the best first" took units of the average of a band, and a
unit of 59 went with one of 41. Finer bands were asked for, as many as the save and the
time of a frame allow.

## Decision

1. A stack keeps a `Lot` (a count and the exact sum of qualities) for each **whole point**
   of quality it has units of, the worst first (`Fine`, `Fine::STEP`). Only those with
   units are kept, so 101 at most: no cap and no joining. A clone shares them until one
   changes.
2. The six colored bands stay what the player sees and picks: each is a range of lots
   (`Way`).
3. The save writes a stack's lots as one text of base 32 numbers, in **columns**: how many
   lots; then every step of whole points from the lot before; then every count, less one;
   then every average, in what it is over its whole point; then what each sum has over
   count times average, of lots of more than one. After them `^` and the best unit, where it is
   known. Like beside like packs best, and a sum in two parts shows deflate what repeats.
4. All stacks of a bank are two lists side by side (`HeldDto`): their names, and their units.
5. The save counts in points of its own (`POINT` in `save/dto.rs`): another `Fine::STEP`
   would read these saves as they are.
6. Old saves: each of the six bands becomes a lot at its average. No amount, average or
   worth changes, and loading twice changes nothing.
7. The 512 KB of `a_maxed_save_stays_under_512_kb` are measured on what is **stored**, packed: the
   limit is there for a browser's storage, about 5 MB a site. The plain text has a limit of its
   own, 1.5 MiB, under a fifth of what may be unpacked.

### What was measured

All with the columns. "A week" is seven days of a bot, the casual one / the chain one,
one seed. "Off" is how far the best unit of a stack is from what it is when each
hundredth is kept apart, in points: mean, most. Stored is packed as ADR-0020 says.

| Step | Lots, a week | Plain bytes | Stored | Best unit off | Worst unit off |
| --- | --- | --- | --- | --- | --- |
| **1** | 1,532 / 1,187 | 33,010 / 25,360 | 19,028 / 14,883 | 0.17, 0.63 | 0.12, 0.57 |
| 0.5 | 2,583 / 2,131 | 39,521 / 31,392 | 23,527 / 19,374 | 0.08, 0.33 | 0.04, 0.26 |
| 0.1 | 8,896 / 8,488 | 75,193 / 68,789 | 48,494 / 44,956 | 0.01, 0.07 | 0.00, 0.04 |
| 0.01 | 40,707 / 43,969 | 246,037 / 261,768 | 201,039 / 217,324 | 0 | 0 |

A full bank whose every stack has 2,000 random qualities put in, and the maxed save of
the tests. Release builds, a desktop with other work on it; least and middle, in ms.
"Saved" is its text and the packing, which has 20.

| Step | Lots, full bank | Saved | Stored | Maxed save, plain | Maxed save, stored | A day away, fighting | A load's forecast | Its frame, by quality |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **1** | 82,387 | 7.2, 7.5 | 480,225 | 1,368,795 | 325,715 | 788, 792 | 8.7, 9.6 | 5.6, 5.7 |
| 0.5 | 164,644 | 12.9, 13.3 | 893,586 | 2,193,165 | 513,225 | 790, 867 | 8.7, 11.5 | 6.1, 6.2 |
| 0.1 | 733,674 | 42.0, 42.8 | 3,345,443 | 8,648,705 | the same: too long to pack | 842, 1,000 | 15.4, 19.2 | 6.6, 6.7 |
| 0.01 | 1,639,717 | 35.4, 36.9 | 9,531,959, not packed | 75,904,358 | the same | 1,000, 1,200 | 23.2, 27.3 | 6.3, 8.1 |

**The maxed save flatters the columns.** Its lots all have the same count and the same
rest. With random counts (from one to twice the test's, so as many on average) and random rests it is 904,058 bytes
stored at step 1, over the 512 KB. That is a bank where all 700 stacks and bundles hold
units of 99 qualities in amounts of millions. A browser gives a site about 5 MB, and three saves
are kept there.

## Consequences

- The best or the worst unit is less than one point from its own quality, not up to 20.
- The same seed and commands give another game than with six bands: other units go into
  each craft.
- 0.5 fits both limits too since the columns, the maxed save by 2%. With random amounts
  a save would be about twice that of step 1 (reckoned, not measured).
- "Only" a band takes the worst of the band first, in crafts, loads and sales.
- A text over 96 KB is packed at level 1 (ADR-0020), as a full bank would take too much of a frame.
- A fight away, a load's forecast and the sorted frames of a full bank are over the limits of
  `examples/speed.rs` at every step, and the first two were with six bands.
  Part of the frames' time came with ticket 0722 (ADR-0019), which is still to mend.

## Alternatives considered

- **0.1 with a cap of 24 to 200 lots a stack, the nearest joined** — with 64 it is 0.06 points
  off, and which units join depends on the order they came in.
- **Each lot's numbers together** (step, count, rest of the sum) — the maxed save was
  1,103,568 bytes stored at 0.5, twice as much.
- **Columns over the whole bank** — a hundredth of the size less, and one stack could no longer be read by
  itself.
