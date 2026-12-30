---
name: run-gates
description: Use when about to push a commit, or when CI fails and you need to reproduce it. Covers this game's gates on top of shuyi-gates, CI's jobs and what each needs locally. Not for what every Shuyi game's gates, lint or snapshots mean (shuyi-gates) or writing tests (shuyi-test).
metadata:
  version: "1.0"
---

# Run the local gates

**Read [`shuyi-gates`](../shuyi-gates/SKILL.md) first.** It holds what a
game on Shuyi Engine's gates are and mean: the order (fast to slow, stop
at the first failure), never weakening a gate, `lint`'s findings and
problem codes, the rules crate's fence, snapshots, and a CI failure this
machine doesn't reproduce. This skill holds this game's list.

Run `cargo shuyi private-assets` in a new worktree before the first
build, so the gates read the private files as CI does.

## The list, fast to slow

```bash
cargo fmt --all --check
typos
cargo shuyi lint                      # keys, check-text, the rules crate's fence
cargo shuyi check-skills .claude/skills
pwsh -File scripts/sync-agent-skills.ps1 -Check
cargo shuyi app-info --check
cargo shuyi check-leaks
cargo clippy --workspace --all-targets --locked -- -D warnings
PROPTEST_RNG_SEED=150 cargo test --workspace --locked
cargo shuyi verify
cargo shuyi check
cargo shuyi check --target all
cargo shuyi check-keys
```

Touched only one crate? Its clippy and tests (`-p <crate>`) are enough
before the push; CI runs the workspace. A change to `.github/` also runs
`zizmor --min-severity medium .github/workflows` and `actionlint` if they
are installed (`cargo install --locked zizmor`). A change to
`Cargo.toml` or `Cargo.lock`: `cargo deny check` and `cargo machete`.

Ticket 0102 brings `cargo xtask gates [--fast|--full]`, one command that
picks the gates a diff needs, and a pre-push hook that runs the fast ones.
Until then, this list is run by hand.

## What CI runs

| Workflow | Job | Required check | Reproduce with |
| -------- | --- | -------------- | -------------- |
| `ci.yml` | `gates` | through `ci-result` | the list above |
| `ci.yml` | `checks` (`security.yml`: typos, zizmor, deny, machete, `ci-result.sh`'s tests) | through `ci-result` | `typos`, `zizmor`, `cargo deny check`, `cargo machete`, `bash scripts/ci-result.test.sh` (needs jq) |
| `ci.yml` | `ci-result` | `ci-result`, the only one | fails when a job it needs failed or was cancelled |
| `codeql.yml` | `analyze`, `codeql-result` | none | nothing local; read its alerts under Security |

A newer push to a pull request cancels its older `ci.yml` run, whose
`ci-result` is then red: read the newest commit's run only.

- **The proptest seed:** CI fixes `PROPTEST_RNG_SEED=150`, so a red
  proptest reproduces locally with the same variable.
- **typos:** a word of ours (a name, a game term) goes in `_typos.toml`
  with where it comes from; never a fragment of a commit hash (its
  `extend-ignore-re` skips hashes).
- **deny:** a new crate with a license outside the list is a licensing
  question (AGENTS.md rule 6), never an allow-list edit to pass. An
  advisory with no fix upstream gets an `ignore` entry with a reason.
- **check-skills:** every skill's frontmatter and links; after adding or
  editing a skill, run `pwsh -File scripts/sync-agent-skills.ps1` so the
  Codex loaders in `.agents/skills/` follow.

Never weaken a gate to pass it. A gate that is genuinely wrong is a
harness problem (AGENTS.md rule 12): a `Harness problems:` line and a
ticket.
