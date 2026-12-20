# ADR-0004: Time moves event to event, and away play equals live play

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0204, 0206, 0402

## Context

The player is away most of the time. Hours of offline progress must give
exactly what the same hours of live play give, and catching up must not
freeze the browser. Batch shortcuts (closed-form totals, binomial luck)
drift from live play and make bugs hard to replay. The engine gives a
game no wall time and restarts its clock on resume (engine 2794,
proposal P1). ([`docs/architecture.md`](../architecture.md) §4, §10.7, §14.)

## Decision

1. The rules count engine steps (60 a second). `advance_by` jumps from
   event to event over a fixed hook order (`ORDER`), and nothing changes
   between events: continuous rates are whole-unit `Every` clocks, costs
   are paid at completions, thresholds are checked right after the event
   that moved them, and an attempt's length is fixed when it starts.
2. Any split of a span gives the same `state_hash`, and `Away` + `CatchUp`
   slices equal `Advance` up to the offline cap; both are property tests.
3. Every completion is simulated (no closed-form batches, no batch luck).
   Catch-up is sliced over frames within a bench budget behind a progress
   card; the rules cap away time and bank the excess as Rested.

## Consequences

- One code path for live and offline; a replay of commands reproduces any
  state.
- 24 h of the fastest action is about 50,000 events; the bench budgets
  (24 h gathering ≤ 250 ms, combat ≤ 600 ms native) must hold, checked by
  ticket 0601 and again with full content (T51).
- Changing `ORDER` or a per-event draw count changes replays, so it is a
  save version change.

## Alternatives considered

- **Closed-form offline totals** — fast, but differs from live play and
  can't show when and why an action stopped.
- **Fixed per-step ticks** — simple, but 24 h is 5 million steps of
  mostly nothing.
