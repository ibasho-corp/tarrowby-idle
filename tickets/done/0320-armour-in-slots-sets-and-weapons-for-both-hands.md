---
id: "0320"
title: Armour in slots, sets, and weapons for both hands
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-23
---

# 0320 — Armour in slots, sets, and weapons for both hands

## Context

What the smiths make needs rules first: what a metal adds, what a full set gives, a weapon for both hands, what a type of weapon is good at, a ring on either hand. The slots and the armour sum came with 0309.

## Nick input

None. What was assumed is listed for him in `docs/design/smithing.md` §9.

## Scope

**In:**
- `equip`: `also` (a second slot), `weapon.mult` and `two_handed`, `armour.mult`, `slows` and `set`; `tuning/combat.ron` `sets`
- readers for `Crit`, `Through`, `Shield`, `Armour(kind)` and `Healing`
- a ring goes on the bare hand, else in place of the cheaper one
- the bots put better gear on, and open a trade that waits on another

**Out (do not do):**
- Cloth and leather sets (their pieces); worn armour on the portrait.

## Acceptance criteria

- [x] A full set takes what it says, five of six give no bonus, nothing passes 60%.
- [x] With a two-handed weapon the shield neither blocks nor wears, and is back after it.
- [x] A dressed fight is one world however it is split, live or away, and is saved whole (`crates/rules/tests/worn.rs`).
- [x] The GDD parts this changes are updated.
- [x] All gates in the `run-gates` skill pass.
