---
id: "0102"
title: PR size warning, local gates command and pre-push hook
type: infra
milestone: M0 Setup
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0101"]
nick_input: none
completed:
---

# 0102 — PR size warning, local gates command and pre-push hook

## Context

AGENTS.md rule 10 keeps a PR under about 3,000 changed lines, and
`run-gates` lists the gates to run by hand, because the bootstrap (0100)
had no xtask. Visions of Shuyi has `cargo xtask pr-size [--hook]` (classifies
generated files by `.gitattributes`' `linguist-generated`; a
`.claude/settings.json` PreToolUse hook on `git commit`, `git push` and
`gh pr create`; a CI step), `cargo xtask gates [--fast|--full|--list]`
and `push-guard` (no push to a merged PR's branch), run by
`scripts/git-hooks/pre-push`. Engine ticket 3449 would give every game
these.

## Nick input

None.

## Scope

**In:**
- `cargo xtask pr-size [--hook] [--base <ref>]`: changed lines against
  the merge base, without `linguist-generated` and binary files; warns
  past 2,000 and 3,000, never fails.
- The hooks in `.claude/settings.json` (Bash and PowerShell, as Visions'),
  keeping `MCP_TIMEOUT`.
- A `pr-size` step in CI's `tickets` job (0101), as a warning.
- `cargo xtask gates [--fast|--full|--list]`: `run-gates`' list in its
  order, stopping at the first failure; `--fast` is fmt, typos,
  ticket-lint, id-check, mentions and the push guard.
- `cargo xtask push-guard` and `scripts/git-hooks/pre-push` running
  `cargo xtask gates --fast` (the template's `post-checkout` stays).
- The skills' "until 0102" lines (`run-gates`, `work-ticket`, AGENTS.md
  rule 10) replaced by the commands.

**Out (do not do):**
- Picking gates by a docs-only classifier (`changes.yml`): 0106.
- code-lines (0103).

## Implementation steps

1. Port from Visions' `crates/xtask/src/{pr_size,gates}.rs` (1,363 and
   919 lines with tests), trimmed to this repository's gates.
2. The hook file, the CI step, the pre-push script, the doc edits.

Estimated size: about 1,600 changed lines.

## Acceptance criteria

- [ ] `cargo xtask pr-size` on this branch counts what `git diff --stat` counts minus the generated files.
- [ ] A `git commit` in Claude Code runs the hook and prints the size.
- [ ] `git push` runs `gates --fast` and refuses a push when fmt fails.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the classification of generated, binary and hand-written files; the thresholds.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
