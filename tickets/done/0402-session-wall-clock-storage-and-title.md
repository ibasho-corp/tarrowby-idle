---
id: "0402"
title: Session, wall clock, storage and the title
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0401", "0206", "0207"]
nick_input: none
completed: 2026-12-19
---

# 0402 — Session, wall clock, storage and the title

## Context

The game reads wall time in one file, turns gaps into `Away` and owed
steps, slices catch-up over frames, autosaves, and shows Continue on the
title ([ADR-0004](../../docs/adr/0004-event-to-event-time-and-away-equals-live.md),
[ADR-0007](../../docs/adr/0007-string-keyed-saves-with-value-migrations.md);
[`docs/architecture.md`](../../docs/architecture.md) §4.3, §12 (storage),
§13.2, §13.3, §13.8). The engine gives no wall time to a game and
restarts its clock on resume (engine 2794 and proposal P1), so
`clock.rs` is a workaround recorded in `engine-notes.md` (§15).

## Nick input

None.

## Scope

**In** (build plan T10): `clock.rs`; `session/{mod,saves,ring,system}.rs`:
`frame()` (owed time, catch-up slices by budget, held ticks), `apply()`,
autosave every 20 s and on events, `save_auto/prev/head`, `on_system` via
`game.screen_mut::<Shell>()`, `RecentLog` + `crash_record`, hot-reload
re-map, export/import text; title Continue/New; tests with `FixedClock`
(a 1 h gap gives one `Away`, a clock set back credits 0, slices sum to
the gap).

**Out (do not do):**
- The `Shell` screen itself (0403; `on_system` reaches it once it exists,
  use a stand-in until then). The Settings page's export/import buttons
  (0407).

Files touched: `crates/game/src/{clock.rs,session/**,title.rs,lib.rs (hook wiring)}`,
`crates/game/Cargo.toml` (macroquad), `engine-notes.md` (clock).

## Implementation steps

1. `clock.rs` (§13.2): `WallClock`, `MiniquadClock`
   (`macroquad::miniquad::date::now()`; the `f64` lives only here),
   `FixedClock`, `install`, `now_ms() -> Option<u64>`; `game::run()`
   installs `MiniquadClock`; tools and the Harness never do.
   `crates/game/Cargo.toml`: `macroquad` at exactly the version
   `Cargo.lock` holds, default features off.
2. `session/mod.rs` (§13.3): `Session`, `FrameOut`, `new_game`, `load`
   (sends `Away` for `now_ms - saved_at_ms`, 0 when the clock went back,
   guarded by `newest_wall_ms`), `frame(ticks, now_ms)` (per-frame owed
   time: under 60 s → extra steps in `Advance`, 60 s or more → `Away`;
   an open run → `CatchUp` slices of `SLICE_STEPS` until ~8 ms are used;
   live ticks held meanwhile), `apply`, `save_text`, `reload`.
3. `session/saves.rs`: keys `save_auto`, `save_prev` (rotated before each
   write and every 10 min), `save_head` (`SaveHead`); when to save (every
   20 s of ticks, away run closed, `Buy`, `Sell` of a locked-worth stack,
   `Track(Choose)`, before pushing an engine screen); export/import text
   through player files (engine 3309).
4. `session/ring.rs`: `RecentLog` (checkpoint text + commands since,
   `Advance` runs merged, rolled every 10 min) and `crash_record`.
5. `session/system.rs`: `on_system` saves on `Suspend`, `QuitRequested`,
   `LowBattery` and notes wall time.
6. `title.rs`: Continue (when `save_head` exists, with its summary line),
   New game (seed from the clock, fixed under tools), Options, Quit where
   `ctx.platform.can_quit()`; text writes `{game}`.
7. Hot reload: `!Arc::ptr_eq` → re-map the world through
   `to_text`/`from_text`.
8. `engine-notes.md`: the clock workaround (what was expected: wall time
   and missed time from the engine; engine 2794 + proposal P1; the pin).

Estimated size: about 1,500 changed lines.

## Acceptance criteria

- [x] With `FixedClock`: a 1 h gap gives exactly one `Away`; a clock set back credits 0; catch-up slices sum to the gap.
- [x] Without a clock (tools, Harness, `play.ron`) only ticks move time.
- [x] Autosave writes `save_auto` and rotates `save_prev`; Continue on the title loads it.
- [x] Only `clock.rs` reads wall time.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `Session::frame` with `FixedClock` (the three cases above, owed seconds under and over 60 s, held ticks during a run); save rotation; `RecentLog` merging.
- Integration: Harness title → New game; Continue after a save.

## Completion notes

**What was done.**

- `crates/game/src/clock.rs`: `WallClock`, `MiniquadClock`
  (`miniquad::date::now()`, the `f64` turned into whole milliseconds
  through `Duration::try_from_secs_f64`, so no lossy cast), `FixedClock`,
  `install`, `now_ms() -> Option<u64>`. `game::run()` installs the
  system clock; the tools, the Harness and `play.ron` never do. A test
  (`only_this_file_reads_the_wall_time`) scans `src/` so no other file
  reads the time. `miniquad = "=0.4.11"` (the version `Cargo.lock`
  holds), default features off, in the workspace and the game crate;
  `serde` and `ron` join the game crate for the save's head.
