---
id: "0633"
title: Breeding is good money, about a second job
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0630"]
nick_input: none
completed: 2026-12-24
---

# 0633 — Breeding is good money, about a second job

## Context

What a perfect ranch earned was never measured. With the old shares of the price, 20%, 13% and 7%, most
kinds earned two to four times what work of the same level does, and rare coats doubled it.

## Nick input

Decided: breeding is good money on top of other work, about a second job for a perfect ranch and
about twice that with the rarest coats (`docs/design/ranch.md` §5).

## Scope

**In:** each kind's own share of its price; a test that holds what every kind earns between a lowest and
a highest; the full price for every animal, however many were sold.

**Out (do not do):** the coats' prices, what a bought animal costs, what animals give.

## Acceptance criteria

- [x] A perfect ranch of any kind with plain coats earns 0.8 to 1.1 times a full-time job of the same level; hens, the first kind, 0.59.
- [x] With the rarest coat it earns 1.5 to 2.1 times a job; hens 1.12.
- [x] Every animal sells for its full price, however many were sold.
- [x] What is bought never sells at a gain, on average and with the rarest coat.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/coats.rs`: ten sold at once bring the same each; a save that notes sales loads.
- `crates/game/tests/coats.rs`: both bands for every kind, by the numbers and played for two weeks.

## Completion notes

The table is in `docs/design/ranch.md` §5. Hens and goats keep their 20%; sheep went from 20% to
10%, cows to 6.8%, bison to 6.2%, horses to 5.2%, geese from 13% to 5.6% and pigs from 7% to 2.4%.
Goats, geese, sheep, hens and pigs earn the most when the young are sold as they are born, cows,
horses and bison once they are grown. Played, a ranch brings up to a tenth less than its numbers say.

A first version lowered a kind's price with each animal sold. It was taken out before any demo had
it. A save that still notes such sales loads, and the note is left out.
