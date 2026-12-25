---
name: shuyi-screen
description: Use when adding a menu, a title, a question, a results screen or any other screen, or when a screen's text, look or controls change. Covers the Screen trait (logic, view, skin), the stack, overlays, PopWith, sprites, ready-made screens and widgets. Not for its keys (shuyi-input), a turn-based grid stage (shuyi-stage-grid) or its tests (shuyi-test).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# A screen: logic, a view, a skin

Every screen of a game on Shuyi Engine has the same shape. Its logic
reads the frame's actions and answers with a `Transition`. What it shows
is a **view**, plain data built from the game's state and text. Its
**skin** paints the view into the frame. Tests of what happened read the
view or the state; only tests of a look read cells and colours. So the
look can change, or be another device's, without touching the logic.

## When to use it

- A new screen: a menu, a question, a results or about screen, a pause
  over the stage.
- A screen's text, look, controls or flow changes.
- A screen needs to ask something and get the answer back.

## When not to

- Which keys and buttons give the actions: `shuyi-input`.
- A turn-based grid stage and its rules: `shuyi-stage-grid`.
- Writing the screen's tests in depth: `shuyi-test`. The checks before
  a commit: `shuyi-gates`.

## Steps

1. **Write the screen** in `crates/game/src/<name>.rs`: a type that
   implements `Screen<Data>` (`Data` is the game's data type in
   `lib.rs`), with a `view` function and its view type. The template's
   `crates/game/src/title.rs` is the model.
2. **Name it**: `pub mod <name>;` in `lib.rs`, and add it to `screens`
   there, the list of every screen the game can show. `cargo shuyi check
   --target` checks the controls of each screen on that list.
3. **Give it its text** in `files/en.ron`, by key. Never write player
   text in the code: `cargo shuyi check-text` and `lint` (`SH2102`) find
   it there, once `shuyi.ron` has a `check_text` part.
4. **Open it** from another screen: `Transition::Push(Box::new(MyScreen))`.
5. **Run it and look at it:**

   ```bash
   cargo shuyi run --script "Enter" --frames 1 --json
   cargo shuyi frame-png about.png --keys "Enter"
   ```

   `run` answers with the top screen, the screens on the stack and the
   frame as text. Look at the picture `frame-png` draws.
6. **Test it** through the Harness, reading its view, and run the gates
   (`shuyi-gates`).

## The Screen trait

```rust
impl Screen<Data> for About {
    // check-text: not player text, the screen's id
    fn name(&self) -> &'static str {
        "about"
    }

    /// Confirm and Cancel, which both go back.
    fn actions(&self) -> Option<Vec<UiAction>> {
        Some(vec![UiAction::Confirm, UiAction::Cancel])
    }

    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<UiAction>) -> Transition<Data> {
        if input.actions.contains(&UiAction::Cancel) {
            return Transition::Pop;
        }
        Transition::None
    }

    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
        let view = Self::view(ctx);
        // paint the view
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
```

- `name`: a stable, unique `snake_case` id, for tests, `run`'s
  `top_screen` and debugging. It isn't player text: say so to
  `check-text` with the comment above it.
- `actions`: every action the screen reads (`shuyi-input`). The Harness
  hands a screen only these.
- `update`: called once a frame while the screen is on top. It answers
  with a `Transition`:

  | Transition | Does |
  | ---------- | ---- |
  | `None` | stays |
  | `Push(screen)` | puts a screen on top of this one |
  | `Pop` | closes this one: the one below is on top again |
  | `PopWith(result)`, `Transition::pop_with(value)` | closes it and hands `value` to the one below |
  | `Replace(screen)` | swaps this one for another |
  | `Quit` | leaves the game |

- `draw`: paints the screen. An opaque screen covers the whole buffer.
- `is_overlay`: `true` for a screen the one below shows through (a
  question, a menu over the stage): the stack draws the one below first.
- `as_any`: `Some(self)` lets a test find the screen on the stack
  (`h.screen::<About>()`).
- `covered`: called when a screen is pushed on top of this one.
- `uncovered(ctx, result)`: called when the one above pops; `result` is
  what it popped with, `None` after a plain `Pop`. The transition it
  returns is applied at once.

## The view and the skin

The view is plain data, built from the state and the text, and nothing
else:

