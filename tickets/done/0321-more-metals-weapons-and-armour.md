---
id: "0321"
title: More metals, weapons and armour
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0320"]
nick_input: none
completed: 2026-12-23
---

# 0321 — More metals, weapons and armour

## Context

Four tabs of the Smithing page had no work, and tin and copper no use (`docs/design/smithing.md`).

## Nick input

None. What was assumed is listed for him in `docs/design/smithing.md` §9.

## Scope

**In:**
- seven metals to smelt and thirteen alloys
- fourteen weapons, eighteen pieces of armour and three shields in up to five metals; links and arrowheads
- upgrading by each trade
- a tab that waits on another trade is not shown until something on it opens

**Out (do not do):**
- The ores and gems themselves: they stand in one file (`standins_smithing.ron`) until the piece that owns them joins.

## Acceptance criteria

- [x] Each trade opens something new at least every twelve levels (`crates/game/tests/smithy.rs`).
- [x] No miss takes the only one of a thing.
- [x] Each better set leaves the same wolf fewer wounds to deal.
- [x] Upgrading adds at most a fifth of what an hour of making is worth.
- [x] The GDD parts this changes are updated.
- [x] All gates in the `run-gates` skill pass.
