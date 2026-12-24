---
id: "0337"
title: "Pottery: shape by hand, fire in the kiln"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0336"]
nick_input: none
completed: 2026-12-22
---

# 0337 — Pottery: shape by hand, fire in the kiln

## Context

Clay had no use.

## Nick input

A default built as said in `docs/design/open-questions.md`, Q23.

## Scope

**In:** thirteen wares, each shaped and then fired; glaze; two better clays to
dig; the potter's wheel; a clay cooking pot; upgrading clay ware; the Load
button of what goes on by itself; the motion of a pot on a wheel.

**Out (do not do):** glass, flowerpots, jars that hold food.

## Acceptance criteria

- [x] Every unfired ware has a firing, of at most 12 hours.
- [x] A bad firing comes out at half quality, and none is lost.
- [x] What does not stack is fired one at a time and not again by itself.
- [x] All gates in the `run-gates` skill pass.
