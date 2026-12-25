---
name: shuyi-new-game
description: Use when making a game from nothing, picking a template (blank or grid), getting the engine's tools or MCP server running on a game, or deciding when a game leaves the short path. Covers `shuyi new` and the short path (BasicGame, run_game, BasicTools). Not for growing a game (shuyi-screen, shuyi-stage-grid) or pre-commit checks (shuyi-gates).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# Start a game on Shuyi Engine

Shuyi Engine makes 2D games in Rust that an agent can build, run, look
at, test and replay without a window. `shuyi new` writes a game that
builds and passes its own gates as it is. Start from it, and grow the
game one part at a time.

## When to use it

- There is no game yet: make one with `shuyi new`.
- A game exists but its tools or its MCP server aren't set up.
- The game outgrows the short path, and you need to know what to change.

## When not to

- Adding a screen: `shuyi-screen`. A turn-based grid stage: `shuyi-stage-grid`.
- Keys and controls: `shuyi-input`. The checks before a commit:
  `shuyi-gates`. Tests: `shuyi-test`.
- A task no skill names: search the engine's docs, as the engine the
  game pins has them, before guessing a type's or a function's name.
  `cargo shuyi docs play a sound` (or the MCP tool `docs`) answers the
  book's sections, the skills, the examples and the problem codes that
  hold the words, best first, each with its file and section.
- Moving the engine's pin: run `cargo shuyi changes` (or the MCP tool
  `changes`) first. It lists what changed since the pin, and every place
  the game's code holds what a migration renames: that is the plan.
  `SH3022` says the feed ends before the pin: nothing newer is known
  until the engine's site publishes, so there is nothing to move yet.
  Each Monday the game's `.github/workflows/engine-changes.yml` runs it
  and keeps one open issue labelled `engine-changes` with its answer,
  closed once `changes` finds nothing left for the game to adopt. When
  the engine's change feed ends before the pin (`SH3022`), it closes the
  issue and its run fails until the engine's site publishes past the
  pin. Only a run on the default branch writes the issue; a run started
  by hand on another branch prints its answer in the log instead.

## Steps

