---
name: shuyi-stage-field
description: Use when a game moves in real time, as snake does on a grid (ready, with fixed steps, TickSim, TickDriver, fixed point, records, the engine's Snake example), or asks for free movement, tile collision or a camera (parked). Not for a turn-based grid stage (shuyi-stage-grid) or for showing a turn game's moves (shuyi-animate).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
  waits_for: "1119 1120 1122"
---

# A real-time stage

**Real time on a grid is ready.** Shuyi Engine runs rules in fixed steps
(`cargo shuyi modules` lists `fixed ticks`, under Time, as `ready`), and
a grid stage may step in them (ADR-0148): a snake, a falling-block
puzzle, a light-cycle game, a maze chase. The engine's Snake example
(`examples/snake` in the engine's repository) is one, on the short path:
its rules a `TickSim`, stepped by a `TickDriver`, its record replayed by
`BasicTools::with_replay`. Build such a game as *Steps* says.

**Parked:** free movement off the grid (`modules` lists `top-down free`
and `side view`, under Perspective, and `movers`, under Bodies and
motion, as `parked`), tile collision and a camera that follows. A game
that needs one of those is not built without telling the person who
asked for it what is parked: *What is parked* says what, and *Steps*
keeps its world ready for them.

## When to use it

- Someone asks for a game that moves in real time on a grid: snake, a
  falling-block puzzle, a maze chase.
- Someone asks for a platformer or a top-down action game: say what is
  parked, and keep its world ready for it.
- A turn-based game needs a part that runs on its own clock.

## When not to

- A game played turn by turn on a grid: `shuyi-stage-grid`.
- Showing a move happen (a walk, a sprite's frames): `shuyi-animate`.

## What exists today

- **Fixed steps.** The platform turns real time into fixed simulation
  steps, 60 a second, at most 4 in one frame (a late frame slows the
  game down rather than piling steps up). A screen reads the steps due
  this frame as `FrameInput::ticks()`: 0 to 4, and 0 while the game is
  suspended.
- **Rules in steps.** A stage's rules implement `TickSim`
  (`shuyi_core::tick`): each step gets a `TickInput`, what the player
  pressed, held and released, and answers with events. A `TickDriver`
  (`shuyi::ui::tick`) steps them `ticks()` times a frame and gives each
  press and release to one step (`shuyi-input`). A `TickRecord`, a run's
  seed and each step's input, replays to a hash a step with
  `tick::replay`.
- **Luck and hashes.** `SimRng`, kept in the state, and
  `shuyi_core::state_hash`, which is the same on every machine for a
  state whose maps are ordered.
- **Tile maps.** `Grid`, `Pos` and `Dir`, and the `.map` text format
  for a map's tiles (`shuyi-stage-grid`).
- **Fixed point.** Whole numbers with a fraction of a pixel, never
  floats, in `shuyi_core::prelude`: `Fx`, 1/256 of a pixel, for a
  position, a speed or a size (`Fx::from_px(3)`, and `floor_px()` for
  the pixel it lies in); `FxVec2`, a point or a speed (`length`,
  `normalize`, `scale_toward_zero` for friction); `FxRect`, an area
  (`overlaps`, `contains`); and `Angle`, a direction in 256 steps a turn,
  clockwise on the screen (`FxVec2::from_angle`, `Angle::atan2`). The
  book's *Positions and angles* (`rules-as-commands.md`) says how they
  round.
- **Things by id.** `Arena<T>` and `Id<T>`, in `shuyi_core::prelude`:
  plain structs named by generational ids (step 4).
- **The tools.** `run`, `scene` and `frame-png` work on any screen.
  `replay` runs a record by the game's own code: a game's tools give it
  with `GameTools::replay`, a hash per step in a `ReplayRun`. The engine
  builds that run for a turn game (`replay::turns`) and for a tick game
  (`replay::ticks`); on the short path, `BasicTools::with_replay` plays a
  `TickRecord` from the first state the game builds of its part and the
  record's seed.

## What is parked

Free movement off the grid, tile collision and boxes, movers that step a pixel at a time and say
what they hit, triggers, a top-down controller as data, and a camera
that follows with a dead zone and parallax.

## Steps

A game on a grid in real time is built this way, as the Snake example is;
one that moves freely keeps its world in the same shape until the parked
parts come:

1. **Keep the world's rules in `crates/rules`**, pure, behind the same
   fence as a turn game's (`shuyi-gates`): no I/O, no clock, no floats,
   no luck but a `SimRng` in the state, `BTreeMap` for maps.
2. **Step the rules once per step due**, as a `TickSim`, with a
   `TickDriver` in the screen: `driver.update(&mut self.rules, input)` in
   its `update`, and `driver.clear()` in its `covered`. The rules never
   read `dt`: `input.dt()` is how long a frame took, which differs from
   machine to machine. Only a skin reads it, to show motion between
   steps.
3. **Count in whole tiles, or in fixed point.** On a grid, a thing
   stands on a tile: its position is a `Pos` and it moves by a `Dir`, a
   tile at a time when its timer fires, as Snake's body and food do.
   Off the grid, a position is an `FxVec2` and a speed an `FxVec2` per
   step (`FxVec2::from_px(2, 0)` is two pixels a step), added
   each step; slow one with `scale_toward_zero`, never `*`, so a speed
   going left stops as one going right does. A box is an `FxRect`, and a
   skin draws a thing at `pos.floor_px()`. Either way, time a rule with
   `shuyi_core::timer`'s `Countdown` and `Every` in the state, advanced by
   one in each step of `FrameInput::ticks()`: a cooldown of 30 steps is
   half a second.
4. **Keep the world's things in an arena.** Motes, enemies and shots are
   plain structs in an `Arena<T>` (`use shuyi_core::prelude::*;` in the
   rules crate names it), a field of the state: one
   thing names another by the `Id<T>` that `insert` gave, an id of a
   removed thing never names anything again, and `iter` visits them in id
   order on every machine. It saves with the state and hands out the same
   ids after a load, and `dump()` writes one line per live thing for a
   test or a person. The dump the tools read (the `scene` answer's data,
   given with `Scene::with_data`) is the arena's serde form instead, free
   slots and generations included: with `shuyi-core/schema` on, `Arena<T>`
   and `Id<T>` have a JSON Schema, so the state derives `JsonSchema` with
   its arena in it. An id is a 64-bit integer there; JavaScript reads it
   as a `BigInt` made from the number's digits (a `JSON.parse` reviver's
   `context.source`, or a parser that keeps integers whole), never a
   plain number: `JSON.parse` alone rounds it first.
5. **Read input from the step.** The rules read the `TickInput` each
   step gets, never the frame's actions, so a test, a bot or a replay
   can give the same input without a screen. It names actions by
   `ActionId`, an action's place in the game's list (`action.id()`, with
   `shuyi::ui::tick::ActionIds`, in the game's crate).
6. **Keep a record.** The seed and each step's input are enough to play
   the world again: `TickDriver::recording` keeps a `TickRecord`. A test
   of the rules replays one with `tick::replay` and compares the hashes,
   and the game's tools give `cargo shuyi replay` a hash per step
   (`shuyi-debug-replay`): on the short path, `BasicTools::with_replay`
   with the first state and the outcome, the scene (`with_scene`), the
   events (`with_events`) and a `--seed` (`with_seed`) beside it, as
   the engine's Snake example gives them.

## When it fails

Branch on the answer's `code`, never its message, and read its page
with `cargo shuyi explain <code>`:

- `SH2103`: the rules use what their fence bans: a float (count in whole
  numbers), a clock (count steps), a `HashMap` (use `BTreeMap`).
- `SH3001`: the game's tools don't offer an operation: `replay` before
  they have `BasicTools::with_replay` (or a `GameTools::replay`).
- `SH0003`: `shuyi add` named a module that isn't built yet.

## Worked example

The engine's Snake example (`examples/snake`; `cargo shuyi docs snake --kind example` finds
its files at the game's engine revision): its rules
(`src/rules.rs`) are a `TickSim` timed with `Every`, its board screen
(`src/screens.rs`) steps them through a `TickDriver` that records a
`TickRecord`, its tools (`src/tools.rs`) give `BasicTools::with_replay`
and two pilots for `playtest`, and its tests (`tests/it/`) play it at 30
and 60 frames a second and replay its record to the same hashes. Its
`README.md` walks through each file. The engine's Trails example
(`examples/trails`) is another, of eight riders, online in a room
(`shuyi-net`). A free-moving stage's example comes with the parked parts.
