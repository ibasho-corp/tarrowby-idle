---
id: "0720"
title: "A creature says how much it resists your weapon"
type: polish
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0720 — A creature says how much it resists your weapon

## Context

A creature's facts said "Weak to crush" or "Resists slash": not how much, nor
whether the weapon in hand is one of them. The same kind of damage had one name on a
creature and another on gear.

## Nick input

None.

## Scope

**In:**
- A creature's facts say how much more or less it takes of cuts, blunt hits and
  stabs, on the Combat page (camps too) and the Great beasts tab.
- Under the kind of the weapon in hand, a marked line says what that weapon does.
- One set of names for the kinds of damage: `gear.kind.*`.

**Out (do not do):**
- Any number or rule of a fight.
- A link to a better weapon: the column has no room for it.

## Acceptance criteria

- [x] The shares shown are the data's, and the line follows the weapon
  (`crates/game/tests/damage_kinds.rs`).
- [x] Each kind has one name (the same file).
