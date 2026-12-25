---
id: "0356"
title: A tamed beast beside you
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0355"]
nick_input: none
completed: 2026-12-23
---

# 0356 — A tamed beast beside you

## Context

Taming needed a use: a beast that goes along to fights, and a horse that makes work
faster.

## Nick input

None. The defaults and the open questions are in `docs/design/ranch.md` §9.

## Scope

**In:** trust for seven beasts and three wild herd animals, the den, one beast beside the
character in every fight with a bond that grows, the beast on the combat page and in the
combat log, one horse in harness.

**Out (do not do):** a beast's help outside fights, bait.

## Acceptance criteria

- [x] A beast adds 12% to 30% of what the character deals at its level, at most 40% with
  a full bond.
- [x] Its kill counts and drops once, also while arrows fly.
- [x] With no room for it a tamed animal waits, and the card says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/ranch.rs`, `crates/game/tests/it/combat.rs`.

## Completion notes

The combat page's picture of the character opens the Gear page again: its click was
answered by the fighting styles first.
