# Engine notes

Where the engine, a skill or a tool was wrong or missing something, and
what the game does instead (AGENTS.md, "When the engine is wrong"). Each
note: the command, its answer, what was expected, and the engine's
revision (the commit after the `#` of `shuyi`'s `source` in
`Cargo.lock`). Remove a note when the engine change lands and the game
drops its workaround.

## No rules crate for a game without a map (engine 3746)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `shuyi new` with the `blank` template (how this game was
  made); there is no option or file list that adds the pure rules crate
  to an existing game.
- **Expected:** a way to give any game the fenced `crates/rules` the
  grid template has (its `clippy.toml`, `tests/layers.rs`, the `rules:`
  line of `shuyi.ron`), without the grid stage.
- **What the game does (ticket 0201):** copies
  `templates/shuyi-default/stages/top-down-grid/crates/rules/clippy.toml`
  and `tests/layers.rs` by hand, verbatim at the pin, adapts the
  template's `AGENTS.md`, and names the crate in `shuyi.ron` (`rules:`),
  so `cargo shuyi lint` checks the fence. Engine ticket 3746 would write
  these files; when it lands, compare and take the engine's.

## No exact decimal text for data (research proposal P6)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs decimal` ("nothing matched"); `docs Fixed`. The engine reads
  data tables and RON through serde, and has `Fixed` (binary fixed point)
  but no type that reads decimal text (`"23.5"`, `"62%"`, `"6s"`) exactly
  into a scaled integer and refuses a float or an extra digit.
- **Expected:** a scaled decimal type (and a serde `with` module) so a
  game's data writes designers' decimals without floats.
- **What the game does (ticket 0202):** `crates/rules/src/units/dec.rs`
  (`Scaled`, `Dec<T>`, `SDec<T>`, `parse_scaled`, `parse_duration`,
  `parse_chance`, `parse_coins`, `parse_weight`). Not filed: engine
  proposals wait for Nick's OK.

## A game on the short path can't make `fit` its default scale

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Where:** `BasicGame` (`shuyi_platform::basic`) has a builder for its
  console (`.console(…)`) but none for its scale: its data,
  `BasicData`, has `type Settings = ()`, and `<() as
  GameSettings>::DEFAULT_SCALE` is `ScaleMode::Integer`. `shuyi.ron`'s
  targets say their `scale` "matches the game's
  `GameSettings::DEFAULT_SCALE`".
- **Expected:** a short-path game picks its first scale, as it picks its
  console (`BasicGame::scale(ScaleMode::Fit)`), without leaving the short
  path for its own settings type.
- **What the game does (ticket 0401):** the console is the architecture's
  fallback, 1280 × 720 (`ConsoleSpec::text(160, 45)`), which wanted `fit`;
  it keeps `integer` (crisp at 1×, 2× on a 1440p screen), and `fit` stays
  the player's choice in the options. No engine ticket covers it yet
  (a new proposal, for Nick's OK).

## Optional actions, and a keymap's `pad` names every action (engine#2429)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo test -p wurmvor-idle --lib` (`the_files_load`), with
  shortcuts bound to keys only: `files/keymap.ron`: "pad: missing action
  \"NextRegion\" (list it with [] to leave it unbound)", one per shortcut.
- **Expected:** `action_set!` writes every action required, so a game
  with keyboard-and-mouse shortcuts writes the long form; and a shortcut
  with no button is left out of `pad`.
- **What the game does (ticket 0401):** `crates/game/src/actions.rs` is
  the long-form `ActionSet` (only the six moves required, the engine's
  fixed keys read from `UiAction::fixed_keys`, labels named as the macro
  names them), and `pad` lists each shortcut with `[]`. Drop the long form
  when engine#2429 gives `action_set!` optional actions.

## Number and duration styles (engine#4129)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Where:** the engine's messages (`crates/assets/src/message.rs` at the
  pin) refuse any number style, `{n, number, ::compact-short}` included
  ("a number takes no style yet: expected `}`"); `{n, number}` writes
  plain digits.
- **Expected:** short counts (`1.2K`), fixed decimals of scaled integers,
  and durations (`1h 05m`) from the language pack.
- **What the game does (ticket 0401):** `crates/game/src/fmt.rs` formats
  them from raw integers with every mark and suffix a text key
  (`fmt.*` in `en.ron`); screens pass the strings as values.

## Layout in whole cells (engine 2329)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Expected:** rows, columns and fills of a rectangle from the engine's
  layout (`shuyi_ui::layout`), which engine ticket 2329 plans.
