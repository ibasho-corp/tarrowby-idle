---
id: "0745"
title: "The leak check compares the private item texts too"
type: chore
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: done
completed: 2026-12-28
---

# 0745 — The leak check compares the private item texts too

## Context

`cargo shuyi check-leaks` compared scripts, maps and language packs only. The private names and descriptions of items,
pages and actions are in none of those, so a public file could repeat them and nothing said so.

## Nick input

`None.`

## Scope

- `shuyi.ron`'s `leaks.text` names the private `files/content/text/`.
- The public lines that stood in both repositories are worded anew, with no exception. Most describe the iron and stone
  tools, whose sentences the private texts of the other metals repeat. No name in the shipped game changes: "Shard road
  to the mine" is the stand-in road's, which the private file replaces.
- Two code comments and a test's made-up text no longer repeat the grove's action.

## Out of scope

The design document (`private/docs/gdd/`): `leaks.text` reads RON, JSON and CSV, not Markdown, and CI's checkout of the
private files leaves `docs/` out.

## Acceptance criteria

- [x] `cargo shuyi check-leaks` reads the private texts and finds no quote, at the commit `private.rev` names and with
  the newer private files.
