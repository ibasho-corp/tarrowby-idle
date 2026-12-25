---
id: "0636"
title: The playtest page's Windows build can be pushed
type: bug
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: ["0635"]
nick_input: none
completed: 2026-12-24
---

# 0636 — The playtest page's Windows build can be pushed

## Context

The first run of `playtest-itch.yml` on `main` (0635) failed on Windows:
`unzip: command not found`, in `.github/actions/butler`. A Windows runner's
Git Bash has no unzip. The pull request didn't show it, since a pull request
has no key and stopped before butler. And each merge to `main` built Windows
for 20 minutes only to say that the version is too old to push.

## Scope

**In:**
- `.github/actions/butler` unpacks on both runners.
- A job of its own installs butler on both in a pull request that changes the
  page's files, with no key.
- A version below `FIRST_VERSION` is held back before the build.

**Out (do not do):**
- What is pushed, and when: as in 0635.

## Acceptance criteria

- [x] butler unpacks and prints its version on the Linux and Windows runners.
- [x] A merge to `main` below `FIRST_VERSION` stays green and builds nothing;
      a pull request still builds.
- [x] The ticket changes no game system, so the GDD stays as it is.
- [x] The gates that read the changed files pass.

## Tests required

- `node --test scripts/playtest-push.test.mjs`; the job `butler`.

## Completion notes

- Windows' own `System32/tar.exe` reads a zip; Git Bash's `tar` doesn't.
- The version comes from `shuyi.ron`'s `app`, else `Cargo.toml`. The check of
  the built program's version before a push stays.
- A real push from Windows is first seen when `main` is at 0.5.1 or later.