- `session/mod.rs`: `Session` (`new_game`, `load`, `frame`,
  `frame_with`, `apply`, `save_text`, `prepare_save`, `reload`),
  `FrameOut`, `session::open`. Owed time is a signed count of
  sixtieths of a millisecond (a step is exactly 1000), so frame jitter
  cancels instead of drifting; it never falls below a second of debt.
  Whole seconds under a minute join the frame's `Advance`; a minute or
  more is one `Away`. A clock set back credits nothing (gaps count from
  the newest wall time seen). An open run gets `CatchUp` slices of
  `SLICE_STEPS` until 8 ms of wall time are used (one a frame with no
  clock), live ticks held; when it closes, held ticks under a minute
  play at once and a minute or more is owed for a new `Away`. A load
  owes the time since the save (one `Away` at a minute or more, or after
  a run the save holds). Autosave every 20 s of ticks, when a run
  closes, and after any `Bank`, `Shop` or `Track` command.
- `session/saves.rs`: `save_auto`, `save_prev`, `save_head`
  (`SaveHead`), `write` with rotation, `head`, `load` (falls back to
  the previous save when the live one is unreadable; a newer save is
  refused), `import` (checks by loading, then writes), `offer`/`ask`
  through the engine's player files (3309).
- `session/ring.rs`: `RecentLog` (checkpoint text, commands since,
  `Advance`s merged, rolled every 10 min of ticks) and `crash_record`,
  wired through `stages::crash_record`.
- `session/system.rs`: `on_system` saves on `Suspend`, `QuitRequested`,
  `LowBattery` and imports a `FileChosen` save; wired in `lib.rs`.
- `session/screen.rs`: the stand-in `SessionScreen` (name `session`)
  holding the world until 0403's `Shell`: hot-reload re-map
  (`!Arc::ptr_eq`), `frame`, the autosave, Cancel saves and pops.
- `title.rs`: a menu of Continue (when `save_head` exists, its note
  the time played and the action being worked), New game (asks first
  over a save; seeded from the clock, `FIXED_SEED` without one; saves at
  once), Options (the engine's `OptionsScreen` with fullscreen, volumes
  and restore defaults) and Quit where `ctx.platform.can_quit()`. Cancel
  quits where the game can. Text by key in `en.ron` (with the options
  screen's keys); the title's name stays `title.name`.
- Tests: 14 session unit tests with `FixedClock` (a 1 h gap gives one
  `Away` and slices summing to the hour; a load an hour later; a clock
  set back, live and at load; owed seconds under and over a minute;
  ticks matching the clock owe nothing; held ticks during a run; no
  clock; autosave; the log; reload; round trip), save rotation and
  fallback and import in `saves.rs`, `RecentLog` merging, and Harness
  tests (title → New game, Continue after a save, New game over a save
  asks, Options, the hook's Suspend save and import, the crash record,
  the offered file).
- `engine-notes.md`: the wall clock (engine 2794, proposal P1) and the
  catch-up runner / bounded history (P4). `docs/architecture.md` §12 and
  §13.3 follow the code. Ticket 0403 says how `Shell` replaces the
  stand-in.

**Deviations.**

- The clock depends on `miniquad` (what `macroquad::miniquad` re-exports,
  at the version `Cargo.lock` holds) rather than `macroquad`: as a direct
  dependency, `macroquad` makes `cargo deny check` fail on its soundness
  advisory RUSTSEC-2025-0035, which it reports only for a workspace's
  own dependencies; `miniquad` has none, and no gate is changed.
- `save_prev` rotates before a write every 10 min of play (and whenever
  it is missing), only from a save that reads, rather than before every
  write: a 20 s autosave would leave a "previous" save only 20 s old.
- `SaveHead` keeps `doing` (the action's id) in place of a
  `summary_line`: the title writes the line in the player's language.
- `Session::apply` takes `&Command`; `reload` returns
  `Result<LoadNotes, SaveError>` (the world stays on its old content on
  an error); `prepare_save` returns what `saves::write` writes, so the
  system hook can save a world it reaches through `game.screen_mut`.
- "`Sell` of a locked-worth stack" is any `Bank` command until 0406
  fills `BankCmd`.
- The stand-in screen and its Cancel-to-title exist because `Shell` is
  0403's; `play.ron` is unchanged (0403 adds title → New → `shell`).
- An import that fails changes nothing and says nothing yet: the
  Settings page (0407) shows its outcome.

**Engine gaps** (in `engine-notes.md`): no wall time or missed time for
a game (2794, P1): `clock.rs`; no catch-up runner or bounded history
(P4): `Session` slices and `RecentLog`.

Engine friction: estimate 1,500 changed lines; measured about 2,150
(about 1,230 production lines, the rest tests and docs): under 2×.

GDD: no system change (the session, saves and the title's menu are
technical; offline time is 0206's).

### For the next playtest

- New game over a saved game asks first and replaces it once confirmed.
- Wall-clock gaps under a minute play at once with no card; a minute or
  more goes through the away run (the away card is 0405's).
