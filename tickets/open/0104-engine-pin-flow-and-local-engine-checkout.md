---
id: "0104"
title: Engine pin flow: pin skill, ledger and local engine checkout
type: infra
milestone: M0 Setup
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0101"]
nick_input: none
completed:
---

# 0104 — Engine pin flow: pin skill, ledger and local engine checkout

## Context

The game names the engine's released version in `Cargo.toml`, or for a
while a commit in its `[patch.crates-io]` (ticket 0699, the
`engine-change` skill §4), and
the template's `engine-changes.yml` keeps one `engine-changes` issue from
`cargo shuyi changes` weekly. Visions of Shuyi moves its pin with `cargo xtask
engine-pin` (a `shuyi-engine.rev` file mirrored into `Cargo.toml`), keeps
a ledger (`docs/engine/pins.md`: a decision per engine PR passed, `adopt →
NNNN` or `fixed:`), works an issue with its `engine-pin` skill (247
lines), and builds on a local engine with `cargo xtask engine [--off]`
(clone into `shuyi-engine/`, write `.cargo/engine-patch.toml`, included by
`.cargo/config.toml` as optional). The `engine-change` skill here does
those steps by hand (its §3) until this ticket.

Two engine gaps found by the bootstrap's research (ticket 0100's notes):
the template's `engine-changes.yml` has a `workflow_dispatch` with no
inputs, so the engine's `notify-dependents.yml` (`gh workflow run … -f
engine_sha=…`) can't call it; and the engine's `game-green` reads one
game's commit status only.

## Nick input

None for the game side. The engine-side requests (an `engine_sha` input
in the template's `engine-changes.yml`; `game-green` for several games)
are engine tickets, filed only with Nick's OK (`engine-change` §2).

## Scope

**In:**
- First check whether `cargo shuyi` already has a local-engine mode
  (`cargo shuyi docs engine path`); use it if so.
- Otherwise `cargo xtask engine [--off]` and the optional include in
  `.cargo/config.toml`.
- `cargo xtask engine-pin [<X.Y.Z>|<commit>] [--report] [--check]`: a
  version moves the five in `Cargo.toml` and takes the patch away, a
  commit writes the patch, and `Cargo.lock` follows; `--report`
  lists the engine PRs between two pins; `--check` (CI) fails when the
  ledger lacks the move's section, or a patch misses one of the crates.
- `docs/engine/pins.md` (ledger, `merge=union`) and the `engine-pin`
  skill, adapted to the `engine-changes` issue; AGENTS.md rule 1's
  exception names it.
- `engine-change` §3 and §4 rewritten on the commands.

**Out (do not do):**
- The hourly watcher crate of Visions of Shuyi (`engine-watch`, 2,918 lines): the
  engine template's workflow is enough until it isn't.
- The `engine-status` commit-status job (waits on the engine's
  `game-green` supporting several games).

## Implementation steps

1. Port `engine.rs` (723 lines) and the pin part of Visions' xtask.
2. Write the ledger, the skill, the edits.

Estimated size: about 1,800 changed lines.

## Acceptance criteria

- [ ] `cargo xtask engine` then `cargo build` builds on the checkout; `--off` restores the pin and `Cargo.lock`.
- [ ] `cargo xtask engine-pin` changes every engine crate and `Cargo.lock` in one step, to a version and to a commit.
- [ ] CI fails a pin move with no ledger section.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: rewriting the versions and the patch in a fixture `Cargo.toml`; the ledger check.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
