---
id: "0690"
title: "Bowls, jars, jugs and crucibles make work better: the rule"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0690 — Bowls, jars, jugs and crucibles make work better: the rule

## Context

Bowls, jars, jugs, crucibles, plates, teapots and vases are made and then only sold. The first four become wares:
work that can use one takes the best one held, makes better things with it and keeps it. Now and then one breaks. This
ticket builds the rule; 0691 gives it to the recipes. It builds on `docs/design/quality.md` and `docs/architecture.md` §9.

## Nick input

None.

## Scope

**In:**
- `ware` on an action (`Make` or `Burn`): an item that stacks and is neither an input nor an output of it.
- `crates/rules/src/work/ware.rs`: which one is used (the best plain, unlocked unit), the quality it adds (1.75 at 25,
  2.5 at 50, 4 at 100) and its chance to break at each try (3.5% at 25, 3% at 50, 2% at 100). The numbers are in the
  core tuning.
- The plan says which ware is used and counts its quality. A load picks one for each unit when it is done.
- `Event::WareBroke`, counted in the report of a time away; the in-use role of a ware.

**Out (do not do):**
- The recipes and the screens (0691); things at home (0692, 0693).

## Implementation steps

1. Content field and tuning, with the loader's refusals.
2. `work/ware.rs`, the plan, step 5 of a completion, loads.
3. The event, the report, the in-use role.
4. Tests, each seen failing once.

Estimated size: about 900 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] With no ware held nothing changes: the same plan, the same draws, the same world after the same commands.
- [x] No work stops, waits or is refused for want of a ware, or because of one.
- [x] Locked and rare wares are never used.
- [x] Live, away and split in parts give the same world.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or is left to 0694, which says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: best one first; locked and rare never taken; the last one breaks and work goes on; what the loader refuses; the
  share broken over 100,000 tries; a load of eight units with three wares.
- Property: a world without a ware is the same with the field and without it; live = away = split.
- A tool that brings a second thing or the materials back, and a ware, together give nothing for free.

## Completion notes

`rules/src/work/ware.rs` holds the rule. `Plan` carries the ware an attempt uses, so the screens and the rules read
the same one. `Content::wares` lists the items some action names. `WareBroke` says whether it was the last one that work
may use, and the away report counts them (`wares_broke`, saved by default as nothing).

One guard was added while testing. Better goods can need a stack of their own quality band. With a full bank that would
have stopped work, or kept a load waiting, only because a ware was held. So a ware isn't used where the better thing
finds no slot and the plain one does (`Room::bettered`, `ware::fits`).

Measured: 100,000 tries at quality 50 break between 2,800 and 3,200. No fixture save changed.
