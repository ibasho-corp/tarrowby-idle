---
id: "0206"
title: Away time and catch-up (rules)
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0204"]
nick_input: none
completed:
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

- [ ] `Away(N/60)` + random `CatchUp` slices gives the same hash as `Advance(N)` (the `away` field aside) for N/60 ≤ cap.
- [ ] Running the same commands into a `VecSink` or an `AwayReport` gives the same hash.
- [ ] The report's totals equal the `Stats` deltas.
- [ ] Commands during an open run are refused with `CatchingUp` and change nothing.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: cap and `beyond`; `NotCatchingUp`; `CatchingUp` refusals.
- Property: `props/away.rs` (away = live; report adds up), `props/sink.rs` (sink invariance).

## Completion notes

*(Filled in by the session that completes the ticket.)*
