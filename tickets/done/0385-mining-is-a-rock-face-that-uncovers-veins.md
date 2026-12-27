---
id: "0385"
title: "Mining is a rock face that uncovers veins"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: decided 2026-12-23
completed: 2026-12-23
---

# 0385 — Mining is a rock face that uncovers veins

## Context

Mining offered every ore as a card to click. It is now work at one rock face, which gives stone and may uncover a vein. The design is in `docs/design/progression.md` §8.

## Acceptance criteria

- [x] The Veins tab is the rock face: its chance, what is left of a vein, the switch and every ore.
- [x] The first vein is iron, at 10% and rising, and no newcomer waits over two minutes in 400 worlds.
- [x] A vein found is mined at once and the rock goes on, or waits when the switch is off.
- [x] Live and away give the same world, and the away report lists veins and ore.
- [x] An hour brings 78% to 125% of the ore it did, at levels 1, 10, 30 and 60.
- [x] A save that was mining ore goes on at the rock and keeps its ore and familiarity.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- crates/rules/tests/veins.rs, crates/game/tests/it/veins.rs, crates/game/tests/it/opening.rs

## Completion notes

- Ore actions keep their ids. Work whose vein is empty goes on at the rock; short of a set count, it says so first.
- With no room for one ore, an easier vein is mined; a new ore may turn up while a vein is mined.
- An errand begun during another (a dish cooked while a found vein is mined) goes back to that one, then to what waited for it. Work ends only when nothing can go on, and says why (demo 15 left a player idle).
- Changed by ticket 0670: only the rock face uncovers veins now. Mining one no longer turns up a new ore, nor raises the chance of the next find.
