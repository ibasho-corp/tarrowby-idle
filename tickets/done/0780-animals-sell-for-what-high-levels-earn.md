---
id: "0780"
title: "Animals sell for what high levels earn"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0780 — Animals sell for what high levels earn

## Context

Animal prices were set against an older estimate of what an hour of work earns. Measured, a perfect ranch added 36%
of the best craft's pay at level 50, but 19% at 70 and 5% at 90.

## Nick input

**Decision:** a perfect ranch, beside other work, adds about a third of the best craft's pay at 70 and at 90, and at 50
it stays as it is (2026-12-31).

## Scope

**In:**
- Ranching multiplies the sale of a well-bred animal: by 1 up to level 50, 6.9 at 90 (`bred` in `tuning/ranch.ron`).
- The sale says how much Ranching adds.
- `docs/design/ranch.md` §5 and `docs/design/economy.md` §2.

**Out (do not do):**
- The prices of milk, eggs, wool and the rest, which are small beside the animals.
- What an animal costs to buy.

## Acceptance criteria

- [x] The best ranch of plain coats brings 30% to 37% of the best craft at every fifth level from 50 to 100.
- [x] What it brings never falls as the level rises.
- [x] Buying an animal to sell it again never gains, at any level or coat.
- [x] Well-bred animals keep their prices' ratios to each other.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/game/tests/coats.rs`: the shares, the bands of each kind, and no gain from buying.
- `crates/rules/tests/coats.rs`: Ranching raises the price of a well-bred animal alone.
- `crates/game/tests/it/coats.rs`: the sale says what Ranching adds.

## Completion notes

- The figures of 26% and 18% came from the documents' estimate of a job; the rules gave 19% and 5%.
- Animals with the numbers of bought ones gain nothing from the level. Otherwise a goat bought for a few
  copper would sell at a gain at high levels.
- With the rarest coat a perfect ranch brings about twice as much, as before: some 63% of the best craft at 70 and 90.
- Ranching stays on the list of `balance/targets.ron`: the check there counts its hay alone, never its animals.
