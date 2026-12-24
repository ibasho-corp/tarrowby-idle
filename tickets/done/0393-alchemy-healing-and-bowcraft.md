---
id: "0393"
title: Alchemy, Healing and Bowcraft are one skill each
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0390"]
nick_input: none
completed: 2026-12-23
---

# 0393 — Alchemy, Healing and Bowcraft are one skill each

## Context

Seven skills on two pages did the work of three (`docs/design/skills.md` §5.1).

## Nick input

Decided (2026-12-23). Dyes and salves: "maybe just alchemy". First aid and
Healing: "combine to Healing". Bowyery and Fletching: "Combine them".

## Scope

**In:** Remedies with Dyes and salves are **Alchemy**, and the Apothecary's page has its
name; First aid is **Healing**, with eighteen callers from 1 to 90 on one tab, and
the medicine bag trains it alone; Bowyery with Fletching are **Bowcraft**, with the
tabs Bows, Arrows and Upgrade. Icons, bands, work clothes, docs and tests follow.
78 skills on 30 pages.

**Out (do not do):** new recipes.

## Acceptance criteria

- [x] Each ladder has no level twice after its start, and no long gap.
- [x] Nothing opens later than it did, but sore hands at Healing 2.
- [x] Bowcraft levels no faster than Bowyery did.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/cloth.rs`, `crates/game/tests/it/wood.rs`,
  `crates/game/tests/it/sheets.rs`.

## Completion notes

Bots, a week, 50 in Bowcraft: 2 days; Bowyery alone took 1 day 13 h, Fletching 1
day 15 h, Carpentry takes 1 day 18 h.
