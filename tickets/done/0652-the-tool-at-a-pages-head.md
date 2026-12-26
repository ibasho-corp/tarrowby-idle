---
id: "0652"
title: The tool in use at the head of a page of work
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0652 — The tool in use at the head of a page of work

## Context

A page of work said nothing of the tool it is done with, but in a recipe's own numbers.

## Nick input

None.

## Scope

**In:** the tool of the work pointed at, running or picked, at the page's head: icon, name, quality, a hint of what it adds
and its wear, and a click to it; with none owned, which is needed and the way to its source.

**Out (do not do):** the fights' page, which has its gear beside it.

## Acceptance criteria

- [x] Every page whose work takes a tool shows it, a new page included: `job` matches every kind of page.
- [x] Nothing overlaps or is cut at 1280 by 720.
- [x] The GDD says it.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/in_use.rs`: every work of the content, with and without its tool; the farm by its plot.
- `fits::`: the gallery and every page with the longest names.
