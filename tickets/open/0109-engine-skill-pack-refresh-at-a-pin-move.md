---
id: "0109"
title: Refresh the engine's skill pack at a pin move, and check it in CI
type: infra
milestone: M0 Setup
model: sonnet-5 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0109 — Refresh the engine's skill pack at a pin move, and check it in CI

## Context

`.claude/skills/shuyi-*` is the engine's skill pack as `shuyi new` copied
it at the pin, never edited here. When the pin moves the pack goes stale.
Visions of Shuyi re-copies and checks it with `cargo xtask skill-pack [--check]`
(forwarded to its tool program), and its CI runs `--check`. The engine's
ticket 2578 (`shuyi skills` write/check) would make this an engine
command for every game.

## Nick input

None.

## Scope

**In:**
- First check whether the pinned engine has the command (`cargo shuyi
  docs skills`, `cargo shuyi skills --help`); if so, use it.
- Otherwise a small `cargo xtask skill-pack [--check]` (needs 0101's
  crate) or a script that copies the engine's `skills/` (in the released
  `shuyi-cli` package: `.package/skills/`; at a patch's commit: `skills/`)
  for the skills present (module skills only when their module is on).
- A CI step `--check` in `ci.yml`'s `gates`; then
  `scripts/sync-agent-skills.ps1 -Check`.
- `engine-change` §4 names the command.

**Out (do not do):**
- Editing any `shuyi-*` skill.

## Implementation steps

1. Look for the engine command; else write the copy and check.

Estimated size: about 250 changed lines.

## Acceptance criteria

- [ ] `--check` passes on the current pin and fails after editing a `shuyi-*` file.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- The `--check` failure above, by hand or as a test.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
