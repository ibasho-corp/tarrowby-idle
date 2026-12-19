---
name: shuyi-import-art
description: Use when adding a picture, a tileset, a map, a font or a Blender model to a game, or when a file's errors need reading. Covers what the engine reads today (PNG pictures, palettes, font atlases, `.map` grids), `cargo shuyi import` and `cargo shuyi blender run`. Not for drawing a screen (shuyi-screen) or animating sprites (shuyi-animate).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
  waits_for: "1123 1124"
---

# Import art and maps

A game's files live in `crates/game/files/`, embedded in its binary,
and every file is read through the engine's format registry. A kind of
asset (a picture, a palette, a map) is never tied to one file format.
The engine's own text formats are always read, and other tools' formats
are added to the registry beside them.

**Not built yet:** maps from Tiled (`.tmx`) and LDtk (`.ldtk`), and
sheets and animation tags from Aseprite. When the engine reads them,
this skill gets their steps and a worked example. Until then, use the
formats below, and don't write an importer of the game's own for them
unless the person who asked for the game wants one.

## When to use it

- Adding a picture, a tileset, a map, a palette or a font to a game.
- A file of the game doesn't read, and you need to know why.
- Someone asks for Tiled, LDtk or Aseprite files.
- A model, a wall or a prop made by a Blender script, run headless.

## When not to

- Drawing a screen with what was imported: `shuyi-screen`.
- A sprite's frames over time: `shuyi-animate`.
- A grid stage's rules and its map: `shuyi-stage-grid`.

## What the engine reads today

| Kind | Files |
| ---- | ----- |
| a picture | `.png` (its size for the image table; the platform draws its pixels); behind `shuyi-assets` features, `.jpg` (`jpeg`), `.webp` (`webp`), `.qoi` (`qoi`) and `.jxl` (`jpeg-xl`). A picture whose pixels the rules read, or that a capture or golden test compares across machines, is lossless (a PNG, a QOI or a JPEG XL made lossless from an sRGB PNG, `cjxl -d 0`; not a JPEG transcoded to JPEG XL, nor one in another colour encoding): a lossy or transcoded JPEG XL may round a pixel apart on another CPU, and is for pictures only looked at |
| a language's own picture | a copy at the same path in the language's folder, `lang/<tag>/files/<path>` (`lang/ja/files/title/end.png`), for a picture with words in it; a screen draws `ctx.localized("lang", path, …)` each frame |
| a palette | the palette file, `files/palette.ron`: colours by name |
| a font atlas | `files/font/atlas.ron` and its `.png`, made from BDF fonts by `cargo shuyi font-atlas` (a TTF or OTF too, drawn at `--px <n>` pixels per em, its cell its widest advance unless `--cell <w>x<h>` pins it), with every character the game's text uses that the font has; `--wide <font.bdf>` adds Japanese or Chinese ones, two cells wide, from a font twice as wide, and `--wide <set>=<font.bdf>` a named set a pack's `lang.ron` draws from (`wide_font`), one a language; `cargo shuyi check` names one the atlas lacks |
| a proportional font | for text runs off the grid (`GlyphBuffer::add_text`): a BMFont `.fnt` in its text form and its pages, or the RON form `cargo shuyi text-font --px <n>` bakes from a TTF or OTF (`fonts/ui.ron`, `fonts/ui_0.png` and, without `--smooth`, its outline page `fonts/ui_0_outline.png`, which draws an outline in one sprite a glyph); named by id, its path without the extension (`fonts/ui`), its pages and outline pages in the image table beside it; loaded with `FontTable::load` and handed to screens by `GameData::fonts`; the font atlas joins it with `FontTable::insert_cells` |
| a grid map | the `.map` text format: a RON header, a `---` line, one character a tile (a stage's own format, registered by its tools) |
| sounds and music | `.wav` and `.ogg`, and the audio manifest |
| text and talk | the language files, `.dlg` scenes (`shuyi-dialogue`) |
| credits | the credits file (`shuyi-ship`) |

A tileset for a grid map's sprite skin is a PNG of tiles that the game's
skin cuts by rectangle; `cargo shuyi glyph-tiles` draws one from the
font and the palette, when `shuyi.ron` has a `glyph_tiles` entry. Its
ground (a tile per terrain, the corner and tile layers over them, the
pictures a map places on its tiles by name, `props: { "lamp": (at: (4,
0), size: (16, 32)) }`, other looks by name) is a `terrain-tiles` RON file beside it: the game
registers `tileset::TerrainTilesRon` with the looks its maps name and
the tile sizes it allows, and makes the skin's tiles with
`TerrainTilesDef::resolve`, which reports every picture outside the PNG
and every terrain name the game lacks. The `tileset` module's docs have
a file.

A corner layer's 15 pictures need not be drawn: with `shuyi-cli`'s
`corners` feature on in the game's tools, a `<name>.corners.ron` recipe
makes them from the terrain's one tile, rounded and seamless, with an
optional wobble and rim (`make: Generated(…)`), or turns 5 drawn square
pieces into the other 10 (`make: Rotated(image, size, pieces: [...])`,
the pieces of mixes 8, 12, 9, 14 and 15 in that order), or cuts a
bought Tiled tileset's 15 by its tagged corners (`make: Tiled(tsx,
terrain, outside, pick)`, older `terrain=` tags or a Wang set of
corners), a 3 × 3 patch and its 2 × 2 inside corners beside it (`make:
Patch(image, origin, size, inside)`), or a quarter kit joined the RPG
Maker way (`make: Quarters(image, origin, size, layout: RpgMaker)`, or
`Cells(outer, across, down, inside, middle)`). `cargo shuyi corners <recipe>` writes the PNG
sheet (8 × 2 pictures, mix `m` at column `m % 8`, row `m / 8`); the
`terrain-tiles` file's corner layer names it as its own `image:
"tiles/water-corners.png"`, its cells counted in the sheet, rather than
pasting it into the tileset's PNG. A test keeps it equal to its recipe with `shuyi_cli::corners::check`. The
`corners` module's docs (`shuyi::assets::corners::recipe`) have a recipe.

Named pictures for one id (a person's faces, a card's front and back)
are a picture set: a `picture-set` RON file per id, named as its `id`,
whose image paths are relative to its folder, `( id: "ana", pictures: {
"happy": "ana/smile.png" } )`. The game registers
`picture_set::PictureSetRon` with the names every set must have and the
largest a picture may be (`PictureRules`), and makes the set it draws
from with `PictureSetDef::resolve`, which reports every picture not in
the image table or too big, at its line.

Pictures for people nobody drew one by one (a town's villagers, a
monster's colour variants) can be made from parts instead: with
`shuyi-ui`'s `parts` feature on (it turns on `shuyi-assets`'), a `parts` RON file names the slots in
draw order, the key greys (`200: "skin"`), the colours each group of
keys may take, the parts (8 × 8 or up to 256 × 256, cut from PNG pictures) and
the kinds that roll them. Draw the parts in exactly the key greys:
`PartSet::check_pixels` reports a grey within 4 of a key but not on it.
The rules keep a seed and a kind; the skin rolls the look (a part per
slot, a colour per key) with `PartSet::appearance` and paints it into a
`Painted` picture of the set's size with `frame::parts::paint`. The
`parts` module's docs (`shuyi::assets::parts`) have a file.

## Models from Blender

Blender is the outside modelling tool: a game's walls, robots and props
are Blender Python scripts in the game's repository, run headless by
`cargo shuyi blender run <script.py>` (the MCP tool `blender`), which
write glTF 2.0 (`.glb`). Blender is GPL, so the engine runs it as an
outside program and ships no script that calls its API: the scripts are
the game's own files, under the license the game picks for them, and
the engine checks that none of its own files imports `bpy`.

- **Blender is found** in `shuyi.ron`'s `blender:` (a path from the
  game's root: pin one there to keep a model's bytes from one Blender
  version to the next), else on `PATH`, else in the usual install
  folders. `cargo shuyi doctor` says which one, and its version.
- **It runs** with Blender's factory settings (no preferences, no
  add-ons), and `PYTHONHASHSEED=0`. The script reads its folder and seed
  after `--`: `args = sys.argv[sys.argv.index("--") + 1:]` holds `--out
  <dir> --seed <n>` (`--out` is the script's folder and the seed 0
  unless given). Seed Python's `random` with it, read no clock, and the
  same script gives the same bytes.
- **It promises each file** it writes with a line in the script,
  `# shuyi-output: robot.glb` (under `--out`). The run removes those
  first, then answers each with its size and SHA-256: compare two runs
  by their hashes.
