---
name: shuyi-gates
description: Use when pushing a game's change, when its CI fails, or when `cargo shuyi lint` or the rules crate's fence reports a problem. Covers the fast checks before a push (fmt, lint, touched crates' clippy and tests, verify), the full list CI runs, and why none is weakened. Not for writing tests (shuyi-test) or a bug found in play (shuyi-debug-replay).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# The gates

Tests are the review. A game made with `shuyi new` comes with its gates,
and its CI (`.github/workflows/ci.yml`) runs every one of them on every
pull request. Before a push, run the fast ones and the clippy and tests
of the crates you touched, and stop at the first failure; the rest is
CI's, and runs here only to reproduce a failure. A gate is never
weakened to pass it: fix the code.

## When to use it

- Before every push.
- When the game's CI fails, to run the failing command here.
- When `lint`, clippy or a test names a problem you need to understand.

## When not to

- Writing a test or a snapshot: `shuyi-test`.
- A bug seen while playing, or a replay that differs: `shuyi-debug-replay`.

## Steps

1. **Start from `lint`.** One answer with every finding of the shape of
   the game's code, each with its problem code, file and line:

   ```bash
   cargo shuyi lint --json
   ```

   It runs `check-keys` (`SH2101`), `check-text` (`SH2102`) and the
   rules crate's fence: clippy's bans (`SH2103`, with the column) and
   the crates under the rules (`SH2104`, with the `cargo tree -i` that
   shows the way in). `cargo shuyi explain <code>` prints each code's
   page. A part `shuyi.ron` lacks (no `rules` package, or no
   `check_keys`, say) is a limit, not a pass: `lint` then passes without
   that scan, which is why CI runs `check-keys` on its own too.

2. **Then the fast rest, before a push** (the game's `AGENTS.md` lists
   them), with `-p` each crate the change touched:

   ```bash
   cargo fmt --all --check
   cargo clippy -p <crate> --all-targets -- -D warnings
   cargo test -p <crate>
   cargo shuyi verify
   ```

   `verify` plays each scenario of the game's `play.ron` in a fresh game
   and fails on the first expectation that doesn't hold, naming it, the
   value found and the frame (`shuyi-test`). A change is done when its
   scenarios pass.

   **A game with private files** (`shuyi.ron`'s `private_assets`) also
   runs `cargo shuyi check-leaks` before every commit, not only before a
   push: no tracked file quotes them, and no workflow caches or uploads
   a build of them (`shuyi-private-files`, §6). A push sends every
   commit, and both CI and a run before the push read only the last one,
   so a quote a later commit removes is public all the same.

3. **CI runs the full list** on every pull request, and you run one of
   them here only to reproduce its failure:

   ```bash
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   cargo shuyi verify
   cargo shuyi check
   cargo shuyi check --target all
   cargo shuyi check-keys
   cargo shuyi lint
   ```

   A game with private files runs `cargo shuyi check-leaks` there too.

   `check` loads every file of the game through every validator: each
   error with its file, line and code. `check --target all` checks that
   the frame, its text and every screen's controls fit each target
   `shuyi.ron` lists. Some of what it finds is only a warning, which
   passes: a screen that declares no actions. Read its warnings after a
   change to a screen.

4. **Fix each failure in the code**, then run that gate again, then the
   rest.

5. **Commit `Cargo.lock`:** CI fails without it.

## The rules crate's fence

A game with rules (`shuyi new --template grid` makes one) keeps them in
`crates/rules`, pure and deterministic: the same seed and the same
commands always play the same game, which replays, bots and tests rest
on. Three guards turn that into errors, and `lint` reads them:

- `crates/rules/clippy.toml`: the types and functions the rules may not
  use, each with its reason;
- `#![cfg_attr(not(test), deny(clippy::float_arithmetic))]` at the top
  of `crates/rules/src/lib.rs`: no float sums;
- `crates/rules/tests/layers.rs`: no screen, device, tool or luck crate
  anywhere under the rules.

What each error means, and what to use instead:

| It says | Use instead |
| ------- | ----------- |
| `disallowed type std::collections::HashMap` (or `HashSet`) | `BTreeMap` (`BTreeSet`): their order is the same on every run |
| `disallowed type f32` (or `f64`), `floating-point arithmetic detected` | whole numbers: tiles, turns, hundredths |
| `disallowed method std::time::Instant::now` | count turns, or put the time in a `Command` |
| `rand::…`, `getrandom::fill` | the `SimRng` kept in the state |
| `std::fs::…`, `std::env::var` | the game crate reads the file and hands the rules its text; settings come in when the state is made |
| `std::thread::spawn` | one thread |
| `depends on shuyi-ui` (any screen, device or tool crate) | move the code that needs it into `crates/game` |

Fix a failure in the code, never by loosening `clippy.toml`, the
`deny`, or the test's list. A test of the rules that must use a float
writes `#[expect(clippy::disallowed_types, reason = "…")]` on that test.

## Snapshots

A test that compares text or a picture with a file kept in the repository
fails when they differ. Read the new one and decide whether the change
was meant. If it was, write the file again the way the test says; if not,
fix the code. Never write it again blindly.

## When CI fails and this machine passes

Most often an operating system's difference (paths, line endings: `ron`'s
own pretty config ends lines with CRLF on Windows, so a RON file the game
writes should set `.new_line("\n")` on it; a writer the game had before
may not), the
Windows toolchain (on Windows with the GNU toolchain the game links with
MSYS2's `gcc`: `cargo shuyi doctor` checks it), or a tool's version. Run
the exact command from the failing job's log.

## When it fails

Branch on each finding's `code`, never its message:

- `SH2101`: a key named in code or text: react to an action, and name
  keys through the player's keymap (`shuyi-input`).
- `SH2102`: a screen's text written in its code: put it in
  `files/en.ron` and ask for it by key with `ctx.text`.
- `SH2103`: the rules use what their fence bans (the table above).
- `SH2104`: a crate under the rules that may not be there.
- `SH1002`: `shuyi.ron` lacks the part the command needs.
- `SH3005`: the game's tool program didn't build: the answer ends with
  the compiler's output.

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game: `lint` passes,
a `HashMap` in the rules fails it with `SH2103` at its file and line,
`explain` prints the code's page, a `BTreeMap` fixes it, and then every
gate passes.
