---
id: "0632"
title: The coats on the Collection page
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0355"]
nick_input: none
completed: 2026-12-24
---

# 0632 — The coats on the Collection page

## Context

Which coats were owned could only be read as a number in the herd book.

## Nick input

None: asked for after demo 17 (`docs/design/ranch.md` §5).

## Scope

**In:** a Coats tab with a row for each kind; notices of a first coat and a complete set; both in the away
report; the coats never owned named on the pairing sheet; ways to the tab from there and from the herd book.

**Out (do not do):** new drawings of animals, their names.

## Acceptance criteria

- [x] Every kind is on the tab, with a padlock while none was owned.
- [x] Every coat of every kind has a picture and a name.
- [x] A click on a row leads to where the kind is bought, bred or tamed.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/coats.rs`: the tab, the marks, the notice and the report.
- `crates/game/tests/coats.rs`: pictures and names.

## Completion notes

The cheat `cheat_coats` fills some sets, for the gallery's `collection-coats` pictures.
