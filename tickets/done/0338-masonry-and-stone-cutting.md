---
id: "0338"
title: Masonry and Stone cutting
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0337"]
nick_input: none
completed: 2026-12-22
---

# 0338 — Masonry and Stone cutting

## Context

Rock shards sold for a copper and built nothing.

## Nick input

None.

## Scope

**In:** twelve things of cut stone and eleven of masonry; daub, quicklime and
mortar; the stone chisel, from the smith, and a crude one from the trader; the
motion of a hammer and chisel; stand-ins for rough stone and pitch until the
ticket that brings them.

**Out (do not do):** walls, a bathhouse.

## Acceptance criteria

- [x] No cut stone has the tag `stone`.
- [x] Every grade of a station is built of things that open at or under its
  level.
- [x] All gates in the `run-gates` skill pass.
