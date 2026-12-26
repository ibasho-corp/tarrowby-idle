---
id: "0663"
title: What a tool's metal gives
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0663 — What a tool's metal gives

## Context

Weapons, armour and jewelry change with their metal. Tools are all of iron, and a tool of another metal would be
the same tool. Each metal is to be good at something.

## Nick input

None: the table is decided (`docs/design/smithing.md` §2).

## Scope

**In:** `tool:` on a material; its speed, chance, quality, second one and slower wear, for every kind of tool, at
all work: gathering, making, butchering, building, roads, harvests, upgrades, stations; `gear::helps`, for the screens.

**Out (do not do):** the tools themselves (0665), their pictures (0666), pages (0667, 0668).

## Acceptance criteria

- [x] Each effect is what the table says, in the plan, the forecast and the work.
- [x] Iron, and a thing that is no tool, give nothing.
- [x] An hour teaches the same with any metal.
- [x] A metal that asks for what no tool can give doesn't build.
- [x] Old saves play as before.
- [x] The GDD says it (`01-skills-and-quality.md`).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/metal_tools.rs`: each effect by exact numbers, and over many tries.

## Completion notes

A second one is the materials back where one single thing is made, a piece is built or a road is laid. A harvest had
no quality help from its tool at all: a metal's counts there now, a rare one's is ticket 0684.
