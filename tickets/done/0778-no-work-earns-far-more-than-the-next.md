---
id: "0778"
title: "No work earns far more than the next"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0778 — No work earns far more than the next

## Context

Measured from scratch, with the time to gather all it uses, the small crate earned 1.7 to 1.9 times the second
best work at levels 10 to 30. Fights from the deep caves on brought a tenth of the best work, and the trophy of a
great beast sold for minutes of it. Nothing checked any of this.

## Nick input

**Decision:** the best work at most 20% over the second, that at most 15% over the third, and the prices changed to
fit (2026-12-31).

## Scope

**In:**
- `--example worth -- spread` ranks the best action of each skill at seven levels, by the game's own rules.
- A test in `crates/game/tests/prices.rs` holds the limits in `balance/targets.ron`, sharing the code.
- The prices of the small crate, three drops, nine trophies and seven goods.
- `docs/design/economy.md` has the measured hours and the rule.

**Out (do not do):**
- The fair hour of `worth` and of the ranch, which lean on older and lower hours.
- Work of a high level for Prospecting, and a drop of their own for the crags.

## Acceptance criteria

- [x] No limit is passed at any of the levels, and what passes one is named with its level.
- [x] A great beast pays half to twice an hour of the best work of its level.
- [x] The best foe at 56 and 70 brings a third of the best work or more by plain drops, and at 95 nearly that.
- [x] The beginner's guide still ends with a bundle of crates, a few crates larger.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/game/tests/prices.rs`: the limits, over all levels and great beasts.

## Completion notes

- What a great beast pays is its prize and its loot together: the prize is coins, paid each time.
- The trophies stay below 420c because of the wishbone: it makes one a tier rarer, and by the test
  `a_wishbone_pays_less_than_a_weeks_work` that may not bring more than a week of work.
- What needs the loot of a great beast is no work of its own in the ranking, as nobody can do it all day. The same goes for
  the foes of places not open yet.
- Prospecting from 75 to 80 and Ranching from 60 are on the list of what may earn less. Of Ranching only the hay is
  counted, not the animals.
- A star sapphire and a cut one are worth finding: 42% and about 46% of the best work at 80.
- The guide's larger bundle of crates: by the bots, a new player has one after 92 minutes of play instead of 83. It is the
  guide's last goal, so nothing waits for it.
- The sky steel spear has a price of its own, no longer four times its metal's worth.
