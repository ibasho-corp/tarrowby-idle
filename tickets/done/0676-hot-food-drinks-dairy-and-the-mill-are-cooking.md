---
id: "0676"
title: Hot food, drinks, dairy and the mill are Cooking work
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0676 — Hot food, drinks, dairy and the mill are Cooking work

## Context

Cooking had five skills under it, each with a ladder that began at 1, and no work of
its own.

## Nick input

Decided (2026-12-25): two skills, Cooking and Baking: "yea this can work sure".

## Scope

**In:** Hot food, Beverages, Dairy and Milling go; their 516 recipes use and train Cooking.
Every tab of the page keeps its name and place. An old save's Cooking is the best of the five
levels, with the hours of all; the pets of Beverages, Dairy and Milling stay (0674), and
Hot food's is Cooking's now. The Hot food elixir is a Cooking elixir.

**Out (do not do):** new recipes, spoiling, aging of drinks.

## Acceptance criteria

- [x] No recipe opens later than it did, and none before what goes in it.
- [x] Something new opens at every third level at the latest up to 95, at most twelve at
      once (`crates/game/tests/ladders.rs`).
- [x] An old save keeps the best level.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/ladders.rs`.

## Completion notes

The four ladders fit into each other as they were: together they open eleven recipes at
the most at one level, and every ingredient opens no later than its dishes. So
every recipe kept its level, difficulty, time and price. The mill and the drinks give less
skill than they did (a base gain of 0.025 and 0.035, from 0.05): they are cheap and quick,
and would have been the short way to every dish.

A test player that trains Cooking alone reaches 50 after 290 hours and 70 after 480. With Hot
food it was 340 hours, and 63 to 68 after three weeks (504 hours): more kinds of work feed
the one skill.

After a review: each tab says how many of its own dishes are left to find. It went by skill,
so Beverages, Dairy and the mill all said 451, the four tabs together. The two tests that went by
skill (`cookbook.rs`, `plots.rs`) go by tab, and by what can be had in the season.
