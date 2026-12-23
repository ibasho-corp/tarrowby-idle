---
id: "0336"
title: Firemaking, charcoal and fires that burn
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0335"]
nick_input: none
completed: 2026-12-22
---

# 0336 — Firemaking, charcoal and fires that burn

## Context

Two skills of the Firemaking page had no work, and fuel only went into lumps.

## Nick input

Defaults built as said in `docs/design/open-questions.md`, Q22 and Q24.

## Scope

**In:** eleven things of Firemaking, six of the charcoal pit, five piles that
burn by themselves; a fuel for each hearth, burnt only at work, live and away;
Firemaking makes it last and learns from it.

**Out (do not do):** soot, weather, a chimney's smoke.

## Acceptance criteria

- [x] Any split of the time, live or away, burns the same fuel
  (`crates/rules/tests/fires.rs`).
- [x] A fire that runs out says so once, stops no work, and lights again by
  itself.
- [x] No charcoal has the tag `fuel`, so no recipe that takes any fuel eats it.
- [x] All gates in the `run-gates` skill pass.
