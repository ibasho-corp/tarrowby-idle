---
id: "0684"
title: A rare sickle or scythe betters the harvest
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0684 — A rare sickle or scythe betters the harvest

## Context

A rare tool adds 3, 6 or 10 to the quality of what comes of its work (`docs/design/quality.md` §2, §7). At a
harvest it doesn't: the farm's plan leaves it out. Found with ticket 0663, whose metals do count there.

## Nick input

None: the design says it already.

## Scope

**In:** `farm/jobs.rs`: a harvest and its forecast take `gear::more_ql` of the tool in hand in place of the metal's part alone.

**Out (do not do):** sowing, tending and the soil, which have no quality.

## Acceptance criteria

- [x] A harvest with a rare tool is 3 better, live and away, and the forecast says it.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/metal_tools.rs`: the same harvest with a plain and a rare scythe.
