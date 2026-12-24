---
id: "0232"
title: "Lucky moments: the rules"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0231"]
nick_input: none
completed: 2026-12-23
---

# 0232 — Lucky moments: the rules

## Context

`rarity.rs` was a stub; stacks, instances, saves, toasts and the bank's rims knew
the tiers already. Design: `docs/design/quality.md` §7.

## Nick input

None. The agent's defaults, his to change, are the questions at the end of
`docs/design/quality.md` §7.

## Scope

**In:** the wait and what shortens it; what a lucky job, find, upgrade or kill gives;
the tiers; `World.finds`; the events, the away report's list, the save, a cheat; nothing
takes a rare thing by itself.

**Out (do not do):** what tiers do (0233), using rare material (0234), screens (0414).

## Acceptance criteria

- [x] Over 1,000 seeds the mean wait is 6 h within 2%, and 4 h at Attunement 100.
- [x] No 12 hours of steady work pass without a moment.
- [x] A failed job gives nothing and the wait starts again.
- [x] Masterworks an hour agree for easy and hard work.
- [x] The same span live, away and split any way gives the same world.
- [x] A full bank still takes a find, and work goes on.
- [x] A save from before it loads, and a world that never worked hashes as before.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/rules/tests/rarity.rs`, `crates/rules/tests/saves/main.rs`,
`crates/game/tests/rarity.rs`.

## Completion notes

`rarity` in an action is true unless written. The first wait is drawn at the first
step of work, so only the three fixtures made by playing are new.
