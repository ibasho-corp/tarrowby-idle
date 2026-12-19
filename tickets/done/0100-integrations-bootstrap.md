---
id: "0100"
title: Integrations bootstrap from Visions of Shuyi's setup
type: infra
milestone: M0 Setup
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: setup
completed: 2026-12-19
---

# 0100 — Integrations bootstrap from Visions of Shuyi's setup

## Context

Nick asked for this game to have the same project setup and integrations
as Visions of Shuyi, the engine's first game (ADR-0001). The repository
was made with `shuyi new --template blank` (private files in
`ibasho-corp/wurmvor-idle-assets`, desktop and web), which gives the
gates, the release and the engine's skill pack but none of Visions'
process. An inventory compared each Visions piece with the template and
sorted it into "port now", "follow-up ticket" and "skip".

## Nick input

**Setup** after merge (none can be done by an agent without his OK):

1. **Ruleset on `main`** (*Settings → Rules → Rulesets → New branch
   ruleset*): target the default branch; block deletion and force
   pushes; require a pull request; require these status checks:
   `ci-result`, `codeql-result`, `deny`, `machete`, `typos`, `zizmor`;
   bypass: repository admins. Later tickets add `tickets` (0101) and
   `mutants (diff)` (0106).
2. **Code scanning:** keep CodeQL's *default setup* off (*Settings → Code
   security*): `codeql.yml` is the setup, and the two conflict.
3. **Dependabot:** turn on *Dependabot alerts* and *Dependabot security
   updates* (*Settings → Code security*).
4. **SonarCloud:** import the project `ibasho-corp_wurmvor-idle` and add
   the secret `SONAR_TOKEN` (ticket 0105 has the clicks). Until then the
   CI `sonar` job skips, green.
5. **CodeRabbit:** install the CodeRabbit GitHub app on this repository
   if it isn't organization-wide. Reviews run only when an agent asks.
6. **Labels:** `sonar`, `engine-changes`, `proptest-seed`, `long-run`.
7. **`LICENSE`:** copied from Visions with the game's name set to
   "Wurmvor Idle (working title)" and Visions' story words replaced by
   this game's (data, items, recipes): it needs Nick's OK, since the
   license is his call (AGENTS.md rule 6).

## Scope

**In:**
- Security and supply chain: `codeql.yml` (+ `codeql-result`),
  `scorecard.yml`, `security.yml` (deny, machete, typos, zizmor),
  `.github/dependabot.yml`, `.github/zizmor.yml`, `deny.toml`,
  `_typos.toml`.
- CI: the template's `ci.yml` extended; `scripts/ci-result.sh`;
  `.github/actions/rust-toolchain`; `sonar-project.properties`.
- Process: `tickets/`, `docs/adr/` (0000, 0001, 0002), `docs/design/`,
  `docs/ROADMAP.md`, `.github/pull_request_template.md`.
- `AGENTS.md` merged; the game's skills and their Codex loaders.
- `.mcp.json`, `.claude/settings.json`, `.editorconfig`,
  `.gitattributes`, `.gitignore`; `LICENSE`, `THIRD_PARTY_ASSETS.md`;
  `.coderabbit.yaml`; the follow-up tickets 0101–0113.

**Out (do not do):**
- Anything in `crates/game/src`; any xtask command; any engine ticket.

## Acceptance criteria

- [x] Every bootstrap item is in the PR (list below).
- [x] `cargo fmt --all --check`, `cargo shuyi check`, `lint`,
  `check-text`, `check-skills .claude/skills`, `app-info --check`,
  `typos`, `cargo deny check`, `cargo machete`, `zizmor --min-severity
  medium .github/workflows` and `actionlint` pass locally.
- [x] Each CI job passes on a repository without the Sonar and CodeRabbit
  setup (`sonar` skips green without `SONAR_TOKEN`).
- [x] The GDD: no game system changed.

## Completion notes

**What was done**

