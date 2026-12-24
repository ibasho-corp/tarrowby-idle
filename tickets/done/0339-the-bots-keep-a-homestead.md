---
id: "0339"
title: The bots keep a homestead
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0338"]
nick_input: none
completed: 2026-12-22
---

# 0339 — The bots keep a homestead

## Context

The pacing bots knew neither loads nor stations.

## Nick input

None.

## Scope

**In:** the bots load free rooms, light hearths, build a station that work
needs and a better one now and then; marks `built.<project>` and `burnt`; pace
targets for the five skills.

**Out (do not do):** the curve of skills, which is one for all.

## Acceptance criteria

- [x] A bot never waits for a kiln.
- [x] The five skills are measured against their targets
  (`balance/targets.ron`).
- [x] All gates in the `run-gates` skill pass.