- **The calls a script makes** start from an empty scene,
  `bpy.ops.wm.read_factory_settings(use_empty=True)`; build with
  `bpy.ops.mesh.primitive_cube_add(size=2, location=(0, 0, 1))` and
  `bmesh`, or set `obj.data` from lists of vertices and faces; and
  export with `bpy.ops.export_scene.gltf(filepath=path,
  export_format="GLB", export_apply=True)`. Blender's Python API
  reference (`docs.blender.org/api/current`) has the rest.
- **Not built yet:** loading a `.glb` as meshes (the engine's 3D slice).
  Until then a promised `.glb` or `.gltf` is checked for glTF 2.0 only,
  and the answer's limits say so.

## Steps

1. **Put the file under `crates/game/files/`.** Export pictures from any
   editor as PNG, and draw grid maps in the `.map` format.
2. **Read it back** through the registry, as every kind that knows it:

   ```bash
   cargo shuyi import crates/game/files/stage.map
   cargo shuyi import crates/game/files/palette.ron --kind palette --print
   ```

   The answer lists each kind it read as, with a summary (a map's size
   and pieces, a palette's colours), or every error with its file, line,
   column and code. `--kind` tries one kind; `--print` prints the asset
   as the engine read it, in the engine's text format when its kind has
   a writer. With `--json`, the kinds are in `result.read_as` and the
   errors in `result.errors`.
3. **Load it in the game**: a short-path game reads its text, keys,
   palette and font itself; anything else is a stage's own part, read
   by its `own` function from the bundle (`shuyi-new-game`).
4. **Check the whole game** with `cargo shuyi check`, which loads every
   file through every validator.
5. **Credit it.** A picture, a font or a map you didn't make goes in the
   credits file with its license (`shuyi-ship`).

## When it fails

Branch on each error's `code`, never its message, and read its page with
`cargo shuyi explain <code>`:

- `SH2001`: the file's syntax is wrong, at the line and column given.
- `SH2002`: a text file that isn't UTF-8.
- `SH2003`: a file it names isn't there.
- `SH2005`: no format reads the file: its extension, or the kind given
  with `--kind`, is no format of the registry.
- `SH2006`: the file is bigger than its format reads.
- `SH2008`: a name in the file isn't one it may use (a terrain the
  legend doesn't know).

For `blender run`:

- `SH1012`: no Blender found: install it, or name it in `shuyi.ron`.
- `SH3024`: the script failed; its first problem is the line it
  stopped at.
- `SH3025`: a promised file wasn't written under `--out`.
- `SH3026`: a `.glb` or `.gltf` it wrote isn't glTF 2.0.

## Worked example

None yet: it comes with the engine's Tiled, LDtk and Aseprite formats.
