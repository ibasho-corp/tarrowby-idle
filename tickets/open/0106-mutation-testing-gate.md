---
id: "0106"
title: Mutation testing gate on pull requests, with a docs-only skip
type: infra
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: blocked
blocked_by: []
nick_input: setup
completed:
---

# 0106 — Mutation testing gate on pull requests, with a docs-only skip

## Context

Visions of Shuyi gates each PR on mutation testing of the lines it changed
(`mutants.yml`, 562 lines: shards of at most 60 mutants, a weekly
baseline; `.cargo/mutants.toml` with `gitignore = false` so `private/` is
seen; `.config/nextest.toml`'s `ci` and `mutants` profiles;
`scripts/mutants-iterate-trim.sh`), with a required check `mutants
(diff)`, and skips heavy jobs on docs-only PRs (`changes.yml`, 290 lines).
It is worth it once the pure rules crate exists: the rules are where a
missed test costs most.

**Blocked:** until the first rules-crate ticket (a `02xx` ticket, not yet
filed) is in `done/`; whoever files it adds its id to this ticket's
`blocked_by` and sets `status: todo`.

## Nick input

**Setup** after merge: add `mutants (diff)` to the ruleset's required
checks on `main`.

## Scope

**In:**
- `mutants.yml`, `.cargo/mutants.toml` (exclude `crates/game/src/main.rs`
  and `app_info.rs`), `.config/nextest.toml`, the trim script.
- `changes.yml`, the docs-only classifier, used by `ci.yml`, `codeql.yml`
  and `security.yml` to skip heavy jobs on a docs-only PR (without
  Visions' private pin-tree compare).
- `run-gates`: CI runs mutation testing; never locally before a push.

**Out (do not do):**
- Mutating `crates/game` screens.

## Implementation steps

1. Port the workflow and configs; keep the shard size.
2. Wire `changes.yml` into the three workflows; check `ci-result` and
   `codeql-result` still pass on a skipped job.

Estimated size: about 1,200 changed lines.

## Acceptance criteria

- [ ] A PR that changes the rules crate runs `mutants (diff)` on its changed lines.
- [ ] A docs-only PR skips clippy, tests and CodeQL's Rust leg, and `ci-result` is green.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- A PR with a deliberately untested branch shows a surviving mutant (in the PR, reverted before merge).

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
