# ADR-0005: Decimal fixed-point units; content writes numbers as text

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0202, 0203

## Context

Skills show six decimals (`43.271654`) and qualities two; the rules are
float-free for determinism across native and the web; designers edit
numbers in RON, where a float would silently round. The engine has no
decimal text type for data yet (proposal P6).
([`docs/architecture.md`](../architecture.md) §5, §8, §9.)

## Decision

1. Skills are `Pts` (millionths), quality and meters `Ql`
   (ten-thousandths), probabilities `Chance` (parts per billion),
   multipliers `Mult` (ten-thousandths), time `Steps`, weight `Grams`,
   money `Coins`; every product goes through `mul_div` / `apply_mults`
   with one floor.
2. Content writes decimals, percents, durations, weights and coins as
   text (`"23.5"`, `"62%"`, `"6s"`, `"1s 20c"`); a RON float is a load
   error; every formula is a product of named `Curve`s in `tuning/*.ron`.
3. Luck is five `SimRng` streams in the state; each event kind draws a
   fixed count of raw `next_u32`s compared in parts per billion, frozen
   by golden tests.

## Consequences

- Exact, platform-independent results; the UI formats the same integers
  the rules hold.
- Content is slightly more verbose (quoted numbers); the error message
  says how to write a decimal.
- Adding a roll to an event uses a spare draw slot, so existing saves'
  luck does not shift.

## Alternatives considered

- **Floats with rounding** — non-deterministic across targets, banned by
  the fence.
- **Integer XP like Melvor or RuneScape** — loses the source MMO's
  decimal skill feel.
