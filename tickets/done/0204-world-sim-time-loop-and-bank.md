---
id: "0204"
title: World, Sim, the time loop and the bank
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: xhigh
status: todo
blocked_by: ["0203", "0209"]
nick_input: none
completed:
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

- [ ] `Start` on a fixture gather action then `Advance` produces items; `Stop` returns to `Idle`.
- [ ] Split invariance holds: any partition of N ≤ 2,000,000 steps into `Advance`s gives the same hash as one `Advance(N)`.
- [ ] A refused command leaves the hash unchanged.
- [ ] A stack's average QL is exact after any sequence of `put`/`take`.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `Stack` average and proportional take; tag-input pick order; `legal_commands` order.
- Property (`PROPTEST_RNG_SEED=150` in CI): `props/split.rs`, `props/refusal.rs`, `props/bounds.rs` (skills ≤ 100, QL in [1, 100], stamina in [0, 100], debug overflow checks on).
- Soak harness skeleton (random `legal_commands`; the save reload step comes with 0207).

## Completion notes

*(Filled in by the session that completes the ticket.)*
