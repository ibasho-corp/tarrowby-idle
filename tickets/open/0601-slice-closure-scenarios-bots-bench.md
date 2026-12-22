---
id: "0601"
title: "Slice closure: scenarios, the bots' smoke job, bench"
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0404", "0405", "0406", "0208", "0407", "0408", "0602", "0211"]
nick_input: none
completed:
---

# 0601 — Slice closure: scenarios, the bots' smoke job, bench

## Context

The slice closes when every page has a `play.ron` scenario, bots play it
for days of game time and report pacing against targets, and the bench
proves catch-up fits its budget
([`docs/architecture.md`](../../docs/architecture.md) §4.5, §14 (bots,
bench, `play.ron`); [`docs/plan/build-plan.md`](../../docs/plan/build-plan.md)
§2). The bots and their report (`crates/rules/src/bots.rs`,
`crates/game/examples/balance.rs`, `balance/targets.ron`) are ticket
0602's; the slice can't close while no tool can be made (0211).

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
pause menu; a PR smoke CI job of 0602's bots (2 tries, 2 days); bench scenarios (`away_24h_gather`,
`away_24h_combat`, `live_frame_idle`, `save_maxed`);
`docs/design/slice.md` checklist.

**Out (do not do):**
- The personas and the balance report (0602); the numbers (0603).
- `Improver`, `Fighter` personas and autobalance (T50); weekly runs.

Files touched: `play.ron`, `bench/**`,
`.github/workflows/ci.yml` (one job).

## Implementation steps

1. `play.ron`: one scenario per slice page (opens, a first action, the
   bank holds its output), the pause menu, the away card. Waits ≤ 30 s;
   long behaviour stays in rules tests.
2. CI: a PR smoke job in `ci.yml`: the balance example with `--tries 2
   --days 2`.
3. Bench: `away_24h_gather` ≤ 250 ms, `away_24h_combat` ≤ 600 ms,
   `live_frame_idle` ≤ 5 µs, `save_maxed` ≤ 20 ms (native release);
   wasm measured, slice size noted.
4. `docs/design/slice.md`: the slice checklist (what a player can do,
   proposed by the agent, Nick to confirm at the playtest).

Estimated size: about 600 changed lines.

## Acceptance criteria

- [ ] Every slice page has a passing `play.ron` scenario.
- [ ] The bots' smoke job is green on CI.
- [ ] Bench numbers are within budget on native release (or a follow-up ticket says why not).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `play.ron` scenarios; bots smoke run; bench scenarios.

## Completion notes

*(Filled in by the session that completes the ticket.)*
