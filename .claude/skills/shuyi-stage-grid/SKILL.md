---
name: shuyi-stage-grid
description: Use when writing or changing a turn-based grid game's rules, commands, terrain, map or stage screen, or the scene data its tools show. Covers rules in a pure crate over TurnRules, the `.map` format, and the glyph skin painting a MapScene. Not for real time (shuyi-stage-field), bots (shuyi-balance-bots) or a bug a record shows (shuyi-debug-replay).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# A turn-based grid stage

A grid stage is three things kept apart: the **rules** (a pure crate:
the state, the commands it takes, the events they make), the **map** (a
text file the rules read), and the **screen** (it sends the player's
actions to the rules as commands, and paints what they say through a
skin). The same seed and the same commands always play the same game,
so tests, bots and replays all rest on the rules alone.

`shuyi new <dir> --template grid` makes one: `crates/rules/src/lib.rs`
(the rules), `crates/game/files/stage.map` (the map) and
`crates/game/src/stages/top_down_grid.rs` (the screen, with its tools in
`top_down_grid/tools.rs`). Start from it.

## When to use it

- Writing or changing a grid game's rules: a command, a terrain, a way
  to win or lose.
- Changing the map, or reading a map's errors.
- Changing what the stage shows, or the scene data its tools answer
  with.

## When not to

- A stage that moves in real time: `shuyi-stage-field`.
- Bots that play the stage, and balancing it: `shuyi-balance-bots`.
- A record that plays differently than it should: `shuyi-debug-replay`.
- A screen that isn't a map (a menu, a title): `shuyi-screen`.

## Steps

1. **Change the rules first, with a unit test**, in `crates/rules`. The
   state implements `shuyi_core::TurnRules`:
   - `check(&self, &Command)`: whether the command may be sent now, or
     the `Error` that says why not;
   - `apply(&mut self, &Command)`: the command played, its `Event`s
     returned; it refuses what `check` refuses;
   - `legal_commands(&self)`: every command `check` takes now, in a
     fixed order (bots pick from it);
   - `outcome(&self)`: how the game ended, once it has.

   and `shuyi_core::Sides` says whose turn it is (`side_to_move`) and
   which turn (`turn`). Run the rules' tests alone:

   ```bash
   cargo test -p <game>-rules
   ```

2. **Change the map** in `files/stage.map`, and read it back:

   ```bash
   cargo shuyi import crates/game/files/stage.map
   cargo shuyi check
   ```

3. **Change the screen** last: what a command does on screen comes from
   the events and the state, never from the screen's own sums.

4. **Look at it.** `scene` answers with the map as text and the stage's
   data; `--path` reads one value of the data by JSON Pointer, `--shape`
   its JSON Schema; `frame-png` draws it:

   ```bash
   cargo shuyi scene --script "Enter Right" --json
   cargo shuyi scene --script "Enter Right" --path /hero/x
   cargo shuyi frame-png stage.png --keys "Enter Right"
   ```

5. **Run the gates** (`shuyi-gates`): `lint` checks that the rules stay
   pure.

## The rules

- **The state changes only through commands.** A command is plain data
  (`Step(Dir)`); `apply` is the only `&mut self` method the game calls.
  Anything that happens is an event the screen reads afterwards.
- **No luck but the `SimRng` kept in the state.** Seed it when the state
  is made (`SimRng::new(seed)`) and draw from it with `roll_below(n)` or
  `roll_percent()`. Never the `rand` crate (its minor releases may
  change its values) and never a clock. Rules that take any luck can
  take a `RandomSource`, so a test hands them a `ScriptedRng` with the
  rolls it wants.
