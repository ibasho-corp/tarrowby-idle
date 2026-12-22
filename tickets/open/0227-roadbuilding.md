---
id: "0227"
title: Roadbuilding, a skill of our own
type: feature
milestone: M2 All skills
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0220", "0222"]
nick_input: decision
completed:
---

# 0227 — Roadbuilding, a skill of our own

## Context

Paving became this. Nick, 2026-12-22: "I kinda like paving, exorcism, and
preacching, well, what can we turn these 3 into instead", and "Go ahead" to
this: lay roads from home to the forest, the mine, the coast and so on, with
stone, gravel and sand that is dug up. Each finished stretch gives that place a
permanent bonus (faster gathering there, better goods at the trader), and a
small map fills in. The first of the three to be built.

The skill's id, name, sentence and hidden page are in the content since ticket
0222 (`content/tree/`). Design: [`skills.md`](../../docs/design/skills.md) §5.2;
order: [`ROADMAP.md`](../../docs/ROADMAP.md).

## Nick input

**Decision**, asked before building with the `ask-nick` skill, all at once. He
may say "defaults".

1. Which places get a road first? **Default:** five: the forest, the mine, the diggings, the water and the trader.
2. What does a finished stretch give? **Default:** 2% faster work at that place, five stretches to a road, so 10% when it is done; the trader's road gives 2% better prices a stretch.
3. Can a road be made better later? **Default:** yes, in three grades: sand, gravel, stone. Each grade adds the same bonus again.
4. Do roads wear out? **Default:** no. They are permanent.
5. What does it cost? **Default:** sand and gravel from Digging, rock shards from Mining: about an hour of digging for the first stretch.

## Scope

**In:**
- Rules: roads, their stretches and grades in the state; a command to lay a
  stretch as work; the bonuses through the game's one list of bonuses.
- The page: the map of home and its places, filling in as roads are laid, with
  what the next stretch needs and gives.
- The sand and gravel it needs, if digging doesn't give them yet.
- The GDD part named in the criteria, and `docs/design/skills.md` §5.2 with his
  answers.

**Out (do not do):**
- Moving about on the map, travel times, carts.
- Places that no page has yet.

## Implementation steps

1. The state and the command in `crates/rules` (a road is a place, a grade and a count of stretches).
2. The content kind: a row for each road.
3. The bonuses, shown in the work's breakdown and on the place's page.
4. The page and its painter; it shows from the first work it has.
5. The guide's text and a `play.ron` scenario.

Estimated size: about 2,000 changed lines (code, tests, docs, this file). If
the answers make it bigger, split it first: the rules and a plain page, then
the picture and more content.

## Acceptance criteria

- [ ] A stretch takes its materials and its time, trains Roadbuilding, and gives its bonus once.
- [ ] The page shows which places have a road and what the next stretch gives.
- [ ] The bonus shows on the page of the place it helps.
- [ ] GDD part 04 (the homestead) and part 01 (the skills) describe it.
- [ ] Away time plays the same as live time.
- [ ] A save from before the ticket loads.
- [ ] The pacing bots show no other skill slower than before.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: a stretch's cost and gain; the bonus counted once; no stretch past the last.
- Property: a road never gets shorter.
- Scenario: lay a stretch from the page and see the bonus.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*
