---
id: "0698"
title: "Lessons: coins for more of one skill, from level 50"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0693"]
nick_input: none
completed: 2026-12-25
---

# 0698 — Lessons: coins for more of one skill, from level 50

## Context

Late in the game there is little left to buy (`docs/design/economy.md` §6). A lesson makes one skill gain 2% more for
good, ten at most, for a price that grows by 1.35 from 5 gold.

## Nick input

None.

## Scope

**In:**
- A tab of the Shop with a row for every skill that rises. Below level 50 a row has a padlock and says what it needs.
- The gain, wherever a skill rises, live and away, told as it is paid.
- Lessons in the save, by skill; joined skills lose nothing.

**Out (do not do):**
- A new page, new art, faster work, a tag on the skills' own pages.

## Implementation steps

1. `lessons.rs`: the offers, the share, the save. `gain::raise` pays, `fed.rs` names.
2. The tab, its mark and its texts.

Estimated size: about 800 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] Ten lessons bring a fifth more in every kind of work and in fights; what is told is what is paid.
- [x] One click never buys. Coins never go below zero.
- [x] A save without lessons loads and is written as before.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: prices, level, limit, small gains, joined skills. Game: the tab, its mark, every kind of work.
- Scenario (`play.ron`): the shop teaches a lesson.

## Completion notes

- **Exact in small gains.** A swing brings one or two millionths, and 2% of that rounds to nothing. `lessons::more` goes
  by the points there were, so nothing is lost, and nothing more is stored.
- **By skill, not by row.** The shop's rows are made from the skills, so a new skill has its row by itself. When two are
  joined the higher count stays and the price of the other is paid back in coins; a note says so.
- **A parent's share** of its child's gain counts the parent's lessons, not the child's.
- **A long price** leaves no room for words beside it on a card: they are left out, and a price that can't be paid is red.
- **The line of tabs** has four names now. Beside the road's tag the worth of a silver is left out when both don't fit.
- **The word "lesson"** is kept out of all texts by a test (`it/names.rs`). The tab's name is the one exception.
- **The hours** are in `docs/design/economy.md` §6. The pacing bots buy no lessons.
- **The news of the version**, for whoever writes it: "The Shop has lessons: from level 50, coins make a skill gain 2%
  more for good, up to 20%."
