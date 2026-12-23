---
id: "0604"
title: The bots' smoke job, and the benchmarks on CI and the web
type: infra
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0601"]
nick_input: none
completed:
---

# 0604 — The bots' smoke job, and the benchmarks on CI and the web

## Context

What ticket 0601 left when it was trimmed to the first demo. The pacing
bots (`crates/game/examples/balance.rs`, 0602) run only by hand, so a
change that breaks a persona is seen late. The heaviest work is timed on
the desktop only (`crates/game/examples/speed.rs`), by wall time, which a
shared runner can't gate; the engine's `cargo shuyi bench` counts
instructions
([`docs/architecture.md`](../../docs/architecture.md) §4.5, §14).

## Nick input

None.

## Scope

**In:**
- A job in `ci.yml` that plays the balance example with `--tries 2 --days
  2` and fails when it can't run (a missed target still fails nothing).
- The engine's bench scenarios for a day away gathering, a day away
  fighting, the longest absence that counts (a character at 100), an idle
  frame, a frame of a long recipe list with a search and with *Can make*, a
  full pantry, and a full save.
- The same work measured in the web build, and the size of its catch-up
  slice noted in `architecture.md`.

**Out (do not do):**
- New personas, weekly runs (T50); the numbers (0603).

## Implementation steps

1. The CI job, needed by `ci-result`.
2. `*.bench.ron`, and its gate if the runner has what it needs.
3. The web's numbers.

Estimated size: about 250 changed lines.

## Acceptance criteria

- [ ] The bots' job is green on CI and `ci-result` needs it.
- [ ] The bench scenarios run with `cargo shuyi bench`.
- [ ] The web's catch-up numbers are in `docs/architecture.md`.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- The job itself; the bench scenarios.

## Completion notes

*(Filled in by the session that completes the ticket.)*
