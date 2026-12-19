---
name: shuyi-debug-replay
description: Use when a play went wrong and its record (from the bots, a test or a player) can show it, when two runs of one record disagree, or when a game's replays stop matching. Covers replaying a record, finding where two runs part by the state's hash, keeping it as a test. Not for pre-commit checks (shuyi-gates) or new tests (shuyi-test).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# Reproduce a bug from a record

A turn game's rules are deterministic: the same seed and the same
commands always play the same game. So a **record**, the seed and the
commands, is the whole play. `cargo shuyi replay` re-runs a record by
the game's own rules and answers with a hash of the state at every
step. Two runs that should agree and don't part at the first step whose
hashes differ, and that step's command is where to look.

## When to use it

- A play ended wrongly, and you have its record or can make one
  (`playtest` keeps one per try).
- Two runs of one record disagree: the rules own something they
  shouldn't (an unordered map, a clock, luck of their own).
- Records made before a change no longer play the same, and you need to
  know from which step.

## When not to

- The checks before a commit: `shuyi-gates`.
- A test of something that never had a record: `shuyi-test`.
- Writing the rule that fixes the bug: `shuyi-stage-grid` (this skill
  finds the step; that one changes the rules).

## Steps

1. **Get the record.** A game's record is in its own format; the `grid`
   template's is a `StageRecord`, `(seed: 0, commands: [Step(Right),
   Step(Up)])`. The bots' tries carry theirs:

   ```bash
   cargo shuyi playtest --tries 20 --json
   ```

   Each of `result[0].entrants[0].tries` has its `seed`, `commands` and
   `record` (its outcome is the report's line of the same seed,
   `result[0].report.entrants[0].tries`): write the record of the try
   that went wrong to a file. The bots stamp each
   record with what made it (`made`: the engine's version, the game's
   name and version, and a fingerprint of its files).

2. **Replay it:**

   ```bash
   cargo shuyi replay records/bug.ron --json
   ```

   The record runs twice. `result.runs[0].steps` has step 0 (the state
   it starts in) and one step per command: the `command`, its `events`,
   why the rules `refused` it if they did, and the state's `hash` after
   it. `result.runs[0].outcome` is how the game ended. Read the steps to
   find the command where it goes wrong.

3. **Compare two runs** when one record should play like another (the
   same game on two machines, a record made before and after a change):

   ```bash
   cargo shuyi replay records/before.ron records/after.ron --json
   ```

   `result.first_difference.step` is the first step whose hashes differ
   (or that only one run has), with both `hashes`. The command at that
   step is the first one that played differently. The answer passes
   when there is none.

4. **Keep the record as a test** in the rules crate: the record's seed
   and commands, applied to the state, and an assert of what must hold
   (an event, a refusal, an outcome). It fails while the bug is there.

5. **Fix the rules**, run the test, then replay the record again: it now
   plays as it should. A fix that changes the state changes its hashes,
   so records made before it part from the new runs at the step the fix
   changed: that is expected, and `first_difference` shows where. A fix
   in the game's files changes its fingerprint too, so `replay` refuses
   the records made before it (`SH3007`, below) until you pass
   `--any-stamp`.

## Records and hashes

- **A record is the game's.** Its tools read it in `GameTools::replay`
  and hand the rules' first state and the commands to
  `shuyi_cli::prelude::turns`, which re-runs them over any
  `TurnRules` state and hashes each step. A refused command changes
  nothing and says why; the answer's `limits` count the refusals ("the
  record doesn't play as it was made").
- **The hash is `shuyi_core::state_hash`**, over the state's
  `Serialize` form: the same on every platform and every run. It is the
  same each run only if the state serializes the same: its maps must be
  `BTreeMap` and its sets `BTreeSet`. A field left out of the state's
  serde form is left out of its hash too.
- **One record, run twice, that differs** means the rules own something
  a run doesn't control: a hash map's order, a float, the clock, luck
  that isn't the state's `SimRng`. The rules crate's fence (`cargo
  shuyi lint`, `shuyi-gates`) bans each of them; look there first.
- **A record says what made it.** A record with a stamp
  (`shuyi_core::Made`, a `made` field of the game's record, which its
  `replay` passes on) made by another engine, another build of the game
  or other files is refused before anything is compared: its runs could
  differ for that alone, which isn't a desync. `--any-stamp` runs it
  anyway, and the `limits` say a difference may come from the stamp. A
  record with no stamp (one written by hand, or before stamps) runs, and
  the `limits` say it has none. A game's tools give this build's stamp
  in `GameTools::made`, most simply `Made::new(name and version,
  bundle.fingerprint())`, as the `grid` template's `made()` does.
- **What differs from one machine to another** needs a second record
  made on the other machine: one process can't see it, and the answer's
  `limits` say so.
- A record replays the rules, not the screens: it says nothing of what
  was drawn. Look at a frame with `cargo shuyi frame-png` (`shuyi-test`).

## From a crash report

A player's crash report (`crash-<when>.ron` in the game's data folder)
holds the game's record of its play in its `record` field, on a
computer, when the game gives one (`Start::crash_record`, or
`BasicGame::crash_record` on the short path; the grid template's game
gives its open stage's `StageRecord`). A release build adds it only when
the game asks (`CrashReports::with_record_in_release`, or
`BasicGame::crash_record_in_release`). The record ends with the command
the rules were applying when they panicked.

1. **Read it:** `cargo shuyi crash crash-<when>.ron --symbols
   <package>.debug --json`, which needs no game. `result` has the
   panic's `message` and `location`, the versions, the `frame`, the
   `top_screen`, the `log`, `has_record` (whether the next step can
   replay it), and `frames`, the stack innermost first: each frame's
   `function`, `file` and `line` from the debug file of the report's
   build (`<package>.debug`, kept by `shuyi export --release`; for a
   release from a tag, `gh release download <tag>-debug`). Without
   `--symbols` the frames are offsets. A `limits` line counting frames
   outside every function means the debug file is from another build.
2. **Reproduce it:** `cargo shuyi replay --crash crash-<when>.ron
   --json` runs that record once by this build's rules. While it panics,
   `ok` is false: `result.crash.step` is the step it panicked at, its
   `replayed` panic sits beside the report's `reported` one, and
   `same_place` says whether they are at the same line (a Windows
   player's path matches a Linux replay). The step's command is the one
   to look at.
3. **Fix the rules**, then replay the report again. Loop until `ok` is
   true: the record plays to its end. Its `limits` say only the rules
   were replayed, so a panic in a screen, a skin or the platform needs
   the session record below. Keep the record as a test, as in step 4
   above.

A fix in the game's files changes its fingerprint, so the report's
record is then refused with `SH3007` like any other: pass `--any-stamp`
to replay it with the fix.

## From a session record

A debug build keeps its last ten sessions in `sessions/` under the game's data
folder, each a whole run from its first frame, and its debug menu's "Save session"
writes the one so far. Its log names the file. A session holds everything the
platform gave the game, so it reproduces what a rules record can't: the menus, the
clock, the store.

1. Play it: `cargo shuyi run --session <file> --json`. Its answer's `scene` and
   `top_screen` are where the session ended.
2. Read `session.first_difference`. `null` means this build plays it the same, so
   the bug is there at the end: read the scene, then `--script` and `--frames` go
   on from it. A frame there means this build first parts from the session on that
   frame (`ok` false, exit 1), and the answer is that frame's. `SH3007` means
   another build made it: `--any-stamp` plays it, and a difference may then come
   from that alone.
3. In a session of tools, MCP's `start` takes `session`: `step`, `scene` and
   `frame_png` go on from the frame it stopped on, and `reset` plays it again.
   Step on with `answer: "new"` (only what changed since the last answer:
   the new events and log lines, the scene only when it changed) and `expect`
   (the last answer's `run`, `frames` and `unframed`), so a step planned
   before a `reset`, or a `debug` step, plays nothing (`SH0009`).
4. Fix the bug, then keep the file as a golden session, a test that plays it
   (`shuyi::prelude::test::assert_session`) in a test with `golden` in its name.
   `SHUYI_BLESS=1 cargo test golden` writes it again when a change is meant.

The game's tools need `session_from` (`SH3001` without it). A game on the short
path has it. A game of its own shape moves its `Start` from its binary into its
library, and plays the record from that.

## When it fails

Branch on the `code`, and read its page with `cargo shuyi explain
<code>`:

- No code, and `ok` false: the runs differ (read `first_difference`),
  or the rules panicked (a step's `panic`, and `crash` with `--crash`).
- `SH3018`: the file given to `--crash` (or `crash`) isn't a crash
  report.
- `SH3019`: the crash report holds no record of play: `crash` still
  reads it, and the game needs a `crash_record` for the next one.
- `SH3020`: the file given to `--symbols` isn't a program with its
  debug information: give the `<package>.debug` of the report's build,
  not its package.
- `SH3007`: the record was made by another build or with other files;
  the error names each part that differs. Make the record again, or
  pass `--any-stamp` to see how it plays now.
- `SH3004`: the record's file isn't there (its path is from the game's
  folder).
- `SH3002`: the game's tools failed, most often on a record that
  doesn't read in the game's format; the error says where.
- `SH3001`: the game's tools give no `replay` (or no `playtest`): a stage's
  `GameTools` writes them.
- `SH3005`: the game's tool program didn't build.

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game: a bot's play is
written to `records/bot.ron` and replays the same twice, with its stamp;
two records of one seed, one of them stepping into a wall, part at step
2, where the rules refused the step; a record stamped with other content
fails with `SH3007` and runs with `--any-stamp`; a record that isn't
there fails with `SH3004`;
and the refused step becomes a test in the rules crate, which passes
with `fmt` and clippy.
