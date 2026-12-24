---
id: "0414"
title: "The find on screen and in the away report"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0232"]
nick_input: none
completed: 2026-12-23
---

# 0414 — The find on screen and in the away report

## Context

A find was one toast among many. It should be seen, and read after a night away.

## Nick input

None. The agent's defaults, his to change, are the questions at the end of
`docs/design/quality.md` §7.

## Scope

**In:** the card and its line; the vellum of a Masterwork or a Fabled; the away report's
finds; the log's lines; two sounds; Attunement's words and the wait on the Character page.

**Out (do not do):** a page of all finds (the Collection).

## Acceptance criteria

- [x] A Rare find is a card that leads to the thing and to its recipes.
- [x] Better ones wait in a modal, one at a time, never over another.
- [x] Finds of a night lead the report and show no card after it.
- [x] The switch in Settings hides Rare cards only.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/game/tests/it/finds.rs`; `play.ron`, two scenarios.

## Completion notes

The sounds are phrases of notes the game has. The report has no heading of its own for
finds: they are the first of its items.