```rust
/// What the about screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutView {
    pub heading: String,
    pub help: String,
}

impl About {
    pub fn view(ctx: &Ctx<Data>) -> AboutView {
        AboutView {
            heading: ctx.text("about.heading").to_owned(),
            help: ctx.text_with("about.help", &[]),
        }
    }
}
```

`ctx.text(key)` is the text of a key in the player's language;
`ctx.text_with(key, args)` fills its placeholders: each `{name}` that
`args` names (`&[("turn", &turn)]`), and each action's name (`{Cancel}`)
with the player's own key for it.

The skin paints the view into the `GlyphBuffer`, a console of glyph
cells: `fill_rect`, `draw_box`, `print` (it returns how many cells it
used), `set`, and the prelude's `print_centered`. Colours come from the
palette by role, never as numbers: `ctx.palette.engine(EngineColor::Text)`
(`Background`, `Panel`, `Border`, `Text`, `TextDim`, `Highlight`,
`Focus`, `Warning`, `Accent`, `Bright`), or `ctx.palette.lookup(name)`
for a name of the game's own `files/palette.ron`. A larger game puts its
painters in a module of their own (a `skin.rs`), each taking a view.

## Sprites or a painted picture

A picture from the game's image files is a **sprite**
(`buf.add_sprite`): art made before the game runs, as tiles, units and
portraits are. Use sprites whenever the pixels are in a file.

Inside its layer (`Under` or `Over` the glyphs) a sprite, a rectangle
or a painted picture (an atlas sprite too) is drawn by its `SortKey`:
`z` (a band), then `y`, then `order`; lower is behind, and equal keys
keep the order added. The bands are named: `SortKey::GROUND` (the
default, 0), `UNITS` (100), `EFFECTS` (200) and `UI` (300), with room
between them for the game's own (`SortKey::band(150)`). For "lower on
screen in front", key a unit by its foot instead of sorting the units
yourself: `Sprite::new(..).with_sort(SortKey::UNITS).sorted_by_foot()`
(the bottom row of its `base`, else of its `dest`), or
`atlas::sprite(..)` with the same two calls (the bottom row of its
`dest`). The game sorts the frame once after the screens draw; a test
that draws into a buffer itself calls `buf.seal()` before reading
`buf.items()`. An `Over` health bar beside keyed `Over` units goes in
`EFFECTS`, or `UI` for a mark of the interface. The engine's own `Over`
marks (the grid's cursor marks and threat tints, the key caps' arrows)
are in `UI`, so the units stay under them. A unit's hit area takes its
key too, so a click picks the unit drawn in front:
`buf.add_hit(Hit::new(rect, widget, n).drawn_as(layer, sprite.sort))`.

One white or grey picture drawn in many colours (a bullet, a pickup, an
icon by its state, a colour pulse) is one sprite
`.painted(Paint::Tinted(color))`: each pixel times the colour, free to
change every frame, where `Paint::Shaded` makes a copy of the image for
each light. `.blended(Blend::Add)` lights what is under it (fire, sparks,
a glow) and `.blended(Blend::Multiply)` darkens it (a shadow, a stain).
A rectangle (`Overlay`) takes `.with_opacity(n)` and `.blended(..)` too.
A one-bit screen draws an added item's white pixels and a multiplied
one's black ones only.

When the skin makes the pixels while the game runs (a decoded video
frame, an emulator's screen, a software renderer's view, a minimap of
the fog of war, a plasma), paint a picture
(`shuyi::ui::frame::painted`): RGBA (`Painted::rgba`), indexed with a
palette of 256 colours (`Painted::indexed`) or one-bit
(`Painted::one_bit`). It lives in the frame's table, which keeps it
between frames, and it is placed like a sprite, scaled without
smoothing:

```rust
const MINIMAP: PaintedId = PaintedId::new("minimap");

fn draw(&self, _: &Ctx<Data>, buf: &mut GlyphBuffer) {
    // Made afresh from the view; `update` keeps the old one, and its
    // revision, when they look the same.
    let picture = self.view().minimap_picture();
    buf.pictures_mut().update(MINIMAP, picture);
    let whole = Rect::new(0, 0, 32, 32);
    buf.add_painted(PaintedSprite::new(MINIMAP, whole, Rect::new(8, 8, 64, 64), Layer::Over));
}
```

