# ADR-0001: Replicate Visions of Shuyi's process on this game

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0100, 0752
- **Amended:** 2026-12-30 (0752): the SonarCloud job is gone, since it only
  ever skipped; ticket 0105 says what bringing it back takes.

## Context

This game was made with Shuyi Engine's `shuyi new` (the blank template,
private files in `ibasho-corp/tarrowby-idle-assets`, desktop and web). The
template gives a game its gates (`ci.yml`), its release, the engine's skill
pack and the private files, but none of the process Visions of Shuyi, the
engine's first game, grew around it: tickets, ADRs, Nick's design
decisions, security scanning, SonarCloud, the one required check, agent
skills for each step. Nick asked for the same setup here. Visions also
grew a 13,000-line `xtask` crate and several large workflows that this
game doesn't need on day one.

## Decision

Port Visions' process in one bootstrap PR, adapted, and file the rest as
tickets:

- **Now:** CodeQL, OSSF Scorecard, cargo-deny, cargo-machete, typos and
  zizmor; Dependabot; the template's `ci.yml` extended with `check-text`,
  `check-skills`, `app-info --check`, a fixed proptest seed, a SonarCloud
  job that skips without its token, and the `ci-result` aggregate
  (`scripts/ci-result.sh`); the ticket system (`tickets/`), ADRs, design
  docs and roadmap; `AGENTS.md`'s hard rules; the game's own skills
  (`ask-nick`, `work-ticket`, `write-ticket`, `write-adr`,
  `engine-change`, `engine-friction`, `content-change`, `run-gates`,
  `retro`) with their Codex loaders; `.mcp.json`; CodeRabbit on request;
  the license and the third-party registry.
- **Later, as tickets 0101–0112:** the process lint and ids, PR size and
  local gates, friction measurement, the engine pin flow, the Sonar
  backlog, mutation testing, proptest exploration and the long run, the
  itch playtest page, the skill-pack refresh, the input and mockup skills,
  the upkeep skills and the release choices. Each says what it ports from
  Visions and what the engine may already offer.
- **Never:** Visions' story, writer-mirror, demo, Playdate and tileset
  machinery, and its older private-files layout (`assets-private/`, pin
  files per branch): this game uses the engine's current layout
  (`private/`, `private.rev`, the `shuyi-private-files` skill).

Where a Visions skill names a `cargo xtask` command this repository lacks,
the skill says so and names the ticket that brings it, instead of
pretending it exists.

## Consequences

- Agents work here the way they work on Visions: same rules, same skills,
  same ticket form, so a session moves between the two games without
  relearning.
- Until 0101 and 0102 land, the ticket lint, number checks and PR-size
  warning are by hand; the skills say so.
- Nick has setup steps outside the repository (the ruleset on `main`,
  SonarCloud, CodeRabbit, Dependabot alerts, labels), listed in the PR.
- The security workflows and the `ci-result` aggregate are copies every
  game makes by hand: a candidate for the engine's template
  (`docs/ROADMAP.md`, *Requests to Shuyi Engine*).

## Alternatives considered

- **Copy Visions whole** (its xtask, every workflow) — lost: thousands of
  lines for a game with no rules crate yet, much of it written for a story
  game and an older private-files layout.
- **Keep only the template's setup** — lost: no tickets, no design
  record, no security scanning; Nick asked for Visions' integrations.
- **Wait for the engine's `shuyi-process`** (engine 3448/3449) — lost for
  the skeleton (it is Markdown and copies), kept as the alternative in
  tickets 0101 and 0102.
