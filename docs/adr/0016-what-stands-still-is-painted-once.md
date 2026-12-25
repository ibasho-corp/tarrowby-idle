# ADR-0016: What stands still is painted once

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related tickets:** 0535

## Context

A page is some 3,000 small sprites and 7,200 filled cells, painted again
every frame (ADR-0008, ADR-0013). The engine draws every one of them every
frame: about 230 to 420 draw calls, and each pixel of the window blended 4.6
to 6.3 times. On the integrated graphics chip of a laptop, at 2560 × 1600 and
60 frames a second, that took 36 to 59% of the chip. From one frame to the
next, 1 to 9% of the picture changes.

## Decision

1. The painters stay as they are: each paints its whole page every frame, and
   knows nothing of what follows.
2. `skin/ground.rs` goes over the finished frame. An item that was the same
   for `SETTLE` frames, with nothing that moves under it, goes into the
   *ground*: 40 painted pictures of 160 × 144 console pixels (the engine's
   ADR-0078). The frame keeps the 40 pictures and, over them, what moves.
3. A tile is painted again only when what is in it changes, so the engine
   uploads only that tile.
4. The game paints the tiles itself, by the arithmetic of the engine's
   reference painter. A sprite that isn't at a whole zoom stays out of the
   tiles, so the frame is the same to the pixel at every whole scale. Behind
   the game's menu, which darkens the tiles, it is up to 4 of 255 apart.
5. Only the program itself turns it on (`game::run`). Tools and tests read
   the items as the painters left them; `tests/it/gpu.rs` compares both.

## Consequences

- A frame is 70 to 180 draw calls and 2.1 to 3 blends a pixel. One of those
  is the ground and one the flat rectangle the engine lays under every frame.
- `tests/it/gpu.rs` counts what a frame costs, by the engine's own rules, and
  fails when a page goes over its budget.
- The pictures of the skin are held decoded in memory once more, about 25 MB
  if every page is opened.
- A light that covers much of a page, or anything large that never stands
  still, keeps all that is over it out of the ground. The test's budget shows
  it.

## Alternatives considered

- **Painters that mark what moves.** Every painter would have to say it
  right, and a mistake would show as a stale picture.
- **One picture for the whole console.** The engine uploads a painted picture
  whole, 3.7 MB for each change.
- **A ground at the window's scale.** Every sprite could go in, but four times
  the memory, the painting and the uploads.
- **Drawing nothing when the frame is the same as the last.** Only the engine
  can, and no page has two equal frames today: a light changes in each.
