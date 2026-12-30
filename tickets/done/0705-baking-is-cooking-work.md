---
id: "0705"
title: Baking is Cooking work, on its own tab
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0705 — Baking is Cooking work, on its own tab

## Context

Baking was the one kitchen tab with a skill of its own (tickets 0676 and 0677).

## Nick input

Decided (2026-12-25): Baking becomes part of Cooking and keeps its own tab.

## Scope

**In:** the skill goes. Its 189 recipes use and train Cooking, on the Baking tab, at the
levels they had. The oven still takes the bakes and nothing else. An old save keeps the
higher level and everything done and found.

**Out (do not do):** new recipes; new prices; hot food in the oven.

## Acceptance criteria

- [x] Everything a player could make is still open to them, whichever of the two was higher.
- [x] An old save keeps the higher level once, the hours, familiarity and collection of both,
      the tools picked, and the pet of Baking. The lower count of lessons is paid back once.
- [x] A bake under way, waiting or away goes on.
- [x] Training Cooking alone takes about as long as before.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/ladders.rs`, `crates/game/tests/it/news.rs`, `crates/rules/tests/fires.rs`.

## Completion notes

No recipe opens at another level, and none before what goes in it. From the first load on, all
that either skill had opened is open.

A piece from the Baking tab teaches seven tenths of what it did (a base gain of 0.035, from
0.05), as the drinks do. The median of eleven test players who train Cooking alone, in hours
since the start, away time included:

| | 30 | 50 | 70 | 80 | 90 |
|---|---|---|---|---|---|
| Before | 60 | 288 | 469 | 628 | 936 |
| Now | 50 | 291 | 481 | 638 | 925 |
| With the gain left as it was | 48 | 252 | 439 | 580 | 984 |
| Left as it was, nothing but bakes | 49 | 173 | 312 | 408 | not in 42 days |
| Now, nothing but bakes | 72 | 200 | 362 | 487 | not in 42 days |
| Nothing but the other four tabs | 50 | 276 | 458 | 614 | 913 |

Before, one who trained Baking alone had it at 50, 70 and 80 after 230, 385 and 543 hours. So a
baker is a little quicker than they were. Bakes alone are still quicker to 80 than the other tabs
alone, and slower after that.

The oven served a skill, and would have taken hot food and drinks too. A station can name the
one tab it serves now (`serves_tab`).

An old save keeps the higher level, the hours of both and every count of what was done. A pan
picked for Baking alone is Cooking's now; where both had one, Cooking's own stays. The pet of
Baking stays with who has it, helps Cooking until Cooking's own comes, and comes to nobody new.
Lessons in the skill with fewer are paid back in coins, once. A baker trained Resolve and
Finesse; bakes train Quickness and Reason now, as all of Cooking does, and nothing gained is
lost. The Cooking elixir helps bakes too.
