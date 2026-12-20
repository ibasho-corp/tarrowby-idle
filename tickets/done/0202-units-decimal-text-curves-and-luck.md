---
id: "0202"
title: Units, decimal text, curves and luck
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0201"]
nick_input: none
completed: 2026-12-19
---

# 0202 — Units, decimal text, curves and luck

## Context

Every number in the rules is a decimal fixed-point integer, content
writes decimals as text, and luck is a fixed count of raw draws per event
([ADR-0005](../../docs/adr/0005-decimal-fixed-point-units-and-numbers-as-text.md);
[`docs/architecture.md`](../../docs/architecture.md) §5 and §8 in full).
Every later rules ticket builds on these types, and the frozen draws are
part of the save version.

## Nick input

None.

## Scope

**In** (build plan T02): §5 and §8 in full: newtypes, `mul_div`,
`apply_mults`, `Scaled`, `Dec<T>`/`SDec<T>` serde refusing RON floats,
`parse_scaled/duration/chance/coins/weight`, `Curve<X, Y>`, `Rngs`,
`Draws<N>`, `ppb_hit`, `span`, `pick_weighted`; unit tests; frozen-draw
goldens.

**Out (do not do):**
- Using the units in content kinds (0203) or formulas (0205).
- `mix64` knacks (T41).

Files touched: `crates/rules/src/{units/**,luck.rs}`, `crates/rules/tests/luck.rs`.

## Implementation steps

1. `units/mod.rs`: the `scaled!` macro and `Pts` (1e-6, 0..=100),
   `Ql` (1e-4, `MIN_MADE`, `MAX`), `Power`, `Chance` (ppb), `Mult`
   (1e-4, `apply`, `then`), `Steps` (60/s, `secs`, `plus`, `clamp_u32`),
   `Grams`, `Coins` with the methods of §5; `mul_div` through `u128`
   (saturating, `d == 0` gives 0); `apply_mults` with one floor at the end.
2. `units/dec.rs`: `Scaled` for each unit; `Dec<T>` whose `Deserialize`
   accepts `u64`/`i64` (whole units) and `str`, never `f64` (error text:
   write decimals as text: "23.5"); `SDec<T>`; `DecError`;
   `parse_scaled` ("62%" = 0.62, more digits than the scale is an error,
   no rounding), `parse_duration` (steps rounded up, "0s" refused; units
   ms/s/m/h/d), `parse_chance` ("62%", "0.5", "1/1000"), `parse_coins`
   ("1s 20c 5i", "120"; 100 iron = 1 copper, 100 copper = 1 silver, 100
   silver = 1 gold), `parse_weight` ("18kg", "500g").
3. `units/curve.rs`: `Curve<X, Y>` deserialized from `[("x", "y"), ...]`
   at X's and Y's scales; x strictly ascending (else an error);
   `at_raw` linear between points with one floor in `i128`, flat beyond
   the ends; `at` clamps to `0..=Y::MAX_RAW`; `is_monotonic`.
4. `luck.rs`: `Rngs { work, rarity, loot, combat, world }` from
   `SimRng::stream(seed, "<name>")`; `Draws<N>`, `draws`; `ppb_hit`
   (`(u64::from(x) * 1e9) >> 32 < p`), `span` and `pick_weighted`
   (multiply-shift); document the fixed counts (work 6, swing 4, loot 2
   per roll, spark 1, spawn 2).
5. `tests/luck.rs`: the first 200 outputs of `ppb_hit`, `span`,
   `pick_weighted` on 3 seeds frozen as constants (the spark-gap golden
   is added by T40).

Estimated size: about 1,100 changed lines.

## Acceptance criteria

