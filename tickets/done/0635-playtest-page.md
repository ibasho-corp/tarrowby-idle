---
id: "0635"
title: The playtest page gets each new build
type: infra
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: setup
completed: 2026-12-24
---

# 0635 — The playtest page gets each new build

## Context

Testers outside the team play the game on a restricted itch.io page behind a
password, pushed as Visions of Shuyi pushes its own (ADR-0001). The web build
is `cargo shuyi web --release` until ticket 0524.

## Nick input

**Setup:** the itch.io page, the secret `BUTLER_API_KEY` and the variable
`ITCH_PLAYTEST_PROJECT` (`docs/releasing.md`).

## Scope

**In:**
- `.github/workflows/playtest-itch.yml` and `.github/actions/butler`.
- `scripts/playtest-push.mjs`: one push for CI and for a machine, which holds
  back a build older than the page's, with its tests.
- `docs/releasing.md`.

**Out (do not do):**
- The store's pages, and the packages of a release (`release.yml`).
- The engine's `export web` (0524).

## Acceptance criteria

- [x] Both builds are made and checked on CI, on this ticket's pull request.
- [x] An older build, or a page that can't be read, is never pushed to.
- [x] The web build plays in a headless browser.
- [x] The ticket changes no game system, so the GDD stays as it is.
- [x] The gates that read the changed files pass.

## Tests required

- `node --test scripts/playtest-push.test.mjs`, which the workflow runs first.

## Completion notes

- The guard compares with every channel of the page, not only its own: a save
  goes from the web to Windows by export and import.
- butler doesn't list a build uploaded by hand on the site, as the first one
  was, so the workflow's `FIRST_VERSION` names the oldest version to push.
- The web build of 0.5.0 in headless Chrome: the title in one to two seconds
  from the same machine, work, sound after a click, the save after a reload and
  an hour away all right, also in another site's frame. 20.6 MB to download
  before the title without `wasm-opt`, and the music as it plays.
- The first real push happens when this is merged and `main` is at 0.5.0.
- Fullscreen on a 1080p screen shows the game at 1280 × 720 with black around
  it: ticket 0410.
