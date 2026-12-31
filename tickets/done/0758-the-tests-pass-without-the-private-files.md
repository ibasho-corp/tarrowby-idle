---
id: "0758"
title: The tests pass without the private files
type: infra
milestone: M4 Release
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0758 — The tests pass without the private files

## Context

A pull request opened by Dependabot can't read the private repository, so its
gates run on the public files alone. Many of the game crate's tests looked for
things only the private files have and failed there, so no such pull request
could turn green.

## What was done

- `game::has_private_files` says whether the build holds the private files.
  Only the tests ask it.
- A test that needs what only those files have passes over that part without
  them, and still checks the rest. With them it checks what it checked before.
- `taiki-e/install-action` goes from 2.91.5 to 2.91.7, as Dependabot asked.

## Acceptance criteria

- [x] Without the private files every test of the workspace passes.
- [x] With them no test checks less than before.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
