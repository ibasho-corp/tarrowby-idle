---
id: "0341"
title: Leather, tanning pits, armour and work clothes
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0340"]
nick_input: none
completed: 2026-12-23
---

# 0341 — Leather, tanning pits, armour and work clothes

## Context

Hides from fights had no use, and nothing made was worn.

## Nick input

None. Defaults: work clothes put themselves on, as tools do; pits fill
themselves again, with a switch.

## Scope

**In:** Leatherworking (32 recipes), tanning pits as a station whose rooms open
by level, four sets of leather armour, thirteen pieces of work clothes and packs,
Tailoring's Upgrade tab for both trades, a page body for work that goes on by
itself, what a worn thing does in words on its sheet and under its recipe.

**Out (do not do):** studded leather, dyed clothes, a wardrobe outside the bank.

## Acceptance criteria

- [x] For each work, of each place, the thing that helps most is worn, wears, and
  is kept up.
- [x] A pit is filled, works while away and is emptied by clicks.
- [x] Upgrading clothes and armour is no way to earn.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/cloth.rs`, `crates/game/tests/it/cloth.rs`,
  `crates/game/tests/upgrade.rs`.

## Completion notes

Pits and jars are rows of the trunk's stations (ADR-0015); nothing new waits in
the rules.
