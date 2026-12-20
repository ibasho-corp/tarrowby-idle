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
