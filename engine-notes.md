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