- `ci.yml`: the template's `gates` job now installs Rust through
  `.github/actions/rust-toolchain` (Visions' fix for rust-cache keys
  that differed between runner images) and also runs `cargo shuyi
  check-text`, `check-skills .claude/skills` and `app-info --check`;
  `PROPTEST_RNG_SEED=150` is fixed for the workflow; a `sonar` job (clippy
  JSON and `cargo llvm-cov` coverage on the public files, then the
  SonarCloud scan) runs only with the secret and skips green otherwise;
  `ci-result` aggregates `gates` and `sonar` through
  `scripts/ci-result.sh` (a cancelled job is red only on the commit still
  at the head).
- `codeql.yml`, `security.yml`: Visions' minus its `changes.yml`
  docs-only classifier (ticket 0106 brings it back), so every job runs on
  every PR. `scorecard.yml`, `dependabot.yml` as Visions'.
- `deny.toml`: Visions' policy; one advisory ignore (RUSTSEC-2026-0192,
  `ttf-parser` under macroquad); Visions' other ignore
  (RUSTSEC-2025-0035) isn't in this engine pin's tree and was dropped.
- Skills: `ask-nick`, `work-ticket` (+ `references/gdd.md`),
  `write-ticket`, `write-adr`, `engine-change`, `engine-friction`,
  `content-change`, `run-gates`, `retro`, adapted: Visions' story,
  dialogue, Playdate, tileset, pin-file and Act 1 parts removed; every
  `cargo xtask` command this repository lacks is named as "until ticket
  01NN" with the hand-run equivalent. `scripts/sync-agent-skills.ps1`
  copied; `.agents/skills/` generated (24 loaders, `-Check` passes).
- `AGENTS.md`: the template's text kept (layers, gates, lookup, private
  files, ask first) with Visions' *Who decides what*, the 12 hard rules
  adapted, three new rules (13 sourcing from Wurmpedia, 14 names and the
  placeholder title, 15 Melvor Idle as a UX reference only), the
  bought-art and no-picture rule, the environment notes and the
  never-a-bare-`@` rule. *When the engine is wrong* now hands engine
  reports to the `engine-change` skill with Nick's OK.
- Tickets 0101–0112 are the inventory's follow-ups A–L; 0113 (a neutral
  crate name, app id and save folder before any handout) is new, from
  rule 14.

**Deviations**

- `shuyi.ron` gained a `check_text` part (`crates/game/src`, at most 0
  literals): `cargo shuyi check-text` refuses to run without one
  (SH1002), and the template has none.
- `release.yml`'s `gates` job (which calls `ci.yml`) now grants
  `pull-requests: read`: a called workflow's job can't ask for more than
  its caller, and `ci-result` needs it.
- `.github/zizmor.yml` ignores the template `export.yml`'s
  `unpinned-images` finding (its image is pinned by digest by its
  caller), as the engine's own zizmor config does: without it the new
  `zizmor` job fails on a template file.
- `Cargo.lock` is committed (its own commit): the template's first push
  had none, so `ci.yml`'s "Cargo.lock is committed" step failed on
  `main`.
- `.gitignore` also ignores `/.claude/worktrees/` (agent worktrees inside
  the main checkout).
- `.claude/settings.json` holds only `MCP_TIMEOUT`; the pr-size hooks
  wait for 0102.

**Engine candidates** (for Nick; none filed, `engine-change` §2): the
template's `engine-changes.yml` takes no `engine_sha` input, so the
engine's `notify-dependents.yml` can't dispatch it; the engine's
`game-green` reads one game's status only; every game copies the security
workflows, the zizmor config and the `ci-result` aggregate by hand, which
the template's base could ship; `check-text` needs a `check_text` part
the template doesn't write. Already ticketed in the engine: 3445
(per-change private pins), 3448/3449 (`shuyi-process`), 2578 (`shuyi
skills`).

GDD: no system change.

Nothing for the playtest: no gameplay.
