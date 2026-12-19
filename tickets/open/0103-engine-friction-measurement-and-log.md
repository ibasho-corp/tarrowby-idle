---
id: "0103"
title: Engine friction measurement: code-lines, friction-check and the friction log
type: infra
milestone: M0 Setup
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0101"]
nick_input: none
completed:
---

# 0103 — Engine friction measurement: code-lines, friction-check and the friction log

## Context

AGENTS.md rule 9 and the `engine-friction` skill compare a change's
production lines with its estimate. The bootstrap (0100) left the count to
a `git diff --numstat` line and the log to Completion notes. Visions of Shuyi has
`cargo xtask code-lines [--tree]` (748 lines: production Rust only,
`#[cfg(test)]` modules left out, added / removed / net per crate),
`cargo xtask friction-check` (401 lines: an unknown area, or a third
counting row on one area since the last sweep, fails until the sweep
ticket is filed) and `docs/engine/friction.md`.

## Nick input

None.

## Scope

**In:**
- `cargo xtask code-lines [--base <ref>] [--tree]`.
- `docs/engine/friction.md`: its *Areas* list (`screen`, `view`, `skin`,
  `input`, `text`, `audio`, `save`, `sim`, `tooling`, `game`) and the
  empty log table of the `engine-friction` skill, step 7, with `merge=union`
  in `.gitattributes`.
- `cargo xtask friction-check`, in CI's `tickets` job and `gates --fast`.
- The skill's "until 0103" lines replaced; `docs/engine/README.md`, a
  short page: the pin, friction, where engine requests go.

**Out (do not do):**
- The pin ledger (0104).

## Implementation steps

1. Port from Visions' `code_lines.rs` and `friction_check.rs`.
2. Write the log and the README; update `engine-friction`, `work-ticket`
   and `retro`.

Estimated size: about 1,300 changed lines.

## Acceptance criteria

- [ ] `cargo xtask code-lines` matches a hand count on a sample diff.
- [ ] `cargo xtask friction-check` fails on a fixture with three counting rows on one area and passes once a sweep ticket names it.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: test modules left out of the count; the sweep trigger.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
