---
id: "0501"
title: "The picture skin: sprites by icon id, nine-slice frames, glyph fallback per icon"
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0401"]
blocks: ["0502"]
nick_input: none
completed:
---

# 0501 — The picture skin: sprites by icon id, nine-slice frames, glyph fallback per icon

## Context

Nick wants real bought itch.io art in the first playable milestone, not
glyphs alone. The picture skin was plan id T48 in M3
([`docs/plan/build-plan.md`](../../docs/plan/build-plan.md)); it moves
into M1 as two tickets: this one (the code, tested against a test sheet
the tests draw themselves) and 0502 (the first art drop, which waits for
Nick's OK to download the files).

The skin is the architecture's `PictureSkin`
([`docs/architecture.md`](../../docs/architecture.md) §13.6, ADR-0008):
it wraps the glyph skin of 0401 (`crates/game/src/skin/`), draws a
picture for each icon id `files/skin/icons.ron` names and a nine-slice
for each frame kind it names, and falls back to the glyph per icon. The
public `icons.ron` is a placeholder that names no picture; the private
repository's copy names the bought sheets, cells and files (AGENTS.md,
*The private files*). The engine draws nearest-neighbour only and has no
cutter for grid sheets yet (engine#3850, proposal P18): the game cuts
cells by a sheet description in `icons.ron` meanwhile (architecture §15).

## Nick input

None. (Which art: 0008 and 0502.)

## Scope

**In:**
- `crates/game/src/skin/picture.rs`: `PictureSkin` implementing `Skin`
  by wrapping `GlyphSkin`; icons by id from `files/skin/icons.ron`
  (sheets cut in a grid by cell size, origin and gap, an icon a cell by
  index or a whole file); nine-slice frames through the engine's
  `GlyphBuffer::nine_slice`; the glyph for every icon and frame kind
  without a picture; validation of every problem by file and line.
- `Skin::icon_in` (an icon as big as fits in a pixel rectangle, at a
  whole zoom) beside `Skin::icon` (at a cell, over `ICON_CELLS`).
- `skin::chosen(&Data)`: the picture skin when `icons.ron` names a
  picture, else the glyph skin.
- The public placeholder `crates/game/files/skin/icons.ron`.
- Tests on a test sheet the tests make (sizes in an image table, and a
  PNG of solid-colour cells drawn by the integration test); never a
  bought file.
- `engine-notes.md`: the game cuts grid sheets until engine#3850.
- The plan and roadmap: T48 is 0501 + 0502 in M1.

**Out (do not do):**
- Downloading, cutting or committing any art, `THIRD_PARTY_ASSETS.md`
  rows or credits (0502).
- Painting the shell's view with the chosen skin (0403 holds the skin
  `skin::chosen` gives).
- Animated icons, tinting a picture by palette role beyond dimming.

## Implementation steps

1. `skin/mod.rs`: `FrameKind::{ALL, name, from_name}`, `ICON_CELLS`,
   `Skin::icon_in`, `chosen`.
2. `skin/glyph/mod.rs`: `GlyphSkin::has`, `icon_in` (the glyph in the
   middle cell).
3. `skin/picture.rs`: the file's shape, its resolution against the
   game's `ImageTable`, the skin and its tests.
4. `files/skin/icons.ron` (public, empty); `tests/it/picture.rs`.

Estimated size: about 1,100 changed lines (code about 450, tests about
450, docs and tickets about 200).

## Acceptance criteria

- [ ] An icon with a picture paints one sprite item from its sheet's cell
  (`an_icon_with_a_picture_is_a_sprite_at_its_cells`).
- [ ] An icon without one paints its glyph
  (`an_icon_without_a_picture_falls_back_to_its_glyph`).
- [ ] A frame kind with a slice paints nine-slice sprite items and no
  box glyphs; the others paint the glyph frame
  (`a_frame_with_a_slice_is_nine_sprites_and_the_others_are_glyphs`).
- [ ] The icon file validates: an unknown sheet and a cell out of range
  are errors with the file and line
  (`an_unknown_sheet_is_named_with_its_file_and_line`,
  `a_cell_out_of_range_is_named_with_its_file_and_line`).
- [ ] The skin is chosen from the game's data: the glyph skin on the
  public files, the picture skin over a layer of test art
  (`tests/it/picture.rs`).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `skin::picture::tests` (cells, gaps, zoom, fallback, frames,
  validation); `skin::glyph::tests::an_icon_in_pixels_is_its_glyph_in_the_middle_cell`.
- Integration: `tests/it/picture.rs` (the skin chosen from the game's
  data, with a generated test sheet laid over the files).

## Completion notes

*(Filled in by the session that completes the ticket.)*
