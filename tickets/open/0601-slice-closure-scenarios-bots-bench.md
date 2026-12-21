---
id: "0601"
title: "Slice closure: scenarios, bots I, bench"
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0404", "0405", "0406", "0208", "0407", "0408"]
nick_input: none
completed:
---

# 0601 — Slice closure: scenarios, bots I, bench

## Context

The slice closes when every page has a `play.ron` scenario, bots play it
for days of game time and report pacing against targets, and the bench
proves catch-up fits its budget
([`docs/architecture.md`](../../docs/architecture.md) §4.5, §14 (bots,
bench, `play.ron`); [`docs/plan/build-plan.md`](../../docs/plan/build-plan.md)
§2). The engine's playtests give no quantiles yet (engine 3482, proposal
P5), so `examples/balance.rs` computes p10/p50/p90 itself (§15).

**Mouse only** (Nick, 2026-12-20, ticket 0010;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)): a
scenario never presses a key in the shell. It reaches a page or starts
an action with a click step once engine 3472 lands, and until then with
a tools-only debug channel (explicit ids, as `cheat_away_1h`); the pause
menu opens from the header's Menu button (ticket 0408).

## Nick input

None. What is left to judge by playing goes in the Completion notes
under `### For the next playtest` (0108's itch page).

## Scope

**In** (build plan T17): `play.ron` scenarios for each slice page and the
pause menu; `bots.rs` personas `Focused`, `Chain`, `Casual` with `t_*`
measures; `examples/balance.rs` (p10/p50/p90 vs `balance/targets.ron`); a
PR smoke CI job (2 tries, 50 h); bench scenarios (`away_24h_gather`,
`away_24h_combat`, `live_frame_idle`, `save_maxed`);
`docs/design/slice.md` checklist.

**Out (do not do):**
- `Improver`, `Fighter` personas and autobalance (T50); weekly runs.

Files touched: `play.ron`, `crates/rules/src/bots.rs`,
`crates/game/examples/balance.rs`, `balance/targets.ron`, `bench/**`,
`.github/workflows/ci.yml` (one job).

## Implementation steps

1. `play.ron`: one scenario per slice page (opens, a first action, the
   bank holds its output), the pause menu, the away card. Waits ≤ 30 s;
   long behaviour stays in rules tests.
2. `bots.rs`: personas `Focused(skill)`, `Chain(item)`, `Casual` (2 h
   live, 22 h away) deciding every 10 simulated minutes; measures
   `t_skill_<id>_<20/50/70/90>`, `t_first_<item>`, `coins_per_h`,
   `stops_per_day`.
3. `examples/balance.rs` (`tools` feature): runs personas over seeds,
   prints p10/p50/p90 against `balance/targets.ron` (public stand-in
   bands).
4. CI: a PR smoke job (2 tries, 50 h of game time) in `ci.yml`.
5. Bench: `away_24h_gather` ≤ 250 ms, `away_24h_combat` ≤ 600 ms,
   `live_frame_idle` ≤ 5 µs, `save_maxed` ≤ 20 ms (native release);
   wasm measured, slice size noted.
6. `docs/design/slice.md`: the slice checklist (what a player can do,
   proposed by the agent, Nick to confirm at the playtest).

Estimated size: about 1,200 changed lines.

## Acceptance criteria

- [ ] Every slice page has a passing `play.ron` scenario.
- [ ] `examples/balance.rs` prints the quantiles; the smoke job is green on CI.
- [ ] Bench numbers are within budget on native release (or a follow-up ticket says why not).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `play.ron` scenarios; bots smoke run; bench scenarios.

## Completion notes

*(Filled in by the session that completes the ticket.)*
