---
id: "0501"
title: "The picture skin: sprites by icon id, nine-slice frames, glyph fallback per icon"
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0401"]
blocks: ["0502"]
nick_input: none
completed: 2026-12-19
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

- [x] An icon with a picture paints one sprite item from its sheet's cell
  (`an_icon_with_a_picture_is_a_sprite_at_its_cells`).
- [x] An icon without one paints its glyph
  (`an_icon_without_a_picture_falls_back_to_its_glyph`).
- [x] A frame kind with a slice paints nine-slice sprite items and no
  box glyphs; the others paint the glyph frame
  (`a_frame_with_a_slice_is_nine_sprites_and_the_others_are_glyphs`).
- [x] The icon file validates: an unknown sheet and a cell out of range
  are errors with the file and line
  (`an_unknown_sheet_is_named_with_its_file_and_line`,
  `a_cell_out_of_range_is_named_with_its_file_and_line`).
- [x] The skin is chosen from the game's data: the glyph skin on the
  public files, the picture skin over a layer of test art
  (`tests/it/picture.rs`).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `skin::picture::tests` (cells, gaps, zoom, fallback, frames,
  validation); `skin::glyph::tests::an_icon_in_pixels_is_its_glyph_in_the_middle_cell`.
- Integration: `tests/it/picture.rs` (the skin chosen from the game's
  data, with a generated test sheet laid over the files).

## Completion notes

- **Done:** `crates/game/src/skin/picture.rs` (`PictureSkin`, the icon
  file's shape and its checks), `Skin::icon_in` and `ICON_CELLS`,
  `FrameKind::{ALL, name, from_name}`, `GlyphSkin::{has, icon_in}`,
  `skin::chosen`, the public placeholder `files/skin/icons.ron`, unit
  tests in `skin::picture::tests` and the integration tests in
  `tests/it/picture.rs`, an `engine-notes.md` note (grid sheets, engine#3850),
  the architecture's rows, the plan and the roadmap (T48 is 0501 + 0502
  in M1; 0008 moves to M1; 0403 holds the chosen skin).
- **The icon file** (`files/skin/icons.ron`, the module docs have it):
  `sheets` (picture, `cell`, optional `origin` and `gap`), `icons`
  (`Cell("sheet", index)` counted row by row from the top-left, or
  `File("path.png")`), `frames` (`panel`, `card`, `focus`, `modal`: a
  picture, `borders: (left, top, right, bottom)`, `edges: Stretch | Tile`,
  `center: Stretch | Tile | Empty`, `zoom`). Every icon id it names must
  have a glyph row (it catches a misspelt id, which would never be drawn).
- **Scale:** the console is 1280 × 720 console pixels of 8 × 16 cells
  (0003's fallback), drawn at a whole window scale (1 on a 1080p screen,
  2 on 1440p). An icon at a cell covers two columns and one row: a
  16-pixel icon at 1×, as tall as a line of text. `icon_in` draws it at
  the largest whole zoom its place fits (2× in a card's 32-pixel corner,
  3× in a 48-pixel bank slot), centred; never a fraction (the engine
  draws nearest-neighbour only). A picture asked in ash (locked, spent)
  is dimmed; other inks keep its own colours.
- **Tests read sprite items, never pixels:** the unit tests use an image
  table of sizes alone; the integration test draws its own sheet of
  solid-colour cells (`shuyi_cli::encode_png`) in a layer laid over the
  game's files. No bought file is used or committed.
- **Deviations:** `the_files_load` now allows pictures in the private
  files only (it asserted none at all) and loads the chosen skin, so CI
  with the private files checks the private `icons.ron`. The skin is not
  wired into a screen yet: no screen paints with a skin before 0403,
  whose step 1 now says it holds `skin::chosen`'s.
- **Follow-ups:** 0502 (the first art drop: download with Nick's OK,
  the private `icons.ron`, `THIRD_PARTY_ASSETS.md` rows and credits).
- GDD: no system change (the look only; the rules and views are the same).

### For the next playtest

Nothing for the playtest: no screen paints with the skin until 0403, and
no art is in until 0502.
