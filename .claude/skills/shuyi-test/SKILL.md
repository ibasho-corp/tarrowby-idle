---
name: shuyi-test
description: Use when adding or changing rules, a screen or a stage, when a change needs a test, or to see a frame without a window. Covers unit and property tests, the headless Harness, the contract in tests, snapshots and frame pictures. Not for pre-commit checks (shuyi-gates), a bug a record shows (shuyi-debug-replay) or difficulty (shuyi-balance-bots).
license: MIT OR Apache-2.0
metadata:
  version: "1.8"
---

# Test a game

Tests are the review: a change is done when a test proves it. A game on
Shuyi Engine is tested without a window or a sound card. The rules are
plain functions of their state. The game runs headless in the engine's
Harness, frame by frame. A frame is text a test can read, and a PNG you
can look at.

## When to use it

- A rule changed or was added: test it with commands in, state and
  events out.
- A screen or a stage changed: play it through the Harness and read what
  happened.
- A look changed: keep a text snapshot, or look at a picture of the
  frame.

## When not to

- The checks to run before a commit: `shuyi-gates`.
- A bug a record reproduces, or two runs that differ:
  `shuyi-debug-replay`.
- A frame that is too slow, or a stage that stutters: `shuyi-perf`.
- How often bots win a stage: `shuyi-balance-bots`.

## Which test for what

| What changed | Its test | Reads |
| ------------ | -------- | ----- |
| A rule | a unit test in the rules crate (`crates/rules`) | the state and the events |
| Something true of every input | a property test (`proptest`) | the state |
| A screen, a stage, a flow between screens | a Harness test in `crates/game/tests/` | the screens, the screen's state or view |
| What the contract answers | a test calling `shuyi_cli::contract::*` | the answer |
| A look: layout, words on screen, colours | a text snapshot kept in the repository, or `frame-png` | the frame |

Tests run on many threads at once, one a core, and share nothing. A debug
build counts its heap (`shuyi-perf`), which adds a few nanoseconds to each
allocation of a test, as many on every core as on one. To turn it off, and
lose the heap in `perf` and `bench`, see *A game with its own allocator*
there.

Tests of what happened read the state or the view, never the frame: a
new word or colour must not break them. Only tests of a look read cells,
colours or the frame's text.

## Steps

1. **The rules first.** In `crates/rules`, a test builds a state (its
   map from a string, its luck from a seed), applies commands with
   `TurnRules::apply`, and checks the events, the state and the
   `outcome`. Check a refused command too: `check` refuses it and
   nothing changes. The same seed and the same commands always give the
   same state, so a test never flakes.

   Rules that step in time (a `TickSim`, `shuyi-stage-field`) are tested
   the same way, with a `TickInput` a step in place of a command: a
   `TickRecord` played with `tick::replay` gives the same hash at every
   step, and a Harness test steps the stage at 30 and at 60 frames a
   second and checks it moved as far. The engine's Snake example
   (`examples/snake`, its `tests/it/frames.rs` and `tests/golden.rs`)
   does both.

2. **Properties.** Add `proptest = "1"` under `[dev-dependencies]` of the
   crate it tests (never `[dependencies]`: the rules may hold no outside
   luck). A property holds for any input: any seed and any steps give the
   same state twice, a piece stands only on open tiles, a score never
   goes down.

3. **The game through the Harness.** On the short path,
   `game::game().harness()` starts the game at its first screen with no
   window. A test drives it and reads it:
   - `keys("Enter Right")` presses and releases each key chord in turn,
     `pad("South")` each controller button, `act(UiAction::Confirm)`
     whatever key the player bound to an action, `wait(0.5)` lets time
     pass, `hold(chord, seconds)` holds a key;
   - `screens()` is the stack, `top_screen()` its top's name,
     `screen::<T>()` the screen of type `T` (one that gives `as_any`),
     `ctx()` the shared context, `sounds()` the sounds asked for,
     `quit_requested()` whether the game asked to quit, and `snapshot()`
     the frame as text.

   Key names in a test are the Harness's test-script names, pressing the
   game's default keys (`files/keymap.ron`): input to a test, not game
   code. A game with stages seeds them: a `grid` game's stage tools give
   `Tools::harness(seed)`.

   To record a session and play it to any frame, for a bug across screens,
   the music or the saves: `Harness::start_recording(game::game().start())`,
   then `Harness::from_session(start, record, Stamps::Check)` and
   `play_to(frame)` or `play_all()`, whose answer names the first frame that
   happened differently. The book's chapter on testing, *Recording a session*,
   shows it.

