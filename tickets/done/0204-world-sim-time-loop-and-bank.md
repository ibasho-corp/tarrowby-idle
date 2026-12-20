---
id: "0204"
title: World, Sim, the time loop and the bank
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: xhigh
status: done
blocked_by: ["0203", "0209"]
nick_input: none
completed: 2026-12-19
---

# 0204 — World, Sim, the time loop and the bank

## Context

Time is a command, and `advance_by` jumps from event to event over a
fixed hook order; any split of a span must give the same state hash
([ADR-0003](../../docs/adr/0003-pure-rules-crate-and-time-as-a-command.md),
[ADR-0004](../../docs/adr/0004-event-to-event-time-and-away-equals-live.md);
[`docs/architecture.md`](../../docs/architecture.md) §4, §7, §10.1).
This ticket makes the world live: `Sim::new`, dispatch, the time loop
and its invariants, the bank, and a minimal completion so time does
something before the action engine (0205) lands.

## Nick input

None. The offline cap default comes from ticket 0002 (D01) through
tuning; nothing here depends on the answer.

## Scope

**In** (build plan T06): `state/{mod,bank,activity}.rs`, `sim.rs`
(`Sim::new` from `tuning.start`, `TurnRules`, dispatch, `hash`), `time.rs`
(`advance_by`, invariants §4.4), `event.rs` (`VecSink`), `settings.rs`,
`cheat.rs`; `Start`/`Stop` with a minimal `work::complete` (consume, give
outputs at the source cap; replaced by 0205); `Stack` average;
properties: split invariance, refusal is pure, bounds; soak harness
skeleton.

**Out (do not do):**
- Chance, gain, QL, tools, wear (0205); `Away`/`CatchUp` (0206); saves
  (0207).

Files touched: `crates/rules/src/{state/**,sim.rs,time.rs,event.rs,settings.rs,cheat.rs,work/mod.rs}`,
`crates/rules/tests/props/{split,refusal,bounds}.rs`.

## Implementation steps

1. `state/mod.rs`: `World` of §7.1 filled (vectors sized from `Content`
   at construction; no `usize` in saved types), `PlaySettings`, `Stats`.
2. `state/bank.rs` (§10.1): `StackKey`, `Rarity`, `Stack` with `count`
   and `ql_sum` (`ql`, `put`, proportional `take` with one floor),
   `Instance`, `Bank` (`used`, `has_room_for`); tag inputs take the
   pinned stack, else the highest QL then the lowest `ItemId`.
3. `state/activity.rs`: `Activity`, `Work`, `Until`, `ImproveStep` (§7.2).
4. `sim.rs`: `Sim::new(content, seed)` from `tuning.start` (skills,
   chars, bank, tools as instances, coins); `TurnRules`: `check` first,
   `apply` never half-applies; `legal_commands` in the fixed order of
   §7.1; `hash` = `state_hash(&world)`.
5. `time.rs`: `advance_by` exactly as §4.4 with `ORDER`; `Advance {
   steps }` dispatch; the six invariants of §4.4 as doc comments and
   `debug_assert`s.
6. `event.rs`: `VecSink` (coalesces `Gained`/`Got`/`Used` of the same
   key within one command, keeps at most `cap`, counts `dropped`).
7. `work/mod.rs` (minimal): `Start`/`Stop`, a `Countdown` per attempt,
   `HOOKS` for the activity, a stand-in `complete` that consumes inputs
   and gives outputs at the source cap QL; 0205 replaces it.
8. `settings.rs` (`SettingCmd`), `cheat.rs` (`CheatCmd::Grant`,
   `SetSkill`, behind `cheats`).

Estimated size: about 1,400 changed lines.

## Acceptance criteria

- [x] `Start` on a fixture gather action then `Advance` produces items; `Stop` returns to `Idle`.
- [x] Split invariance holds: any partition of N ≤ 2,000,000 steps into `Advance`s gives the same hash as one `Advance(N)`.
- [x] A refused command leaves the hash unchanged.
- [x] A stack's average QL is exact after any sequence of `put`/`take`.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `Stack` average and proportional take; tag-input pick order; `legal_commands` order.
- Property (`PROPTEST_RNG_SEED=150` in CI): `props/split.rs`, `props/refusal.rs`, `props/bounds.rs` (skills ≤ 100, QL in [1, 100], stamina in [0, 100], debug overflow checks on).
- Soak harness skeleton (random `legal_commands`; the save reload step comes with 0207).

