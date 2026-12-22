---
id: "0602"
title: "Pacing bots: three personas and the balance report"
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0205", "0206", "0208", "0210"]
nick_input: none
completed: 2026-12-21
---

# 0602 — Pacing bots: three personas and the balance report

## Context

The rules half of 0601, split from it so the bots don't wait for the
screens: personas that play the slice for a week of game time, and a
report of when things happen, against targets
([`docs/architecture.md`](../../docs/architecture.md) §14, *Bots and
pacing*; the beats in [`docs/design/progression.md`](../../docs/design/progression.md)
§7 and the pace in [`docs/design/skills.md`](../../docs/design/skills.md)).
The engine's playtests give no quantiles yet (§15), so the example
computes them.

## Nick input

None.

## Scope

**In:**
- `crates/rules/src/bots.rs`: personas `Focused(skill)`, `Chain`,
  `Casual`; the marks, time shares and dull stretches of a play.
- `crates/game/examples/balance.rs`: many seeds, p10/p50/p90, the
  comparison with `balance/targets.ron`.

**Out (do not do):**
- Any tuning number or content file (0603 holds the proposals).
- `play.ron`, the bench, the CI smoke job, `slice.md` (0601).
- `Improver` and `Fighter` personas, autobalance (T50).

## Implementation steps

1. `bots.rs`: a planner that takes one step at a time towards an action
   (its skill, its tool, its inputs), and a persona's day.
2. `balance.rs` and `balance/targets.ron`.

Estimated size: about 1,500 changed lines.

## Acceptance criteria

- [x] `cargo run --release -p wurmvor-idle --example balance` prints p10/p50/p90 of each persona's marks in the first 10 minutes, hour, day and week.
- [x] The same seed gives the same report, whatever the threads.
- [x] The longest stretch with nothing new is named for each window.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: a replay gives an equal report; every step is counted; away time
  past the cap moves only the wall clock; the dullest stretch; quantiles.

## Completion notes

Three kinds of player, 20 seeds each, 7 days, on the public files:

- **Focused**, one per trained skill: 4 h then 2 h a day at the screen.
- **Chain**: 2 h then 1 h a day, each finished good in turn from raw
  materials.
- **Casual**: four half-hour visits a day, whatever is new first, then a
  bit of everything, fights included.

Deviations from 0601's plan: a bot looks up every 30 seconds and picks a
job of at most 10 minutes (0601 said a decision every 10 minutes, too
coarse for the first ten); the casual's 2 h are four visits. Away time is
played as `Advance`s up to the cap (away equals live, ADR-0004), so marks
in it have exact times. `--over <folder>` lays files over the game's to
try a number without changing it.

What the bots found (filed, nothing changed here):

- **Every player runs dry by the second day** (0211): a tool head doesn't
  stack, and an action's input is only looked for among stacks, so no
  hatchet, pickaxe, hammer or carving knife can be assembled. The
  starting hatchet breaks after about 8 hours of felling, the pickaxe
  after about 9 of mining, and nothing replaces them.
- **With that fixed, a focused gatherer still locks** (0603): with no
  hatchet there is no fuel, with no pickaxe no ore, and the trader sells
  neither.
- The slow first hour and the empty week are in 0603, with proposals and
  what each measured.

How far to trust it: a bot reads no text and never forgets the game, and
it plans about as a careful player does; read the numbers as a pace, to
within a factor, not as minutes. The gathering personas barely differ
between seeds, so their p10 and p90 say nothing about players.

`balance/targets.ron`'s `dull` limits (3 min, 10 min, 45 min, 3 h) and
the "half to twice" bands round the pace table are the agent's stand-ins.

GDD: no system change.

### For the next playtest

Nothing for the playtest: tools only, no player sees them.