- **Count turns, never time.** A rule that waits ("the door opens on
  turn 5") counts turns or commands, with `shuyi_core::timer`'s
  `Countdown` and `Every` in the state, advanced by one each turn in
  `apply`, or once per step of `FrameInput::ticks()` in a game that
  steps. The rules never read a frame's `dt` or the clock.
- **Ordered maps only**: `BTreeMap` and `BTreeSet`. The state's hash
  (`shuyi_core::state_hash`, which replays compare) must be the same on
  every run.
- **Whole numbers only**: tiles, turns, hundredths. No `f32` or `f64`.
- The rules crate depends on `shuyi-core` and `shuyi-assets` alone, and
  never reads a file: the game crate hands it the map's text.

`crates/rules/clippy.toml`, the `deny(clippy::float_arithmetic)` at the
top of `lib.rs` and `tests/layers.rs` turn these into errors, and
`cargo shuyi lint` reports them (`shuyi-gates`).

## The grid kit

All in `shuyi_core` (the game crate names it through `shuyi`):

| Item | What it is |
| ---- | ---------- |
| `Pos`, `Dir` | a tile (`Pos::new(x, y)`, `step(dir)`, `Pos::manhattan`), and the four steps, `Dir::ALL` in a fixed order, `dir.opposite()` the way back |
| `Grid<T>` | a rectangle of tiles: `get`, `get_mut`, `in_bounds`, `positions`, `neighbors4` |
| `TerrainId` | a terrain, a number the game names (`TERRAIN_NAMES` in the template) |
| `TerrainNames` | the game's names of its terrains, by `TerrainId`: `TerrainNames::new(&["floor", "wall"])` in a `const`, `named(word)` and `name(id)` |
| `TileSet` | a set of tiles of one grid |
| `reachable(w, h, start, budget, cost)` | where a walker can go on a budget, as a `Reach`: `cost`, `contains`, `tiles`, `path_to` |
| `flow_field(w, h, goals, cost)` | how far every tile is from the nearest goal |
| `find_path(w, h, from, to, options, cost)` | the cheapest path from one tile to another, an A\* that stops at the goal, as a `TilePath` (`tiles`, `cost`, `reached`); `PathOptions::default()` is four-way, `.with_partial(true)` gives the path to the nearest tile when the goal is out of reach |
| `Dir8`, `Topology`, `Diagonals`, `Corners` | eight-way moves: `Pos::step8`, `Grid::neighbors8`; `Topology::Square8(Diagonals::OCTILE)` (10 and 14) or `Diagonals::KING` (1 and 1), no cutting corners by default; pass it to `reachable_on`, `flow_field_on` or `PathOptions::with_topology`, and check one move with `topology.step_weight(from, to, open)`. Four-way (`Topology::Square4`) is the default |
| `strike_area(stops, ranges)`, `strike_area_from(w, h, at, ranges)` | the tiles a piece can strike from where it can stop, or from where it stands; `ranges` are inclusive Manhattan `(min, max)` pairs |
| `Threats<P>` | each piece's `Threat` (its id, its area): `reaches(tile)`, `safe(tile)`, `zone()`, and `danger(tile, forecast)` |
| `GoalDistance<K>` | how far a piece walks from a tile to the nearest goal, one `flow_field` per movement kind, a goal's tile free to enter |
| `TacticsOrder<H>` | a planning bot's candidate order: each piece's best strike, its step towards the goals, its step to safety, and the end of the turn kept within the cap, from the game's `OrderHooks` (the `shuyi-balance-bots` skill) |
| `History<R>` | the first state and every command since: `push`, `state_at(n)`, `replay`, `rewind_to(n)` |

A cost function answers what entering a tile costs, or `None` when it
can't be entered. Every search breaks ties the same way every time.

## Luck

The rules' luck is a `SimRng` kept in the state; a rule takes
`&mut impl RandomSource`, so a test hands it a `ScriptedRng`. Never write
`next_u32() % n` (biased) or take values from the `rand` crate. The
helpers, each a fixed number of draws that never changes (ADR-0143):

- `range(1..7)` for a die, `chance(1, 4)` for one in four;
- `pick(&free_tiles)` for a pickup's tile, `index(len)` for an index;
- `shuffle(&mut deck)`, and `pick_weighted(&[(3, a), (1, b)])`;
- `binomial(n, 1, 1000)` for how many of `n` tries succeed, in at most
  256 draws, and `counts(n, &weights, &mut out)` to split `n` tries over
  outcomes, a `binomial` a weight: time skipped in one step (ADR-0249);
- `Bag::new(items)`, kept in the state, deals each item once before
  any repeats (a "7-bag" of pieces).

Keep one stream per purpose, `SimRng::stream(seed, "loot")`, so a new
draw for one never moves the others' replays, and `rng.fork("level")`
for a sub-task.

## The map

The `.map` format (`shuyi_assets::grid_map`): a RON header, a `---`
line, then one character per tile, top row first.

```text
(
    name: "The stage",
    legend: { '.': "floor", '#': "wall", '>': "goal" },
    features: { (1, 6): Hero, (6, 3): Wanderer },
    look: (props: { (10, 0): "lamp" }),
)
---
############
#.........>#
#....##....#
############
```

- `legend` maps each character to a terrain's name, which the rules'
  `TERRAIN_NAMES.named(word)` turns into a `TerrainId`.
- `features` puts the game's own things on tiles (`Hero`, a sign, a
  chest): a serde type of the rules' that implements `MapFeature`.
