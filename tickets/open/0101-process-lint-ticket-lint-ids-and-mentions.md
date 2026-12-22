---
id: "0101"
title: Process lint: ticket-lint, next-id, id-check and check-mentions in a small xtask
type: infra
milestone: M0 Setup
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0101 — Process lint: ticket-lint, next-id, id-check and check-mentions in a small xtask

## Context

The bootstrap (0100, ADR-0001) ported Visions of Shuyi's ticket system as Markdown
only: nothing checks a ticket's frontmatter, a duplicate ticket or ADR
number, or a bare `@word` in a PR title, so the skills tell agents to
check by hand (`write-ticket` step 2, `write-adr` step 1). Visions does it
with `cargo xtask ticket-lint`, `next-id`, `id-check` and
`check-mentions` (its `crates/xtask/src/tickets.rs` 1,789 lines,
`ids.rs` 1,044, `mentions.rs` 94, including tests), run by a CI `tickets`
job and its pre-push hook. The engine's ticket 3448 (`shuyi-process`,
waiting on Nick's decision) would give every game these commands.

## Nick input

None. If Nick prefers to wait for engine 3448, this ticket becomes
`blocked_by: ["engine#3448"]` and ports nothing; ask only if he raises it.

## Scope

**In:**
- A `crates/xtask` crate that builds without the game (no dependency on
  `tarrowby-idle` or the engine), `publish = false`, and the `xtask` alias
  in `.cargo/config.toml` (`run -q -p xtask --`).
- `cargo xtask ticket-lint [--pr-branch]`: the frontmatter of
  `tickets/README.md` (keys, values, the `model` pairs, four-digit ids
  and `engine#NNNN`), the file name's id equals `id:`, `blocked_by` and
  `blocks` name tickets that exist, a ticket in `done/` has `status:
  done` and `completed:`, no bare `@word` in an open ticket's title;
  `--pr-branch` checks that a `tNNNN-…` branch moved ticket NNNN to
  `done/`.
- `cargo xtask next-id ticket <block>` and `next-id adr`: the next free
  number across `origin/main`, the working tree and open PRs (`gh`; a
  `warning: open PRs not checked` line without it).
- `cargo xtask id-check`: fails when this branch adds a ticket id or ADR
  number `origin/main` or another open PR holds.
- `cargo xtask check-mentions <text>`: a bare `@word` fails.
- A `tickets` job in `ci.yml`, in `ci-result`'s `needs`: `ticket-lint`
  (with `--pr-branch` on a pull request), `id-check`, and
  `check-mentions` on the PR title (passed through an env variable,
  never interpolated into the script).
- The skills' "until 0101" lines (`write-ticket`, `write-adr`,
  `tickets/README.md`) replaced by the commands.

**Out (do not do):**
- PR size, gates and push guard (0102); code-lines and friction-check
  (0103); the engine pin (0104).
- Visions' `--check-engine` network lookup of `engine#NNNN`: later, if
  needed.

## Implementation steps

1. Read Visions' `crates/xtask/src/{main,tickets,ids,mentions}.rs` (on
   GitHub, `ibasho-corp/visions-of-shuyi`); port only the checks above, trimmed of Visions' blocks, Act 1 playtest notes and story rules.
2. Unit tests on fixtures in a temp dir (a bad key, a duplicate id, a
   `blocks` loop, a bare `@` in a title).
3. The CI job and the skill edits.

Estimated size: about 1,500 changed lines (900 Rust with tests, 60 YAML,
docs).

## Acceptance criteria

- [ ] `cargo xtask ticket-lint` passes on this repository and fails on each fixture's fault with its file and line.
- [ ] `cargo xtask next-id ticket 01` prints the next free `01xx` number, open PRs included.
- [ ] CI's `tickets` job runs on a pull request and `ci-result` needs it.
- [ ] `cargo build -p xtask` builds without compiling the engine.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: each lint rule, `next-id` over fixtures, `check-mentions`.
- Integration: `ticket-lint` on the repository's own `tickets/`.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