- **What the game does (ticket 0401):** `crates/game/src/shell/layout.rs`:
  `Region`, `Size`, `split_rows`, `split_cols`, `inset`, and the shell's
  regions from the buffer's size (`ShellLayout::of`), named so a page
  moves onto 2329's layout by a swap.

## Rows of a data file have no ids or positions (research proposal P7)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs "row id"` (it finds screen rows and
  `.map` grids, nothing on data rows); `shuyi_assets::parse_ron` gives a
  typed value and one error with a line, but no position inside the
  value once it parsed.
- **Expected:** a data table whose rows have string ids, numbered densely
  and stably, with references between tables resolved and checked, and
  each row's file and line kept for the problems found after parsing (a
  repeated id, an unknown reference).
- **What the game does (ticket 0203):** `rules::ids::{Names, Table}`
  (sorted string ids to dense `u16` ids), `content/cx.rs` (each kind's
  references resolved, every miss a problem), and `content/scan.rs`, a
  token scan of the file's RON that finds each list field's rows and the
  line each starts on, so a problem names its row's line. Not filed:
  engine proposals wait for Nick's OK.

## A game's own part can't report a warning and still load

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs "own part warning"` (nothing on it). The
  short path reads a game's own part with `Own<T> = fn(&Bundle) ->
  Result<T, Vec<ContentError>>` (`shuyi_ui::basic`): a `ContentError`
  marked `as_warning` can only travel in the `Err`, which stops the load,
  so `cargo shuyi check` can't list a warning about content that loads.
- **Expected:** a way for the own part to hand `check` warnings beside a
  value that loads (an `Ok((T, Vec<ContentError>))` form, or a warnings
  hook on `BasicGame`).
- **What the game does (ticket 0203):** `Content::build_with` keeps what
  only warns on the public stand-ins in `Content::warnings`, and a game
  test (`content_files::tests::the_game_builds_its_own_content`) checks
  that they are warnings; `check` doesn't list them. On a build with
  private content they are errors, which `check` lists. A new proposal,
  for Nick's OK.

## No row templates in data files

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs template` (it finds the game templates
  of `shuyi new`, nothing on data rows). RON has no way to write one row
  per material, and `ron::Value` can't carry the enum variants the rows
  use, so a template can't be expanded after a generic parse.
- **Expected:** a data table row written once over a list (`over:
  ["birch", "oak"]`), its strings filled per entry, before the typed
  read, with problems placed on the template's line.
- **What the game does (ticket 0209):** `content/expand.rs` expands
  template rows in the file's text before it is parsed (on the
  `scan.rs` token scan), writing the copies on the template's first line
  so every later line keeps its number, and names the material of a
  copy a parse problem falls in. Part of the data-table proposal (P7),
  for Nick's OK.