- `look` says how a skin with pictures paints the map, and the rules
  never see it: `tiles`, which tile look (`"outdoor"` unless it says);
  `light`, which light (`"noon"`); and `props`, pictures placed by hand
  on tiles, a tile `(x, y)` to a name. A tileset's look draws each name
  (`tileset::Look::props`, an `ImageRect`) standing on its tile, its
  bottom on the tile's and centred across, so a lamp two tiles tall
  reaches over the tile above; a name the look lacks draws nothing. Use
  them for what no terrain says goes there (a lamp at a gate, a
  signpost), never for what the rules read: that is a feature. A place
  off the map is a problem at its line.
- A `MapFormat` says which tile looks a map may name and how big it may
  be. `grid_map::parse(file, text, &FORMAT, |n| TERRAIN_NAMES.named(n))`
  reads it,
  every problem with its line and column.

A map can read and still make no stage (no goal, two heroes). The
rules' constructor (`Stage::new`) says so, and the stage's `own`
function hands that to `check` as the file's error.

## The screen

The stage screen holds the rules' state and sends commands:
`UiAction::Right` becomes `Command::Step(Dir::Right)`. A click on one
of the four tiles beside your piece (`GridSkin::tile_at`, a press and a
release on the same tile) sends the same `Command::Step`, so a stage
played with the pointer keeps the same record. It keeps the commands
and events it sent, for its tools. It never moves a piece itself.

What it shows is plain data, and a skin paints it:

- `MapScene<U>` (`shuyi::prelude::grid`): the visible tiles' terrain
  (`set_terrain`) and the units on them (`push_unit`), each a `MapUnit`
  of the game's (`id`, `pos`, `text`). `Camera::centered_on` picks the
  visible part.
- `GlyphSkin` paints a scene, two glyph cells a tile, through `Looks`
  (the palette, the game's `Terrains`, the map's lights). The game's
  `UnitPainter` paints its units between the skin's layers.
- `TerrainLooks` is the game's `Terrains`, a `const` of two tables:
  the rules' `TERRAIN_NAMES` and, by `TerrainId`, each terrain's
  `TerrainGlyphs::new(glyphs, fg, bg)`, one for each name. The template's
  is `TERRAINS`; a game writes no `impl Terrains` of its own.
- The lines round the map are a view of their own (`StageView`), their
  text asked for by key from `files/en.ron`.

Tests read the scene, the view or the state, never cells and colors,
unless they test a look.

## The stage's scene in the tools

The stage's `Tools` (`top_down_grid/tools.rs`) give the contract its
scene: `Scene::new(screen, "grid map", scene.to_text(&TERRAINS))
.with_data(&data)`, where `data` is `StageData`: the rules' whole
`Stage` (`#[serde(flatten)]`), its `seed` and its `commands`. Its keys
are serde's: `turn`, `hero` (`x`, `y`), `wanderer`, `goal`, `outcome`
(`null`, or `{"Won":{"turn":3}}`), `map`, `rng`. `scene --json` answers
with it at `/result/scene/data`, and `run --json` too; `scene --path
/hero/x` answers one value, at `/result/value`, and `scene --shape` its
JSON Schema, at `/result/shape`.

A field added to `Stage` shows there with no other change. `Stage` and
the types it holds derive `JsonSchema` under the rules' `schema` feature
(`#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]`), which
the game's `tools` turns on: a type of the rules' own that `Stage` holds
needs that line too, or the tools don't build. What lives on the screen
and not in the state goes in `StageData`.

## When it fails

Branch on the `code`, and read its page with `cargo shuyi explain
<code>`:

- `SH2008` from `import`: a character the legend lacks, a feature the
  rules don't know; the error has its line and column.
- `SH2001` from `import`: the header's RON doesn't read.
- `check` with an error and no code: the map reads, but the rules make
  no stage of it (its message says why). A map's own errors come with
  their code and line from `check` as from `import`, on the map's path
  (`files/stage.map`).
- `SH2103`, `SH2104` from `lint`: the rules broke their fence
  (`shuyi-gates`).
- `SH3001`: the game's tools don't offer the operation: a game with no
  stage's `Tools` has no `playtest` or `replay`. A `scene` with no scene to
  give isn't an error: its `limits` say why.
- `SH0005` from `scene --path`: the pointer names nothing; the message
  lists the keys there are (`scene --shape` lists them all).

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game: `import` reads
the map; a character the legend lacks fails it with `SH2008` at its
line and column; a second goal makes `check` fail; then a new rule, no
step straight back, goes into the rules with its unit test, `scene`
shows the step refused, the bots still play, and `lint`, `fmt`, clippy
and the tests pass.

A whole turn-based grid game is the engine's Hello, Grid example
(`examples/hello-grid` in the engine's repository; `cargo shuyi docs
hello grid --kind example` finds its files): its rules over `TurnRules`
in `src/rules.rs`, its stage screen in `src/screens/stage.rs`.
