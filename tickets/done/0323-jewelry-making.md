---
id: "0323"
title: Jewelry making
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0320"]
nick_input: none
completed: 2026-12-23
---

# 0323 — Jewelry making

## Context

Rings and necklaces are the third thing metal is for (`docs/design/smithing.md` §5).

## Nick input

None. What was assumed is listed for him in `docs/design/smithing.md` §9.

## Scope

**In:**
- cut gems, rings and necklaces in six metals, five stones to set in each
- eight things to sell
- a shop tab for uncut rock crystal and garnet

**Out (do not do):**
- Enamel, engraving.

## Acceptance criteria

- [x] Setting a stone never fails.
- [x] A topaz ring makes gathering faster and nothing else.
- [x] The GDD parts this changes are updated.
- [x] All gates in the `run-gates` skill pass.