## No wall time for a game, and no time missed while it runs (engine 2794, proposal P1)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs wall clock` (nothing on a game's wall
  time: the hits are examples that say they read no clock), `docs
  Resume` (the screens' page), and the source: `SystemEvent::Resume` carries no duration
  (`crates/platform/src/platform.rs`), `App` forgets the time it was
  away on `Resume`, the frame cap drops a slow frame's steps past
  `MAX_STEPS`, and nothing hands a game the time of day or the time
  since its save was written (engine 2794 covers only the load).
- **Expected:** the engine hands a game wall time, or the time it didn't
  run, at load and while it runs (a hidden tab, a laptop asleep, a pushed
  screen, dropped steps), so an idle game credits it without reading a
  clock itself, and the tools stay exact.
- **What the game does (ticket 0402):** `crates/game/src/clock.rs` is
  the one file that reads wall time, with `miniquad::date::now()` (the
  engine backend's own source, on the desktop and the web; `miniquad` at
  the version `Cargo.lock` holds, no features of its own, named directly
  because cargo-deny reports `macroquad`'s soundness advisory,
  RUSTSEC-2025-0035, for a direct dependency).
  Only the binary installs it (`game::run`); the tools, the Harness and
  `play.ron` have no clock, so only ticks move their time.
  `session::Session::frame` turns each frame's gap into owed time (a
  minute or more is one `Away`, less joins the frame's `Advance`), and a
  load credits the time since the save. A test
  (`clock::tests::only_this_file_reads_the_wall_time`) keeps every other
  file off the clock. Drop the file and the owed-time arithmetic when 2794
  and P1 land (P1 is a research proposal, for Nick's OK).

## No catch-up runner for hours of simulated time (proposal P4)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Where:** a turn game's time moves by its commands; nothing in the
  engine runs a long command over several frames within a frame budget,
  nor keeps a bounded history for a game played for months (`History`
  keeps every command).
- **Expected:** a runner that slices a long advance over frames by a
  work budget, and a history bounded by checkpoints.
- **What the game does (ticket 0402):** `Session::frame` sends
  `CatchUp` slices of ten simulated minutes until about 8 ms of the
  frame are used (one a frame with no clock, so the tools stay exact),
  holding the live ticks meanwhile; `session::ring::RecentLog` keeps a
  checkpoint and the commands since (`Advance`s merged), rolled every ten
  minutes of play, as the crash record.

## A screen can't read the game's files from its `Ctx`

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs Bundle`; `Ctx<BasicData<A, T>>` has the
  language, the palette, the images and the game's own part, but no
  `Bundle`: a screen can't read a file of its own format
  (`files/skin/glyphs.ron`) at run time, nor see it change under
  `run --watch`.
- **Expected:** the bundle (or a hot-reloaded file of the game's own
  format) reachable from `ctx.game`, as `own` is.
- **What the game does (ticket 0403):** `GlyphSkin::game()` reads the
  icon file once from `crate::game().bundle()` into a `OnceLock`; a
  change to it shows after a restart. `Own` stays `Arc<Content>`
  (architecture §13.1).

## The engine's pause menu has no Options or Key bindings row

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `shuyi::ui::screens::run::PauseMenu::new()`: Resume and
  "Back to the title" only, and no way to add a row.
- **Expected:** the architecture's pause menu (Options, Key bindings,
  Title), or a builder that takes a game's rows as `OptionsScreen` does.
- **What the game does (ticket 0403):** `Cancel` at the shell's top
  level saves and pushes the engine's `PauseMenu` as it is; its "Back to
  the title" pops the shell after another save. Options are on the
  title, and the Settings page comes with ticket 0407.

## Grid sheets have no cutter into named pictures (engine#3850)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs sheet`: the engine cuts a sheet's frames
  for a clip (`shuyi-animate`), a tileset by its `terrain-tiles` file and
  pictures for one id by a `picture-set` file, but has no file that names
  the cells of a plain grid sheet (an icon pack's 16-pixel grid) by id;
  `ImageRect::cell` gives a cell's rectangle with no gap between cells.
- **Expected:** a sheet description (picture, cell size, origin, gap)
  and names for its cells, read and checked by the engine, giving a
  `Picture` by name (engine#3850, proposal P18).
- **What the game does (ticket 0501):** `crates/game/src/skin/picture.rs`
  reads `files/skin/icons.ron`: its `sheets` describe each grid (picture,
  cell, origin, gap) and its `icons` name a cell by index (or a whole
  file) per icon id, checked against the image table with every problem
  at its line. Swap it for the engine's when engine#3850 lands.

## `play.ron` has no pointer step (engine 3472)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** a `play.ron` scenario that clicks a card. The script's
  steps (`crates/platform/src/script.rs`, `Step`) are `keys`, `pad`,
  `act`, `wait`, `crank`, `debug` and `drop`: no click, no pointer
  position, no wheel. `cargo shuyi frame-png` has the same steps.
- **Expected:** a pointer step (`click(x, y)`, or a click on a hit by
  its widget key and item), so a mouse-only game (ADR-0011) plays its
  scenarios the way a player does.
- **What the game does (tickets 0404, 0408):** the tools-only `click_`
  channels (`shell/cheats.rs`: `click_card_0`,
  `click_sidebar_bank__right_slot_0`): each click named reaches the shell
  as a `PointerInput` with that hit, one a frame, through the same code as
  the player's. The Harness tests click for real (`Harness::click` on the
  painters' hits). Drop the channels when engine 3472 lands.

## A modal over a running simulation (engine 2367, parked)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `Transition::Push` of a dialog screen: the screen under it
  gets no `update`, so the world under a question or the away report
  would stop (`cargo shuyi docs overlay`: an overlay lets the screen
  below show through, but only the top screen updates).
- **Expected:** an overlay screen that takes only its own actions and
  pointer, so the screen below keeps running (engine 2367, parked).
- **What the game does (ticket 0405):** every modal (the catch-up bar,
  the away report, Confirm, Quantity, the item menu's frame, the
  bank-full notice) is a `ModalView` the shell builds and paints over its
  own page (`shell/modal.rs`, `skin/glyph/modal.rs`): a `MODAL` hit over
  the dimmed page (its click closes the modal), one over the box, one per
  button and the close mark. The world, the sidebar and the header go on
  under it.

## Toasts, floating text and a message log (engine 4102, 3277, 2766)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs toast` finds no toast widget (only a
  quest skill's mention of one); `crates/ui` at the pin has no toast
  queue, no rising text and no message log.
- **Expected:** a HUD toast queue with merging by key and lifetimes
  (4102), text that rises and fades (3277), a message log (2766).
- **What the game does (ticket 0405):** `shell/toasts.rs` keeps toasts
  merged by key within 60 ticks, 180 ticks of life (600 for a rare find
  or a broken tool), at most five, each kind able to be turned off;
  floaters for skill gains over 60 ticks; the log's last 100 lines for
  the log page. Ages count the frame's ticks; the glyph skin paints them
  (`skin/glyph/toasts.rs`).

## No slot grid, no 2D focus, no pop-up menu at a hit

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs grid focus`, `cargo shuyi docs popup`:
  the widgets are lists (`ListCursor`, menus); nothing lays out hundreds
  of items as a grid of slots with a focus that moves in two directions
  (engine 2354, proposal P10), and nothing opens a small menu beside the
  hit a right-click landed on (proposal P14).
- **Expected:** a slot grid widget (its window, its hits, a 2D cursor and
  wheel scrolling), and a pop-up menu anchored to a hit.
- **What the game does (ticket 0406):** `pages/bank.rs` lays the slots
  out itself (`BankLayout`, 6 × 3 cells each), scrolled by its rows
  (`shell/scroll.rs`), with no cursor; the item menu is drawn by the
  bank's painter beside its slot (`MODAL` hits), and the shop's
  quantity picker by the shop's, both inside the shell (engine 2367,
  architecture §15).

## A held key or button never repeats a count, so quantities are buttons

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs repeat`: only the four moves repeat
  while held, and there is no double click (proposal P15).
- **Expected:** a held "+" that counts up, or a double click to buy one
  more.
- **What the game does (ticket 0406):** the shop's picker offers ×1,
  ×10, ×100 and Max (the most the purse, the stock and the bank allow),
  and Sell all sells a whole bank slot.

## The pointer has no right button and no modifier

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `PointerInput` (`crates/ui/src/input/pointer.rs`): the other
  mouse buttons are keys (`Key::is_mouse`) and `held` holds only the
  game's own actions, so a game with no action of its own (ADR-0011) sees
  neither a right-click nor a shift-click on the pointer.
- **Expected:** `PointerInput` saying which button clicked, and whether
  Shift was held, as data, with no action bound.
- **What the game does (ticket 0408):** the shell reads a right-click as a
  press of any key that `is_mouse()` among the frame's `pressed_chords`
  (no key is named), over the hit under the pointer. Shift-click is gone:
  Sell all is a button of the bank's detail and a row of the item menu.

## No scroll bar (proposed in `docs/ROADMAP.md`)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs scroll bar`: the lists scroll by the wheel
  and the focus only; none draws a bar to click or drag.
- **Expected:** a bar with arrows, a track and a thumb to drag, on a scroll
  panel or a `ListCursor`.
- **What the game does (ticket 0408):** `view/scroll.rs` (the window and
  the thumb's pixels), `shell/scroll.rs` (the wheel, the arrows, the drag)
  and `skin/glyph/scroll.rs` (the painter), for the sidebar, every page
  with a list or a grid, and the away report.

## A packed web build doesn't wait for its pack (ticket 0524)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi export web --release`, its page opened in Edge:
  "the game didn't load", every sound "not found" and pictures "not a valid
  PNG"; other runs never drew the title.
- **Expected:** the title. The page streams `<package>.pack` as the game starts;
  `BasicGame::start` (`crates/platform/src/basic.rs`) loads every file at once
  and never waits for `bundle().arrived("")`, though `Start::in_steps` could.
- **What the game does:** it is published from `cargo shuyi web --release`,
  which embeds the files and starts.

## `export.beside` and `web.music` are told apart by path, not by name

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi export web --release` with `beside: [(path:
  "private/files/music", name: "music")]` and `web.music: "music"`: SH1002,
  "which the package already holds".
- **Expected:** `in_web_build` (`crates/cli/src/export.rs`) to compare the name
  a folder ships under with `web.music`.
- **What the game does (ticket 0520):** `beside` names `music`, the folder that
  `private_assets.copies`, the build and CI's `private-files` action fill. An
  export from a checkout where none of them ran has no music.

## `wasm-opt` crashes on Windows with more than one thread (ticket 0524)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi export web --release` on Windows 11, Binaryen 133:
  "wasm-opt exited with a failure"; by hand, a segmentation fault.
- **Expected:** a package. With `BINARYEN_CORES=1` every level finishes, `-Oz`
  from 8.24 MB to 7.00 MB.
- **What the game does:** run it as `BINARYEN_CORES=1 cargo shuyi export web
  --release`. Never `wasm_opt: optional`, which would let an unoptimised program
  ship.

## The web build draws again between frames (ticket 0525)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** the web build in headless Edge at 240 calls a second.
- **Expected:** a call before the next frame is due to cost nothing. It draws the
  whole unchanged picture again (`WebFrame::Skip`, `app.present_again`,
  `crates/app/src/lib.rs`): 1.4 ms and 1.6 MB to the graphics card.
- **What the game does:** nothing yet.

## No lower frame rate without the focus

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `cargo shuyi docs background`: `Background` pauses, mutes or goes
  on; a window without the focus runs at the full frame cap.
- **Expected:** a cap in `Background`, for a game that is left open for hours.
- **What the game does (ticket 0521):** `session/system.rs` previews a cap of 30
  on `FocusLost` and gives the player's back on `FocusGained`.

## The window is drawn with two samples a pixel (ticket 0535)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** the game on Windows. `conf_from` (`crates/app/src/window.rs`)
  leaves miniquad's `sample_count` at its default, 1. miniquad 0.4.11's
  `gl_choose_fbconfig` counts a pixel format with no samples as lacking
  something when 1 is asked, so it takes the nearest that has them: 2 samples
  on Intel's driver 32.0.101.8860.
- **Expected:** no multisampling. The engine draws whole pixels, so it changes
  nothing on screen, and each pixel is written, kept and resolved twice: 1.6 to
  1.8 times the graphics chip's time a frame at 2560 × 1600.
- **The change asked for:** `sample_count: 0` in `conf_from`.
- **What the game does:** nothing; a game can't reach the window's settings.

## The flat rectangle under a picture that covers it (ticket 0535)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** any frame: `Renderer::draw_frame` (`crates/app/src/render.rs`)
  fills the console with the clear color, blended, before everything.
- **Expected:** the window cleared to that color inside the console, or no
  rectangle where the first items are opaque and cover it. With the game's
  ground (ADR-0016) it is one of the 2.1 to 3 times a pixel is blended, about a
  third of what is left with one sample.
- **What the game does:** nothing yet.

## A frame that is the same as the last is drawn again (ticket 0535)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** any still screen: `Macroquad::present` draws and swaps each frame.
- **Expected:** nothing drawn when the buffer, its pictures' revisions, the
  window's size and the clear color are the last frame's. `GlyphBuffer` compares
  already. The game would then have to let its lights change a few times a second
  and not in each frame: none of its pages has two equal frames now.
- **What the game does:** nothing yet.

## A painted picture is uploaded whole (ticket 0535)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `PaintedTextures::texture` (`crates/app/src/painted.rs`): a
  revision that moved uploads all of the picture, however little changed.
- **Expected:** a changed rectangle beside the revision, uploaded by
  `Texture2D::update_part`.
- **What the game does:** cuts its ground in 40 pictures, so 90 KB go up for a
  change and not 3.7 MB. That is enough for this game.

## No frame rate a player or a tester can see (ticket 0535)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** `Pacing::fps` is measured in every build and shown in none.
  `SHUYI_PERF` works in builds with debug tools only and has no graphics time.
- **Expected:** a line with the frames a second and the graphics chip's time a
  frame (an OpenGL timer query), by an option.
- **What the game does:** nothing yet.

## A laptop runs the game on its integrated chip (ticket 0535)

- **Engine rev:** `aec2415747a268641d67bf8253ec800192bcdad7`.
- **Command:** the game on a Windows laptop with two graphics chips.
- **Expected:** a choice for the game (`shuyi.ron`'s export) that puts
  `NvOptimusEnablement` and `AmdPowerXpressRequestHighPerformance` in the
  program's export table. Off by default: it wakes the fast chip and costs
  battery, and this game needs neither.
- **What the game does:** nothing. A player can choose the chip in Windows'
  Settings, Display, Graphics.
