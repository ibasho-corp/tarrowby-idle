---
id: "0386"
title: "Eleven more veins, and gems"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0385"]
nick_input: decided 2026-12-23
completed: 2026-12-23
---

# 0386 — Eleven more veins, and gems

## Context

Mining stopped at copper. Stone, coal and the metals up to the star metals each get a level, a time and a vein. The design is in `docs/design/progression.md` §8.

## Acceptance criteria

- [x] Sandstone, zinc, lead, pit coal, slate, silver, marble, gold, skyiron, dawnsilver and hollowgold are mined from Mining 12 to 90.
- [x] Veins now and then give a gem of their own.
- [x] Mining reaches 10, 20, 30, 50 and 70 inside its targets.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- crates/game/tests/it (every item has a picture, a name and a use of its own)

## Completion notes

- Smelting the new ores and cutting the stones belong to other tickets; until then they sell.
