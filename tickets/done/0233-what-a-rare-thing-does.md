---
id: "0233"
title: "What a rare thing does and sells for"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0232"]
nick_input: none
completed: 2026-12-23
---

# 0233 — What a rare thing does and sells for

## Context

0232 makes rare things; this gives each tier its gift by the kind of thing.

## Nick input

None. The agent's defaults, his to change, are the questions at the end of
`docs/design/quality.md` §7.

## Scope

**In:** one table in `tuning/rarity.ron`; tools, weapons, shields, armour, beds, meals;
prices by tier; the best tool picked with its tier; its line in an item's panel; a question
before eating over a rare meal; the rim wherever a thing in use is shown.

**Out (do not do):** permanent Talents.

## Acceptance criteria

- [x] Each cell of the table has a test.
- [x] A Fabled tool saves time at the shortest time too.
- [x] Selling what luck brings adds at most a tenth to any work's coins.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/rules/tests/rarity_gives.rs`, `crates/game/tests/rarity.rs`.

## Completion notes

Armour's share is in `gear::armour`, before its limit. An item slow to make can name
its own `rare_sells`; none needs it yet.
