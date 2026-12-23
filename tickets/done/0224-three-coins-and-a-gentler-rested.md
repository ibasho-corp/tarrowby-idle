---
id: "0224"
title: Three coins and a gentler Rested
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0223"]
nick_input: none
completed: 2026-12-22
---

# 0224 — Three coins and a gentler Rested

## Context

Nick, 2026-12-22, said "yes" to two proposals that make the game more its own:
"drop the iron coin and use just copper, silver and gold ... Prices stay the
same, only the names shift up one", and "+50% skill gain for up to 8 hours,
instead of double for up to 5."

## Nick input

None left: his answers are above.

## Scope

**In:**

- Copper, silver and gold, 100 to the next. Every price, public and private,
  changed in one pass that checked each is worth the same; a price left in
  iron (`5i`) no longer loads. The iron coin's picture is gone.
- Rested: ×1.5 instead of ×2, 8 hours at most instead of 5, a minute earned
  for 6 away past the cap instead of 10, and the worst bed earns half instead
  of three quarters.
- Fat still makes Rested drain a fifth slower.
- Ticket 0112 lists what comes before a store page.

**Out (do not do):** Talents (not asked yet).

## Acceptance criteria

- [x] No coin but copper, silver and gold is shown or read.
- [x] Every price is worth what it was, and the bots play the same game.
- [x] Rested gives half as much again, 8 hours at most.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `units/dec.rs`: iron is refused. `fmt.rs` and `skin/kit.rs`: the three
  coins. `tests/rested.rs`: the new numbers.

## Notes

- Saves hold money as a plain count and Rested as time: both load as they are.
- Eight full hours are worth four extra hours of gain; five at double were
  worth five.
- Bots, 10 tries of 7 days, before and after: the report is the same to the letter
  (so the prices are equal, and no bot ever had Rested).
