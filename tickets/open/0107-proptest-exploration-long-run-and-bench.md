---
id: "0107"
title: Random-seed proptest exploration, the weekly long run and the bench budgets
type: infra
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: blocked
blocked_by: []
nick_input: setup
completed:
---

# 0107 — Random-seed proptest exploration, the weekly long run and the bench budgets

## Context

CI fixes `PROPTEST_RNG_SEED=150` (0100), so a red is always about the
change. Visions of Shuyi also tries random seeds daily on `main` and files a
`proptest-seed` issue with the failing case (`proptest-explore.yml`, 193
lines), runs a weekly million-frame soak with `cargo shuyi bench --long`
for heap and sound growth and determinism (`long-run.yml`, 99 lines, a
`long-run` issue), and gates `cargo shuyi bench` against budgets per
target (a CI `bench` job, `bench/`, `scripts/bench-known-over.sh`). An
idle game lives on long sessions and offline catch-up, so the long run
matters more here than in Visions.

**Blocked:** until the first proptests exist in the rules crate and a
bench scenario exists (both from `02xx` tickets not yet filed); whoever
files them adds their ids to `blocked_by` and sets `status: todo`.

## Nick input

**Setup:** labels `proptest-seed` and `long-run`.

## Scope

**In:**
- `proptest-explore.yml`, `long-run.yml`, the `bench` job and its
  budgets, adapted to this game's scenarios (a long idle session; an
  offline catch-up of 24 hours of game time).
- `run-gates`: how to reproduce a seed issue.

**Out (do not do):**
- Writing the proptests or the bench scenarios themselves.

## Implementation steps

1. Port the workflows; name this game's scenarios; set first budgets
   from a measured run.

Estimated size: about 700 changed lines.

## Acceptance criteria

- [ ] A manual run of each workflow completes and files (or updates) its issue on a forced failure.
- [ ] The bench job reports each target's numbers against its budget.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None beyond the workflows' manual runs.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