A big picture changed in place writes through `pixels_mut` (or
`palette_mut`) only in a frame that changes it: every borrow moves the
picture's revision, and the window uploads it again only when the
revision moved. A one-bit target dithers an RGBA or indexed picture as
it draws it; a one-bit picture shows as it is. Tests read the view; the
snapshot lists the picture as one line with its revision and a hash of
its pixels, so a test sees that it changed without reading it.

A picture that is costly to make isn't made just to compare it: tag it
with the bytes it was made from, and ask for the picture of those
bytes. `buf.pictures_mut().tagged_or_insert_with(MINIMAP, &made_from,
|| paint(..))` returns the table's picture when its tag is `made_from`
and runs the closure only otherwise (an empty tag always runs it). The
tag (`Painted::tag`) is copied with the picture, isn't in the snapshot,
and holds the inputs themselves, not a hash of them.

### A frame shown small

To show a whole frame the game builds (a picture-in-picture of the
level, a replay's thumbnail, a live preview) inside a window of the
screen, make it a backdrop at half size:
`buf.set_backdrop_scaled(Rc::new(scene), window, (0.0, 0.0),
BackdropScale::Half)`. Mark the window's cells see-through
(`Cell::see_through`); a scene twice the window's size then shows
whole, its cells, glyphs and sprites each at half size, nearest pixel.
`set_backdrop` takes a whole zoom (1 to 4) instead. A frame has one
backdrop, and its scene's own backdrop isn't drawn. The one-bit target
draws a half-size backdrop at 1:1, from the same origin.

## A screen that answers the one below

Push the question, pop with the answer, and read it in `uncovered`:

```rust
// The question: Confirm says yes, Cancel no.
fn update(&mut self, _: &mut Ctx<Data>, input: &FrameInput<UiAction>) -> Transition<Data> {
    for &action in &input.actions {
        match action {
            UiAction::Confirm => return Transition::pop_with(true),
            UiAction::Cancel => return Transition::pop_with(false),
            _ => {}
        }
    }
    Transition::None
}

// The screen below it.
fn uncovered(&mut self, _: &mut Ctx<Data>, result: Option<ScreenResult>) -> Transition<Data> {
    if result.and_then(ScreenResult::take::<bool>) == Some(true) {
        Transition::Pop
    } else {
        Transition::None
    }
}
```

Any `'static` type will do as the answer: the two screens agree on it.

## A file the player keeps

A screen hands the player a file with `ctx.offer_file("farm.ron",
text)` (a download on the web, a file in `exports/` beside the saves on
a desktop) and asks for one with `ctx.ask_for_file(&[".ron"])`, in the
frame of the press: a browser opens its picker only just after one. The
answers reach the game's system hook in a later frame,
`SystemEvent::FileOffered` and `SystemEvent::FileChosen`, never the
screen. Offer "choose a file" only where `ctx.platform.can_pick_files()`,
and "drop a file here" where `can_drop_files()`; show where the saves are
from `ctx.platform.storage_place`. A test reads `Harness::offered` and
answers the next ask with `Harness::answer_next_ask`.

For several saves in one file, use a save bundle
(`shuyi::ui::storage::bundle`), not a format of your own: `write_bundle`
packs the keys the game picks, `plan_import` gives each entry a
`Verdict` from the game's `FormatCheck`s before anything is written, and
`apply` writes the `Ready` ones the player takes, all or nothing. Show
the plan's verdicts, `replaces` and `mismatch` before applying it, and
call `bundle::recover` at start.

## The engine's own screens and widgets

Before writing one, look for it in the engine:

- **Screens** (`shuyi::ui::screens`): `OptionsScreen` (the player's
  settings, one per row), `KeyBindingsScreen` (rebinding),
  `LayoutPickerScreen` (the first-launch layout choice) and
  `ProfilesScreen` (the people who share a computer). Each takes the
  game's rows or legend. The engine's own settings are ready-made rows:
  `OptionRow::scale()` lets the player pick sharp pixels or a filled
  screen, its text keys `options.row.scale`, `options.value.sharp` and
  `options.value.fill` in `files/en.ron`. Until they pick, the game's own
  holds: `BasicGame::scale(ScaleMode::Fit)`, or `DEFAULT_SCALE` in its
  `GameSettings`.
- **Over a run** (`shuyi::ui::screens::run`, in `shuyi::prelude`, and
  `Label` in `shuyi::prelude::text`): `PauseMenu` (Resume, back
  to the title; Cancel resumes) and `RunOver` (a title and the game's
  lines, as `Label`s, then play again or the title; Cancel for the
  title). Don't write a pause menu or a game-over screen by hand: push
  one, and read its `RunChoice` in the stage's `uncovered`
  (`result.and_then(ScreenResult::take::<RunChoice>)`). Their text keys
  go in `files/en.ron`: `pause.title`, `pause.resume`, `pause.quit`,
  `pause.help`, `over.again`, `over.title`, `over.help` (the help lines
  name the keys as `{confirm}` and `{cancel}`). To open the pause menu
  when the window loses focus during a run, name the stage:
  `BasicGame::pause_on_focus_lost("stage")`.
- **Levels** (`shuyi::ui::screens::levels`): `LevelSelect::new(count,
  open)` lists every level (`count`, a `fn(&Ctx<G>) -> usize`), those
  past the furthest reached disabled, and opens one with `open` (a
  `fn(&mut Ctx<G>, usize) -> Box<dyn Screen<G>>`); `.with_options(rows)`
  adds an Options row. A level's screen pops with `LevelWon(n)` when
  won, and the select opens the next level and keeps the furthest in
  the player's storage (`LevelProgress`, key `progress`, or
  `.kept_as("key")`). Don't write a level menu or a progress save by
  hand. Its text keys go in `files/en.ron`: `levels.title`,
  `levels.level` (`{n}`, from 1), `levels.options`, `levels.help` (the
  help names the keys by action, `{Cursor}`, `{Confirm}`, `{Cancel}`).
