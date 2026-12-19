---
id: "0111"
title: Game skills for Dependabot upkeep and the Rust bump
type: infra
milestone: M0 Setup
model: sonnet-5 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0111 — Game skills for Dependabot upkeep and the Rust bump

## Context

Dependabot (0100) opens weekly grouped PRs for cargo and GitHub Actions.
The engine has `dependency-upkeep` (how an agent works those PRs:
changelogs, `cargo deny`, the cooldown, never merging) and `bump-rust`
(moving `rust-toolchain.toml` and the `rust-version`) skills for its own
repository; Visions of Shuyi has neither. A game version of each saves every session
from rediscovering the steps.

## Nick input

None.

## Scope

**In:**
- `dependency-upkeep` and `bump-rust` skills adapted from the engine's
  `.claude/skills/`, for this game: the template's pins, the engine pin
  (the Rust version follows the engine's), the gates, and that Nick
  merges.
- The loaders regenerated.

**Out (do not do):**
- Bumping anything.

## Implementation steps

1. Read the engine's two skills; adapt; `cargo shuyi check-skills`.

Estimated size: about 350 changed lines.

## Acceptance criteria

- [ ] Both skills pass `cargo shuyi check-skills .claude/skills`.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None (skills).

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
