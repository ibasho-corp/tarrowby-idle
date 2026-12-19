---
id: "0108"
title: Playtest build on itch.io from every push to main
type: infra
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: setup
completed:
---

# 0108 — Playtest build on itch.io from every push to main

## Context

The game is web-first, and Nick plays builds, not branches. Visions of Shuyi pushes
every merge to `main` as a full web build, with the private files and
the debug tools, to a restricted, password-protected itch.io project,
channel `web` (`playtest-itch.yml`, 101 lines; `.github/actions/butler`
and `binaryen`). The template's `export.yml` already builds a web package
and seals it with `PRIVATE_ASSETS_KEY`.

## Nick input

**Setup:**
1. On itch.io, *Dashboard → Create new project*: kind HTML, visibility
   *Restricted* with a password; note its `user/game` slug.
2. *Account → API keys*: generate a key; GitHub *Settings → Secrets and
   variables → Actions*: secret `BUTLER_API_KEY`, variable
   `ITCH_PLAYTEST_PROJECT` = the slug.

## Scope

**In:**
- `playtest-itch.yml` on push to `main`: `cargo shuyi web` with the
  private files and the debug tools (the template's `export.yml` patterns),
  then butler to `$ITCH_PLAYTEST_PROJECT:web`; skips with a notice when
  the secret or variable is missing.
- `shuyi.ron`'s `private_assets.leaks.uploads`: the workflow uploads to
  itch, not as a GitHub artifact; `cargo shuyi check-leaks` passes.
- AGENTS.md: where Nick plays the latest build.

**Out (do not do):**
- Releases and the public store page (0112, `08xx`).

## Implementation steps

1. Port Visions' workflow and actions, replacing its private-assets
   action by `.github/actions/private-files`.

Estimated size: about 300 changed lines.

## Acceptance criteria

- [ ] A push to `main` updates the itch project's `web` channel; the page asks for the password.
- [ ] No GitHub artifact of the run holds the private files.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None beyond a run on `main`.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
