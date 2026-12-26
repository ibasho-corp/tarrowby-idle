---
id: "0656"
title: A save keeps all of the report of a time away
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0656 — A save keeps all of the report of a time away

## Context

A game closed while it catches up opens again in the middle of the time away. Its save had no
place for the new coats and the season of the report, so those were lost.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** the two fields, and a check that every field of the report survives a save.

**Out (do not do):** the report's look.

## Acceptance criteria

- [x] A save in the middle of a time away keeps every field of its report.
- [x] A field added to the report later and left out of the save fails a test.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/report_saved.rs`: a report that says something in every field, saved and loaded.

## Completion notes

The test names every field without a `..`, so a new one doesn't build until it has a value there, and
then fails, by name, until the save keeps it. A field left at its empty value fails too.
