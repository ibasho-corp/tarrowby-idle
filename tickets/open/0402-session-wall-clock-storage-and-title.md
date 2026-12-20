---
id: "0402"
title: Session, wall clock, storage and the title
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0401", "0206", "0207"]
nick_input: none
completed:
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

- [ ] With `FixedClock`: a 1 h gap gives exactly one `Away`; a clock set back credits 0; catch-up slices sum to the gap.
- [ ] Without a clock (tools, Harness, `play.ron`) only ticks move time.
- [ ] Autosave writes `save_auto` and rotates `save_prev`; Continue on the title loads it.
- [ ] Only `clock.rs` reads wall time.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `Session::frame` with `FixedClock` (the three cases above, owed seconds under and over 60 s, held ticks during a run); save rotation; `RecentLog` merging.
- Integration: Harness title → New game; Continue after a save.

## Completion notes

*(Filled in by the session that completes the ticket.)*