4. **The contract in tests.** The template's tests call the operations
   as library functions with the game's tools: `check(&tools,
   &CheckInput::default())`, `run(&tools, &input)` with `input.script =
   keys("Enter Right")`, `playtest`, `replay` and `import`, each answer's
   `ok`, `result` and `limits`. `crates/game/tests/` in a new game shows
   them.

5. **The game's scenarios: `play.ron`.** Read `cargo shuyi verify
   --guide` first: what the game is, its controls by screen from its
   keymap, how it is won and lost, and its scenarios. Then add a scenario
   to `play.ron` (at the game's root) for each thing the game must do: a
   name, the start options, the steps as a script writes them
   (`act("Confirm")`, `keys("Enter Up")`, `wait(0.5)`), and what must
   hold after them, each at a pointer into `run`'s answer:

   ```ron
   (name: "starts at three cells", steps: [act("Confirm")],
    expect: [Is("/scene/data/length", "3"), Is("/top_screen", "stage")]),
   ```

   `Is` compares a value, `Has` wants one, `Exists` wants the pointer
   there, `Holds` finds an item in a list or a word on the `/frame`.
   `cargo shuyi verify` plays each in a fresh game and must pass: the
   verdict is the engine's, never "it works" on your word. A game made
   before its template ran `verify` in CI has no such step: add `cargo
   shuyi verify` to its CI's steps after the tests. A failure names the expectation, the value found and the
   frame. Never write the controls in `play.ron`: the guide reads them
   from the keymap.

   **Done means the ship bar holds.** `cargo shuyi verify --complete`
   plays the scenarios, then checks `play.ron`'s `ship:` part by part
   through the game's tools: title, menus by Confirm (`ship.play`),
   pause (a screen, or `ship.pause_at`: a scene pointer true while a
   pause drawn over play is open), settings with rebinding, the HUD's values in the scene
   (`ship.hud`), a scenario won and one lost, restart, enough levels
   (`ship.levels: (at: "/scene/data/levels", min: 3)`), music and sounds
   in `audio.ron`, credits, no `{{` or `TODO` left, a web export that
   builds. Each part missing has its code (`SH2201`–`SH2213`): run
   `cargo shuyi explain <code>`, fix the game, run it again. Fix the
   game, never the bar: lower it (a `min`, a screen's name) only when the
   game truly differs.

6. **A look as text.** `h.snapshot()` is the frame as text. Compare it
   with a file kept in the repository, written only when asked (an
   environment variable the test reads), and read the new file before
   keeping it. A changed word or layout fails it; write it again only if
   the change was meant.

7. **A look as a picture.** Render a frame with no window, and look at
   it:

   ```bash
   cargo shuyi frame-png stage.png --keys "Enter Right"
   cargo shuyi frame-png stage.png --keys "Enter Right" --scale 2 --seed 3
   ```

   `--keys`, `--pad`, `--act` and `--wait` are the steps, `--scale` the size,
   `--target <id>` a target's display (a one-bit one, such as the
   Playdate's, needs the game's one-bit skin), and the game's own
   options (`--seed`) follow (`cargo shuyi frame-png --help` lists
   them). The picture is for review: tests read state.

   Motion is checked with a sheet: `--every <seconds> --count <n>`
   paints `n` frames, the first right after the steps, as one picture
   with each frame under its time (`+50ms`):

   ```bash
   cargo shuyi frame-png walk.png --keys "Enter Right" --every 0.05 --count 8
   ```

   A moving picture is a clip: `clip` plays the game as `run` does and
   writes the frames from `--from` to `--to`, every `--stride` frames, as
   a GIF (`clip.gif`). The same replay gives the same bytes, its answer's
   `digest`. To show a feel choice, `compare` plays one replay twice, a
   field of one of the game's RON files set to `--a`, then `--b`, and
   writes the two clips side by side, with the scene's numbers that
   differ at the end:

   ```bash
   cargo shuyi clip jump.gif --keys "Enter Space" --frames 60 --stride 2
   cargo shuyi compare --file tuning.ron --field first_period --a 8 --b 6 --keys "Enter" --frames 120
   ```

   Show the GIF to whoever decides; don't read pictures in a test.

   Then change the data file with `patch`, the way an agent changes one:
   never by rewriting the file. First `cargo shuyi patch tuning.ron`
   with no ops answers its `hash`; send that as `--base` with RFC 6902
   ops whose values are RON text:

   ```bash
   cargo shuyi patch tuning.ron --base <hash> --ops '[{"op": "replace", "path": "/first_period", "value": "6"}]'
   ```

   It keeps the file's comments, refuses a file changed since (`SH3021`:
   read it again) or a value the game's formats don't read, and answers
   `inverse`, the ops that undo it, to send back with `base` set to its
   `hash`.

8. **Play it live, headless.** The engine's MCP server keeps one game
   running between calls: `start` (with the game's options), `step` (a
   script, then idle frames), `scene` (the scene and the log; `path`
   reads one value of its data by JSON Pointer, `shape` its shape),
   `frame_png` (a picture of the frame now; with `every` and `count`,
   a sheet of frames over time, the session left after the last), `events`, `perf` (the
   frames' times, `shuyi-perf`), `reset` and `stop`. Call `start` again after changing the game's code.
   `cargo shuyi run --script "Enter Right" --frames 30` gives the same
   answer once, for a script.

   Step with `answer: "new"` and `expect`, the last answer's `run`,
   `frames` and `unframed`: `{ "script": …, "answer": "new", "expect":
   { "run": 1, "frame": 14, "unframed": 0 } }`. `unframed` rises at a
   `debug` step, which changes the game with no frame, and at a step
   that stopped part way (`SH0001`, its answer what played: plan on
   from it). The answer then holds only what is new since the
   last (the events, sounds and log lines after it; the scene whole only
   when it went to another screen or kind, else `scene_unchanged`, or
   `scene_patch`: apply each patch, in order, to the scene's data you
   hold, and take `scene_text`, when it is there, as its new text), and
   a step on a game that moved
   since (a `reset`,
   another call) plays nothing and answers `SH0009`: read the scene
   again, then plan. `new_problems` above 0 means the log gained a warning
   or an error: the limits name the first.

   To wait for the game rather than guess a `wait`, step `until` a value
   of the scene: `{ "script": …, "until": { "path": "/hero/landed",
   "equals": true }, "max_frames": 600 }` runs frames after the script
   until the scene's data there equals the value, and answers `until`:
   `met` and the `frame` it stopped at (`met: false` once `max_frames`
   ran). One call, not a `step` and a `scene` a guess; a path that names
   nothing answers `SH0005`.

9. **A running build, in its window.** The headless runs above test a
   change. To look at what only the window shows (the real renderer, its
   size, a stutter), attach to a debug build that is running:

   ```bash
   SHUYI_LINK=0 cargo run --features link
   ```

   The game crate's `link` feature turns the live link on, in a debug
   build only; `SHUYI_LINK` is the port (`0` takes a free one). Its log
   gives the address and the token, in a line ending `listening on
   127.0.0.1:<port>, token <token>`. Then:

   ```bash
   cargo shuyi attach 127.0.0.1:<port> --token <token> --act Confirm --screenshot shot.png
   ```

   plays the steps as a player's input (`--keys`, `--pad`, `--wait`, and
   `--act` presses an action by its key), then answers with the screens,
   the frame as text and the log (`--log-since` the last `log_next`
   reads on), and writes the window's picture to `shot.png`. Waits count
   the build's own frames. It changes nothing else in the build; start
   the build again after changing the code.

   With MCP, attach the session instead and keep the link between calls:
   `start` with `link` (`{ "address": "127.0.0.1:<port>", "token":
   "<token>" }`), then `step`, `frame_png` (the window's picture) and
   `scene` (the frame as text) as on a headless game. The link has no
   scene, events or sounds, `reset` is refused, and `stop` leaves the
   build running.

10. **Run them:** `cargo test --workspace`, or one file with `cargo test
   -p <crate> --test <name>`. A game's CI runs every test on every pull
   request.

## Proving a level winnable

A puzzle's levels are proved in the game's tools' `check`, so
`cargo shuyi check` fails on a level no line wins. The engine's level
solver, `shuyi::core::prelude::solve(&start, goal, Limits::DEFAULT)`, searches
every line from the level's start, shortest first, for an outcome `goal`
accepts (the state must be `Clone + Eq + Serialize`). It answers:

- `Solve::Solved { commands, .. }`: a shortest winning line, which also
  replays as a test's commands. `check` reports nothing.
- `Solve::Exhausted`: every listed line was tried and none wins. A proof
  the level can't be won only when `legal_commands` lists every command
  the game allows; otherwise "not found among the listed ones".
- `Solve::LimitReached`: the search stopped first. It proves nothing
  either way. A state that keeps its turn number (or an undo history)
  never repeats, so a level a piece can walk forever ends here rather
  than in `Exhausted`.

A state with a turn number and no luck gets a key: implement
`shuyi::core::prelude::SearchKey` (`type Key: Serialize + Eq`, ordered maps and
sets only; `fn search_key(&self) -> Self::Key`) with everything
`legal_commands`, `apply` and `outcome` read and nothing they don't, and
call `solve_keyed` with the same arguments. Each place is searched once,
and the line is still a shortest one. Two states with equal keys must
have the same legal commands, children and outcome: a turn limit
`outcome` reads is in the key, and so is an RNG the rules draw from. A
game whose luck moves every turn keeps `solve`: its key would differ at
every step.

For `Exhausted`, `check` returns a `ContentError` on the level's file,
saying how many states were tried. For `LimitReached`, it returns one
marked `.as_warning()`: `shuyi check` lists it under `warnings` and
still answers `ok`, since the search proved nothing. An
`Err(SolveError)` is a bug in the rules (a listed command `apply`
refused): return it as the tool's error, not as a `ContentError`. The
search plays luck as the state holds it, so a line is a line for that
seed. A `grid` game's `check` does this already (`prove_stage`, in its
stage's `tools.rs`).

A level won along one line can still trap the player beside it.
`shuyi::core::prelude::check_no_dead_ends(&start, goal, limits)` (and
`check_no_dead_ends_keyed`, with a key) makes every reachable state and
answers `Liveness::Live` (no state the game hasn't ended has lost the
way to `goal`), `Liveness::DeadEnd { commands, dead, cut, .. }` (a
shortest line into a proven dead end: a `ContentError` naming it), or
`Liveness::LimitReached` (no proof: a warning). An ending is never a dead
end; `|_| true` as the goal checks for softlocks. A state whose luck or
turn changes every step never repeats, so such a game only reaches
`LimitReached`: check puzzles with a key and no luck.

## When it fails

A test panics with its message. The contract's commands answer with a
`code`: branch on it, and read its page with `cargo shuyi explain
<code>`.

- `SH0001`: the command is wrong, such as a key name the Harness
  doesn't know (`--keys: unknown key chord`); the answer's `help` lists
  the steps it takes.
- `SH3001`: the game's tools don't offer the operation (a playtest or
  a replay for a game with no rules).
- `SH3005`: the game's tool program didn't build: the answer ends with
  the compiler's output.
- `SH1005`: `attach` found no build listening: start it with the link
  first. `SH0004`: the token isn't the build's latest.
- `SH0005`: `scene --path` names no value; the message lists the keys
  there are.

A `run` that is `ok` but whose `limits` say "no scene" ran on a screen
that shows none: open the stage first (`--script "Enter"`).

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game. It adds
`proptest` to the rules' dev-dependencies, and tests of the rules (a
corridor walked to the goal, a wall that refuses a step, and a property
over any seed and steps). It adds Harness tests of the stage (a step,
an action, Cancel back to the title and out), and a text snapshot of the
stage. The snapshot fails until it is written on purpose, then passes,
then fails when the stage's words change while the Harness test still
passes. A `frame-png` picture of the stage follows, then a `run` whose
scene agrees with the tests' state, and `fmt`, clippy and `lint`.

[`example-attach.ron`](example-attach.ron) attaches to the game running
in its window, so CI can't run it (it is marked manual): start the game
with the link as its first comment says, then run it.