- **Widgets** (`shuyi::ui::widgets`): `Menu` and its `MenuItem`s,
  `ListCursor` (a list's focus), `Ask` (a question over the screen),
  `NameEntry` (a name typed or spelled on a letter grid: any letter the
  font draws, the grid's pages from the language's `lang.ron`,
  `name_grid`) and
  `word_wrap` (in cells, with `ctx.widths()`: Japanese breaks between
  characters, never before `。` or after `「`; Chinese never splits `……`),
  `wrap_hanging` (a marker such as `"- "` on the first line, later lines
  hung under its text), and for columns in cells, where a Chinese
  character is two: `column_width` (the widest), `pad_cells` and
  `pad_cells_left` (left- or right-aligned; never `format!("{name:<w$}")`,
  which counts characters) and `clip_cells` (the start that fits, no
  `…`; `frame::draw::cut` adds one). Each says what it shows as a view,
  and a skin paints it.
- The engine's screens react to `UiAction`s. A game with its own actions
  declares them for an engine screen with `ui_actions`
  (`shuyi::ui::input`).

## Tests

A screen's tests drive the game in the Harness and read the view:

```rust
let mut h = game::game().harness();
h.keys("Enter");
assert_eq!(h.screens(), ["title", "about"]);
let view = About::view(h.ctx());
assert!(h.snapshot().contains(&view.heading));
```

`h.snapshot()` is the frame as text; `h.top_screen()` the top screen's
name. When a change moves the flow, the tests that read the old flow
change with it.

## When it fails

Branch on the `code`, never the message (`cargo shuyi explain <code>`):

- `SH2102`: a screen's text is written in its code, or a screen reads a
  data name itself. Put the text in `files/en.ron` and ask for it by key.
- `SH2101`: the screen names a key (`shuyi-input`).
- `SH1002` from `check-text`: `shuyi.ron` has no `check_text` part. Add
  one: `dir`, `max_literals: 0`, `skip` (the binary's `main.rs`), `hint`
  and `name_hint`.
- `SH3005`: the game's tool program didn't build: fix the compiler's
  error the answer ends with.
- A screen not on the `screens` list isn't checked by `check --target`:
  its controls may not fit a target. A key the English text lacks panics
  in a debug build, naming the key.

## Worked example

[`example.ron`](example.ron) runs on a new `blank` game: it writes an
about screen with its view and its skin
([`example/about.rs`](example/about.rs)), names it in `lib.rs` and on the
list of every screen, has the title's Confirm push it, gives it its text
in `files/en.ron`, and turns on `check-text`; `run` then shows it on top
of the title with its text and the player's key, Cancel pops it, a
picture is drawn, its test reads the view
([`example/about_test.rs`](example/about_test.rs)), and `check --target
all`, `check-text`, `lint`, fmt, clippy and the tests pass.