## Completion notes

**What was done**

- `state/mod.rs`: `World::start(content, seed)` (every skill and
  characteristic at its own start or the start part's, bank slots, the
  start part's stacks and tools as instances, coins), `grant`,
  `new_instance`, `skill`; `PlaySettings.pins` (per action and tag) and
  `Stats` (`completions`, `got`, `made`).
- `state/bank.rs`: `Stack` (`count`, `ql_sum`, `locked`; exact `ql`,
  `put`, proportional `take` with one floor, the remainder staying),
  `Instance`, `Bank` (`stacks`, `instances`, `splits`, `slots`; `used`
  counts kept stacks and instances, `has_room_for`,
  `has_room_for_instances`, `tier_of`, `put`, `take`, `owns`,
  `pick_item`, `pick_tag` (the pin while it qualifies, else the highest
  QL, then the lowest `ItemId`), `best_tool`).
- `state/activity.rs`: `Activity` (`Idle`, `Working`, `Fighting`,
  `Resting`, `Dead`), `Work`, `Until`, `ImproveStep`.
- `sim.rs`: `Sim::new` from the start part; `hash`; `met`,
  `first_unmet`, `unlocked`, `has_station`; dispatch refuses everything
  but `CatchUp` while an away run is open; `apply` runs on a copy and
  keeps it only on success (a `VecSink` capped at `LIVE_CAP`); `check`
  is the same run thrown away (`Advance` answered without simulating);
  `legal_commands` in the fixed order (Stop, each startable shown
  action, `Advance { 36_000 }`; `CatchUp` alone while away).
- `time.rs`: the six invariants of §4.4 as module docs; `debug_assert`s
  that elapsing never passes a clock's event and that no clock is left
  at 0 after the firings.
- `event.rs`: `VecSink` coalesces `Gained`/`Got` (exact weighted QL)/
  `Used` of one key into the first, keeps at most `cap`, counts
  `dropped`; `Discard` for `check`.
- `work/mod.rs` (stand-in for 0205): the activity's `HOOKS` (working,
  resting, dead timers), `startable`, `start` (`Until::Count(0)` stops
  at once), `stop`, `complete`: tool, inputs and room checked before
  any draw (else `Stopped`), the fixed six draws from `rng.work`,
  inputs consumed, outputs (count from `d[1]`, chance from `d[5]`) at
  the source cap or the inputs' average QL, `Completed`, `Until`, and
  an out-of-inputs/room/tool stop right after the completion that
  caused it (a threshold, invariant 3).
- `settings.rs`: `SettingCmd::Pin`. `cheat.rs`: `CheatCmd::Grant`,
  `SetSkill`.
- Tests: `tests/world.rs` (start part, gathering at the source cap,
  making until inputs run out, `Until::Count`, a full bank, locks and
  tools, `legal_commands` order, tag pick order and pins, cheats);
  `tests/props/{split,refusal,bounds}.rs` (any partition of up to
  2,000,000 steps and single steps give one hash; a refused command
  leaves the hash and world unchanged and `check` agrees with `apply`;
  legal play stays in bounds; a stack's average is exact and its sum is
  conserved); `tests/soak.rs` skeleton (200 random legal commands on
  three seeds, replayed twice); unit tests in `bank.rs` and `event.rs`.
  `tests/stubs.rs` no longer lists `Start`/`Stop` as not built.

**Deviations**

- Stations: until the projects system lands, a station is built when
  the start part gives it (`Sim::has_station` reads
  `tuning.start.stations`), so no projects state is touched here.
- `Req::Track` is never met until the tracks system lands.
- `Start` of an `Improve`, `Repair` or `Enchant` action refuses with
  `NotYet` (their system lands later). `Until::QlAtLeast` is never met
  by an action with no target.
- `Stop` when idle is a no-op that goes through; when dead it refuses
  with `Busy`.
- The room check counts every output at its most count, whatever its
  chance, so a completion never half-applies.
- Bank slots count instances too (each tool takes a slot).
- Bounds: stamina's bound joins with the body system (no stamina in the
  world yet). Familiarity, wear, chance and gain are 0205's.
- `legal_commands` leaves out `Fight` and `Sell` until their commands
  exist (0208, 0406).

**Engine gaps** (`engine-notes.md`)

- None.
