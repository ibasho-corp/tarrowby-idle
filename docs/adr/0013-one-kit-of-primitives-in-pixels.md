# ADR-0013: Painters draw with one kit, in pixels

- **Status:** Accepted
- **Date:** 2026-12-21
- **Related tickets:** 0504

## Context

The skin's primitives were a frame, a bar, pips and an icon, laid out in
the console's cells, and its words one 16-pixel terminal font. The look
Nick will judge ([`look.md`](../design/look.md)) needs letters of several
sizes, materials, buttons that press and light. Several agents will repaint
pages at the same time; if each draws its own frame or picks its own
colour, the pages won't match.

## Decision

1. `skin::Kit` is the one set of primitives. It draws in console pixels; a
   page's painter opens one and invents nothing. Its list is
   `skin/mod.rs`'s docs, a line each.
2. `Look` is the frame's context: the palette's roles, the letters
   (`Type`), what the pointer is over and holds, and the time. A painter
   needs only the skin, the look and the buffer.
3. The look's own pictures are named pieces (`skin::Piece`) on a sheet
   described by `files/skin/kit.ron`, with a painted band per page id. The
   private files' script writes all three files. A missing piece is an
   error; a missing file is not.
4. Without the file (a build on the public files) every primitive draws a
   flat shape in the palette's roles, laid out the same. So the public
   build looks plain, never broken, and CI doesn't wait on a private pull
   request.
5. The letters are public files, under an open licence, and so the same in
   both builds.
6. `Skin::frame`, `bar` and `pips`, in cells, stay until the last page is
   repainted; the picture skin draws them with the kit.

## Consequences

- Words drawn with the kit are text runs (`GlyphBuffer::texts`), not cells:
  `Harness::click_text` and a snapshot don't see them. Tests click hits and
  read views, as they already did.
- Each letter is a sprite. Long tables may keep the console's font.
- The nine-slices of `icons.ron`'s `frames` are drawn only where there is
  no kit.

## Alternatives considered

- **Each page its own painter and art** - fast to start, and nothing
  matches.
- **Pictures required** - the public build and CI would break without the
  private files.