1. **Get the engine's tools.** Install the prebuilt `shuyi`, then let
   it install what a game builds with: Rust through rustup, and the C
   linker (MSYS2's on Windows; on Linux the system's libraries too,
   through `sudo`). No clone of the engine is needed. On Linux or macOS:

   ```bash
   curl -fsSL https://shuyi.dev/install.sh | sh
   ```

   On Windows, in PowerShell:

   ```powershell
   irm https://shuyi.dev/install.ps1 | iex
   ```

   If the script prints a `PATH` line (its folder isn't on `PATH` yet),
   run that line first, or the next command isn't found. Then:

   ```bash
   shuyi setup --yes
   ```

   `shuyi setup` without `--yes` lists each missing piece with its
   command and changes nothing; `shuyi doctor` checks again. On a Mac,
   Apple's Command Line Tools need a person to click Install. Open a new
   terminal after it, so that its `PATH` has what it installed. Before
   the engine's first release the script installs nothing: it says so
   and prints the `cargo install --git` line that builds `shuyi` from
   source. Install Rust ([rustup](https://rustup.rs)) and a C linker
   first, run that line, and then `shuyi setup --yes` for the rest. On
   Linux and macOS rustup says which linker. On Windows the linker
   follows Rust's toolchain: with the MSVC one, rustup's default, Visual
   Studio's C++ build tools and the Windows SDK, as rustup's installer
   offers; with the GNU one (`rustup set default-host
   x86_64-pc-windows-gnu`, so that a game's pinned Rust is GNU too, then
   `rustup default stable-x86_64-pc-windows-gnu`), MSYS2's GCC (`winget install -e --id MSYS2.MSYS2`, then
   `C:\msys64\usr\bin\pacman.exe -S mingw-w64-x86_64-gcc mingw-w64-x86_64-lld`, with
   `C:\msys64\mingw64\bin` on `PATH`).

   **On Linux, in a dev container or in a cloud agent's container,** a
   game made already has its own script: run `bash
   scripts/setup-linux.sh` once before the first build (it is safe to run
   again). It installs the C linker, `pkg-config`, the system libraries
   the engine links and opens, and the pinned Rust: everything `cargo
   shuyi doctor` checks, which can't report a missing library itself, as
   it builds the game first. A cloud agent's container starts bare: run
   the script first, or name it in the agent's setup step. The game's
   `.devcontainer/devcontainer.json` runs it in a dev container or a
   GitHub Codespace.

2. **Make the game.** First read the engine's direction guide for the
   kind of game it is, in the engine's docs: on its site
   (<https://shuyi.dev/learn/book/guides/>), or
   `docs/guides/` in a clone, which a game's `AGENTS.md` names with the
   engine's other docs once the game exists. It says which
   template starts it, which kits and modules it uses, which look related
   but aren't for it, and which example to read. Only the top-down grid
   with turns is built; a guide marked planned says what not to use
   meanwhile. A game with no stage, all menus, panels and numbers (an
   idle or management game), reads the guide *Idle or management,
   played on panels* (`idle.md`): it starts from `blank` and adds a
   rules crate of its own. Then pick a template by its short name. `blank` is one
   screen, the title. `grid` adds a turn-based grid stage, with its
   rules in a crate of their own, a bot and records. `--engine-rev
   <commit>` pins the engine to a commit:

   ```bash
   shuyi new moon-garden --template grid --name "Moon Garden" --engine-rev <commit>
   ```

   Without it the game is on the engine this `shuyi` was built as: its
   release or a later compatible one, from crates.io, or, built from the repository, the engine's
   `main`, and then the answer's `limits` say so (`--engine-main` asks for
   it by name). `--engine-path <dir>` builds with a checkout
   on this machine instead. The answer lists the files made, the parts,
   the stages and the skills. A folder that isn't empty is refused
   (`SH0001`); `--force` writes into it.

   To ask the developer what the game is instead, list the questions,
   which makes nothing:

   ```bash
   shuyi new moon-garden --questions --json
   ```

   Through MCP it is the `new` tool with `questions: true` (and the
   answers so far in `set`), which answers the same list; `dir` and
   `answers` are from the session's folder.

   Ask the perspectives first (`perspective`), then list again with
   `--perspective <ids>`: they change what else is asked. The saves'
   folder (`storage`) follows the id: offer the id the developer gave as
   its default, and pass `--storage` only for another name. Ask each
   question whose `skipped` is null, in order, offering its `ready`
   answers; show a `planned` or `parked` answer as coming, with its
   `tickets`, and never pick it. Then make the game with the answers as
   each question's `flag` says (several ids with commas) and
   `--no-input`. The answer's `command` is the one command that makes
   the same game again; the game's `shuyi.ron` keeps the answers under
   `created_with`.

   The list ends with the GitHub questions (`github`, then the
   repositories' visibilities and which files stay private). `github`
   carries an `agent` field: ask the developer, and never answer `yes`
   yourself. `--github`, like `cargo shuyi repos` later, creates
   repositories, keys and secrets on their account; pass their answers as
   flags.

   In a terminal, `new` asks the same questions as lists to pick from,
   with the skills' worked examples among them (yes by default;
   `--no-examples` leaves them out, and each `SKILL.md` then says where
   the engine keeps them). Run by an agent (no terminal, `--json` or the
   MCP `new` tool) it asks nothing, keeps the examples unless `--set
   examples=no`, and makes no repository.

3. **Read the game's `AGENTS.md`.** It holds the rules a game on the
   engine keeps (the layers, skins, actions), the checks before a push,
   which skill holds each task, and what to do when the engine is wrong
   (a note in `engine-notes.md` for the developer). It names the
   engine's own rules and docs. Every later
   step assumes them. Its first tool is `cargo shuyi verify --guide`:
   the play guide, `play.ron` at the game's root (what the game is, its
   controls from the keymap, how it is won and lost, its scenarios).
   Read it before anything else once the game builds. A new game's
   `play.ron` has the title's scenario, and a grid game's three of its
   stage: write its `about`, and add a scenario for each thing the game
   must do.

   - Keep the game's backlog in `work/` and its decisions in
     `decisions/`, one file per entry, in the format each folder's
     `README.md` gives.
   - If Shuyi Crew is installed, `shuyi-crew check` lints those entries.

4. **Build it and run its gates** from the game's folder. `cargo shuyi
   <command>` runs the engine's tools in the game's own tool program
   (`crates/game/examples/tools.rs`). The first one builds it:

   ```bash
   cargo test --workspace
   cargo shuyi verify
   cargo shuyi check
   cargo shuyi run --frames 30
   cargo shuyi frame-png title.png
   ```

   `verify` plays each scenario of `play.ron` in a fresh game and judges
   it; the game's CI runs it too. `run` answers with the top screen, the screens, the scene, what
   happened and the sounds. `frame-png` draws a frame with no window:
   look at it. `cargo run` opens the game in a window for a person.

5. **Set up the MCP server**, once per game, and commit `.mcp.json`:

   ```bash
   cargo shuyi mcp install
   cargo shuyi mcp --ready
   ```

   `install` shows what it writes for each agent it finds (Claude
   Code's `.mcp.json` always) and asks first; `--dry-run` writes nothing.
   `--ready` builds the server and the game's tool program, so the first
   connection doesn't wait. Each tool is an operation of the contract,
   and `start`, `step`, `scene` and `frame_png` play the game and look
   at it between calls. Call `start` again after changing the game's
   code. The server follows the session's folder and the engine the game
   builds with by itself: after moving the engine's pin there is nothing
   to rebuild or reconnect.

6. **Turn modules on only when the game needs them.** `cargo shuyi
   modules` lists the engine's modules by concern, each with its status;
   `cargo shuyi add <module>` turns one on, copies its skill into
   `.claude/skills/`, and says what it is for.

## The short path

A new game names only what the engine can't read from its files:

- `crates/game/src/lib.rs`: `game()` returns a `BasicGame` (made with
  `BasicGame::with_own`): who the game is (`app_info::APP`), its
  `files/` folder, its stages' own part and its first screen, with
  `.screens(...)` (every screen it can show) and
  `.modules(|_| shuyi::enabled_modules())`. `run()` calls `run_game(game())`:
  naming the engine's loop with the game's types in the library compiles
  it there, so a debug rebuild of `main.rs` reuses it. Keep it.
- `shuyi.ron`'s `app`: the game's name, its reverse-DNS id and its
  version. `cargo shuyi app-info` writes them into
  `crates/game/src/app_info.rs`; never edit that file. The id names the
  folder the player's saves are kept in: replace the placeholder
  `com.example.…` before a build is handed out, and never change it
  after (or set `storage` to the old name).
- `Data = BasicData<stages::Action, stages::Own>`: the text, keys,
  palette and font read from `files/`, with the game's actions: the six
  moves of `UiAction`, and `Travel` too in a game with a door between two
  of its stages (below).
- `stages.rs`: the game's stages in the order picked, which `shuyi new`
  wrote. `stages::Own` holds each stage's own part as the field of its
  module's name (`own.top_down_grid`). A game made with several
  perspectives has a flow (`stages/flow.rs`) that holds the stage on
  screen and moves from each to the next and back to the first, by a move
  a part declares or by a door the action `Travel` takes; its README's
  "Stages and moves" lists them, and `tests/moves.rs` crosses each. What
  crosses between stages is the flow's (`Carry`); grow it there. Each
  stage is a module of `stages/` that gives `Own` and `own` (its part of
  the data and the function that reads it from the files, or `()` and
  `Ok(())`), `first` (the screen the title's Confirm starts) and
  `screens`, `crash_record` (its record of play for a crash report, or
  `None` while it isn't open) and `Tools`, made with
  `Tools::new(game())`. Change `stages.rs` by hand to add or take out a
  stage.
- `src/main.rs`: `run_game(game::game())`.
- `examples/tools.rs`: the game's tools, `game::stages::tools()`, the
  engine's `BasicTools` or a stage's own on top of them.

A screen names what it needs from `shuyi::prelude`, and from its
domains: `shuyi::prelude::grid` (a map), `text`, `audio` and `test` (the
Harness). The rules crate imports `shuyi_core::prelude`, the tool program
`shuyi_cli::prelude`.

## Sounds

A new game already plays the engine's menu cues. Each cue of
`files/audio.ron` names its files; a `.sfx.ron` file is a sound effect
written as a few numbers, which the game renders as it loads it (the
`sfx` feature of `shuyi-assets`, on in `crates/game/Cargo.toml`). For a
sound of the game's own:

```bash
cargo shuyi sfx coin --out crates/game/files/sfx/coin.sfx.ron
cargo shuyi sfx crates/game/files/sfx/coin.sfx.ron --wav coin.wav
```

The first starts one from a preset (`sfx nope` lists them; `--seed N`
varies one); the second checks the file, says how long and loud it is,
and renders it to a WAV a person can listen to. Add a cue to
`files/audio.ron` naming the file (`(id: "coin", files:
["sfx/coin.sfx.ron"], volume: 80, credit: Own)`), and play it from a
screen with `ctx.audio.play_sound("coin")`. To change it, change its
numbers: `hz` and `to_hz` (the pitch, sliding), `hold_ms` and `fade_ms`
(how long), `volume`, `wave` (`Square(duty: 50)`, `Triangle`, `Saw`,
`Sine`, `Noise`), and an optional `step` or `vibrato`; the engine's
`docs/formats.md`, *Sound effects*, has each one's range. `cargo shuyi
check` reports a number out of range with its line.

## When to leave it

Grow a game by adding a part, never by rewriting its start:

- **Actions of its own** (a jump, a debug key): an enum of the game's
  that implements `ActionSet`, in place of `UiAction`, with its names in
  `files/keymap.ron` (`shuyi-input`).
- **A part of its own** (a map, a table of rules): a stage's `Own`,
  read by its `own` function from the files. `BasicGame::with_own`
  takes it.
- **Tools of its own:** a stage's scene, events, `--seed`, the replay
  of its `TickRecord`, the playtest of its pilots and its one-bit look
  are `BasicTools`' builder's: `with_scene`, `with_events`, `with_seed`,
  `with_replay`, `with_playtest` and `with_one_bit`, each a function of
  the game's types. Turn bots and importers are a `GameTools` that adds
  them and calls `BasicTools`' methods for the rest; a `grid` game's
  stage has one.
- **The long form:** a `GameData` of its own (sounds, voices, themes,
  settings, `GameHooks`), and a plain `main` calling
  `shuyi::app::run_app` with its `AppConfig` and its `Start`. Only when a
  part can't do it.

## When it fails

Branch on the answer's `code`, never on its message, and read its page
with `cargo shuyi explain <code>`:

- `SH0001`: the command is wrong (a folder that isn't empty, an unknown
  template). Change the command.
- `SH1001`: no `shuyi.ron` here or above: run it from the game's folder.
- `SH1003`: the toolchain lacks something: `cargo shuyi doctor` says
  what and how to install it.
- `SH1004`: the game doesn't depend on the engine through the `shuyi`
  crate.
- `SH3005`: the game's tool program didn't build: the answer carries
  the end of the compiler's output. Fix the code, then run it again.

## Worked example

[`example.ron`](example.ron) runs on a new `blank` game: the short path
in its code, the engine's skills in `.claude/skills/`, `check`, `run`
on the title and with Cancel, a picture of the title, `modules`, and a
problem code's page.
