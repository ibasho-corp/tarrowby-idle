---
id: "0105"
title: SonarCloud backlog: weekly triage into issues, and the sonar skills
type: infra
milestone: M0 Setup
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: setup
completed:
---

# 0105 — SonarCloud backlog: weekly triage into issues, and the sonar skills

## Context

The bootstrap (0100) added `sonar-project.properties` (key
`ibasho-corp_tarrowby-idle`) and a CI `sonar` job. Ticket 0752 deleted both:
without the secret the job only skipped, and billed a minute a run. SonarCloud
is free for public repositories only, so check the price first if this one is
private by then. Visions of Shuyi also files SonarCloud's backlog weekly as batched GitHub
issues labelled `sonar` (`sonar-triage.yml`, `tools/sonar-triage/`: a
787-line PowerShell script, `policy.jsonc`, a README; anonymous reads of a
public project, `GITHUB_TOKEN` only), each fixed on a `sonar/<slug>`
branch with its `sonar-fix` skill.

## Nick input

**Setup** (before this ticket's PR can pass):
1. At sonarcloud.io, sign in with GitHub, *+ → Analyze new project*, pick
   `ibasho-corp/tarrowby-idle` in the `ibasho-corp` organization.
2. In the project, *Administration → Analysis Method*: turn *Automatic
   Analysis* off (CI sends the analysis).
3. *My Account → Security*: generate a token; in GitHub, the repository's
   *Settings → Secrets and variables → Actions → New repository secret*,
   name `SONAR_TOKEN`.
4. *Issues → Labels*: create the label `sonar`.

## Scope

**In:**
- The CI `sonar` job and `sonar-project.properties` again, from the commit
  before 0752, in `ci-result`'s `needs`.
- `.github/workflows/sonar-triage.yml` and `tools/sonar-triage/`, copied
  with the default `ProjectKey` changed to `ibasho-corp_tarrowby-idle`.
- The `sonar-triage` and `sonar-fix` skills, adapted; the loaders
  regenerated (`scripts/sync-agent-skills.ps1`).
- AGENTS.md rule 1 and `tickets/README.md`: a `sonar` issue is its own
  ticket.

**Out (do not do):**
- A `sonar` job that runs without the secret.

## Implementation steps

1. Copy and adapt; run the script once against the project with
   `-WhatIf` (or its dry-run flag).

Estimated size: about 1,100 changed lines (mostly the copied script).

## Acceptance criteria

- [ ] The CI `sonar` job runs the scan (not the skip) on a pull request.
- [ ] A manual run of `sonar-triage.yml` files or updates `sonar` issues.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None beyond a dry run (the script is a copy).

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
