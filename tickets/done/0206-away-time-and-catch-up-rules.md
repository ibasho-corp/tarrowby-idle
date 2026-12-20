---
id: "0206"
title: Away time and catch-up (rules)
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0204"]
nick_input: none
completed: 2026-12-19
---

# 0206 — Away time and catch-up (rules)

## Context

Time the game did not run is credited with `Away { seconds }`, capped by
the rules, and simulated in `CatchUp` slices through the same
`advance_by` as live play, so away equals live
([ADR-0004](../../docs/adr/0004-event-to-event-time-and-away-equals-live.md);
[`docs/architecture.md`](../../docs/architecture.md) §4.2, §7.4, §10.7).

## Nick input

None. Uses the defaults of ticket 0002 (D01: 12 h cap; Rested 5 h, 1 min
per 10 min beyond the cap, bed required) through tuning.

## Scope

**In** (build plan T08): `Away`, `CatchUp`, `AwayRun`, `AwayReport` as a
`Sink`, the cap via tuning, Rested credit hook (no-op until T41),
refusals while a run is open; properties: away = live, sink invariance,
report adds up.

**Out (do not do):**
- Rested buffs and draining (T41); the game-side clock and slicing (0402).

Files touched: `crates/rules/src/away.rs`, `crates/rules/tests/props/{away,sink}.rs`.

## Implementation steps

1. `away.rs`: `AwayRun` and `AwayReport` of §10.7; `Away { seconds }`:
   `credited = min(seconds, cap_s)` with `cap_s =
   Mods::value(OfflineCap, tuning.core.offline_cap)`; `beyond` recorded;
   the Rested credit is a hook that does nothing until T41; opens
   `world.away`; simulates nothing.
2. `CatchUp { steps }`: `advance_by(min(steps, left), &mut run.report)`;
   at `left == 0` clears the run and emits `Event::AwayOver(report)`.
   `CatchUp` with no run → `Refusal::NotCatchingUp`.
3. While a run is open, `Advance` and every player command →
   `Refusal::CatchingUp`.
4. `impl Sink for AwayReport`: folds events into counts (skills before →
   after, chars, got with `ql_sum`, used, made, broke, eaten, kills,
   deaths, rarities, coins, the stop reason and when).

Estimated size: about 800 changed lines.

## Acceptance criteria

- [x] `Away(N/60)` + random `CatchUp` slices gives the same hash as `Advance(N)` (the `away` field aside) for N/60 ≤ cap.
- [x] Running the same commands into a `VecSink` or an `AwayReport` gives the same hash.
- [x] The report's totals equal the `Stats` deltas.
- [x] Commands during an open run are refused with `CatchingUp` and change nothing.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (no GDD exists yet: `private/docs/` holds only `.gitkeep`; nothing to update).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: cap and `beyond`; `NotCatchingUp`; `CatchingUp` refusals.
- Property: `props/away.rs` (away = live; report adds up), `props/sink.rs` (sink invariance).

## Completion notes

**What was done**

- `away.rs`: `AwayRun` (`total`, `left`, `beyond_cap`, `report`) and
  `AwayReport` of §10.7. `Away { seconds }` credits
  `min(seconds, tuning.core.offline_cap)`, records the rest as
  `beyond_cap`, calls the Rested hook (`credit_rested`, no-op until T41),
  notes the activity and `World.now`, opens `world.away` and simulates
  nothing. `CatchUp { steps }` runs `advance_by(min(steps, left))` into
  the run's report, then reads which skills and characteristics moved
  over the slice (first value kept, latest updated); at `left == 0` it
  closes the run and emits `Event::AwayOver(report)`. No run →
  `NotCatchingUp`. A run of 0 credited steps closes at the first
  `CatchUp`.
- `impl Sink for AwayReport`: completions, `got` with `ql_sum` (and
  `got_ql` for the exact average), `used`, `made`, `broke`, `eaten`,
  rarities, coins, and the last stop with its time from the run's start.
- `sim.rs`: `Sim::apply_to(command, sink)` (any sink; checked first, so
  a refusal sends the sink nothing). `check` answers `Advance` and
  `CatchUp` without simulating (`CatchingUp` / `NotCatchingUp`). The
  `CatchingUp` refusal of every other command while a run is open was
  already in place from 0204.
- `event.rs`/`time.rs`: `Sink::now(now)`, a defaulted method the time
  loop calls before each pass's firings, so the report knows when the
  work stopped. `StopReason` derives `Deserialize` (it is saved inside an
  open run's report).
- Tests: unit tests in `away.rs` (cap and `beyond`, the whole range of
  `u64` seconds, `NotCatchingUp`, `CatchingUp` refusals leaving the hash,
  `legal_commands` while away, slicing and closing, a stop's reason and
  time, the fold, settling); `tests/props/away.rs` (away = live: `Away`
  of up to 1.25 × the cap then random `CatchUp` slices equals one
  `Advance` of the credited steps, the whole world; the report's
  completions, made and got equal the `Stats` deltas, its skills and
  characteristics equal the world's before → after, its stop time is
  when live play stops); `tests/props/sink.rs` (random commands, away
  runs among them, into `TurnRules::apply`, a `VecSink`, an `AwayReport`
  and `Discard`: same results, same hash after every command).
  `tests/stubs.rs` drops the `NotYet` test of `Away`/`CatchUp`.
- `docs/architecture.md` §7.4 and §10.7 follow the code.

**Deviations**

- The cap reads `tuning.core.offline_cap` directly: `Mods` has no fold
  or `value` yet (T18), and `Mods::of` folds nothing, so the result is
  the same; the fold joins with T18.
- `StopReason::Rule` holds `Cow<'static, str>` instead of
  `&'static str`, so the saved report reads back (a `&'static str` field
  would make `World` deserializable only from `'static` text).
- `AwayReport` adds `completions` (for the Stats check) and `from`/`at`
  (for the stop's time); `made` is `u64` like `Stats.made`.
- Skills and characteristics in the report are read from the world after
  each slice rather than folded from `Gained` events, which carry no
  starting value (exact whatever the events say, including a future
  skill loss).
- Kills and deaths stay 0 until the combat system gives its events
  (0208), which then folds `Event::Combat` in `AwayReport::push`.
- No play.ron scenario: the away card and `cheat_away_1h` are T13's.

**Engine gaps** (`engine-notes.md`)

- None.
