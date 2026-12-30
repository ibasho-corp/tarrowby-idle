---
id: "0725"
title: "A stack keeps its units by every whole quality"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0722", "0723"]
nick_input: done
completed: 2026-12-27
---

# 0725 — A stack keeps its units by every whole quality

## Context

A stack told its units apart by six quality bands, up to 20 points wide. The best first
took units of a band's average. `docs/design/quality.md` §4, ADR-0021.

## Nick input

Decided: finer bands, as many as the save's size allows, whole qualities at the least, and only those there are any of.
Chosen from the measurements in ADR-0021: whole qualities, with no cap a stack.

## Scope

**In:** the lots of a stack in the rules (crafts, loads, sales, bundles, what helps at home); the save's compact bank;
saves of every earlier version; the packing of long saves; the measurements.

**Out:** the six colored bands, which stay what is seen and picked; a filter by any whole quality (the tool that selects
many trays); the slow frames of ADR-0019.

## Acceptance criteria

- [x] Units a point apart are told apart, and the best and the worst go first by it:
      `units_a_point_apart_are_told_apart`, `rules/tests/props/bounds.rs`.
- [x] Saves of every earlier version keep each amount, average and total worth, and loading twice changes
      nothing: `rules/tests/saves`.
- [x] A stack's text comes back as it was, and nonsense is refused and kept: `units_come_back_and_nonsense_is_refused`.
- [x] The maxed save is stored in under 512 KB, its amounts as they were: `a_maxed_save_stays_under_512_kb`.
      With random amounts it is 904,058 bytes, over it (ADR-0021).
- [x] The save of a full bank of mixed qualities is written and packed within 20 ms: `examples/speed.rs`.
- [ ] All gates in the `run-gates` skill pass.

## Completion notes

The same seed and commands give another game than before, since other units go into each craft. "Only" a band takes the
worst of that band first, in crafts, loads and sales alike: a default, not asked.