- [ ] No `f32`/`f64` anywhere in the rules (the fence passes).
- [ ] A RON float in a `Dec` field fails with a message naming "write decimals as text".
- [ ] `"1.2345678"` at 6 digits, `"1e3"`, `"0s"` and a negative where none is allowed are refused.
- [ ] Curves are linear between points and flat beyond them; out-of-order points are refused.
- [ ] Frozen-draw goldens pass on 3 seeds.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `mul_div`/`apply_mults` edges (0, saturation, `d == 0`); every `parse_*` round trip and refusal; `Curve::at` on every segment and both ends.
- Property: `parse_scaled(format(x)) == x` for every raw value at each scale; `ppb_hit` hit rate within bounds for fixed `p`.
- Frozen draws: `tests/luck.rs`.

## Completion notes

**What was done**

- `units/mod.rs`: the `scaled!` newtypes with their scales and methods
  (`Pts::points/whole/add_capped/diff`, `Ql::add_capped/sub_floor`,
  `MIN_MADE`, `MAX`, `Power::MAX`, `Chance::ONE`, `Mult::apply/then`,
  `Steps::secs/plus/clamp_u32`); `mul_div` (u128, saturating, `d == 0`
  gives 0) and `apply_mults` (one floor at the end).
- `units/dec.rs`: `Scaled` for every unit; `Dec<T>` reads text or a whole
  number, never a float; `SDec<T>`; `DecError`; `parse_scaled` (`"62%"`
  is 0.62, more places than the scale refused, never rounded),
  `parse_duration` (ms/s/m/h/d, rounded up to steps, `"0s"` and a bare
  number refused), `parse_chance` (`"62%"`, `"0.5"`, `"1/1000"`),
  `parse_coins` (`"1s 20c 5i"`, `"120"`), `parse_weight` (`"18kg"`,
  `"500g"`); `format_scaled`, the inverse of `parse_scaled`, and
  `parse_signed`.
- `units/curve.rs`: `Curve<X, Y>` read from `[("x", "y"), ...]`, x
  strictly ascending (else refused, naming the point), linear between
  with one floor in `i128`, flat beyond the ends; `at` clamps to the
  unit; `is_monotonic` (never falls, or never rises).
- `luck.rs`: `Draws<N>`, `draws`, `ppb_hit`, `span`, `pick_weighted`
  (multiply-shift, one raw draw each), the fixed draw counts as constants
  and a table in the module's docs.
- Tests: unit tests on every function's edges and refusals; properties
  (text round trip at scales 0, 4, 6, 9 and for `Pts`, `Ql`, `Chance`;
  `ppb_hit`'s hit rate within 2% over 20,000 draws); `tests/luck.rs`
  freezes the first 200 outputs of `ppb_hit`, `span` and `pick_weighted`
  on seeds 0, 1 and `0x5EED_CAFE`, a sum of wide spans, and the first draw
  of each of the five streams (so a renamed stream fails too).

**Deviations**

- A RON float is refused without the rules naming a float type (the
  fence bans `f64`, even in a `visit_f64` that only refuses): serde's own
  "invalid type: floating point" error says what was expected, and that
  text carries `write decimals as text: "23.5"`, with RON's line and
  column. `DecError::Float` stays for callers that refuse floats
  themselves.
- `Scaled` gained two provided methods, `parse_text` (time, weight, money
  and chance read their own forms) and `from_whole` (a bare number is
  whole units; a duration refuses it: it must name its unit).
- `Dec<T>` only reads (content is read-only); saves keep raw integers.
- Curve points are limited to ±2^62 raw (`Curve::LIMIT`, refused past
  it), so the `i128` interpolation can never overflow.
- `pick_weighted` resolves totals up to 2^32 exactly from one 32-bit
  draw; past that the last few units can't be picked (documented and
  tested). `span` accepts its ends in either order.
- `"0.0001ms"` is one step (rounded up); only a zero duration is refused.

**Engine gaps**

- Decimal text in data (research proposal P6): `units::dec` is the
  game-side workaround the architecture names (§15). Not filed (engine
  proposals wait for Nick's OK).
