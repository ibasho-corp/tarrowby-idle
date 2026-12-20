---
id: "0205"
title: The action engine and Plan
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: xhigh
status: done
blocked_by: ["0204"]
nick_input: none
completed: 2026-12-19
---

# 0205 — The action engine and Plan

## Context

Every skill trains through one engine: an attempt's chance comes from
effective skill against difficulty, skill rises most near a 50% chance,
outputs have a quality, tools wear, and the UI's numbers come from the
same `Plan` the rules roll
([`docs/architecture.md`](../../docs/architecture.md) §9 in full, §10.1;
[`docs/design/skills.md`](../../docs/design/skills.md),
[`docs/design/quality.md`](../../docs/design/quality.md)). Formulas follow
the source MMO's facts as researched (ADR-0002), with our own numbers in
tuning curves.

## Nick input

None. The novice-curve question (0009, D08) defaults to off; it would be
a tuning curve only.

## Scope

**In** (build plan T07): §9 in full: effective skill, chance, gain
(parent, characteristics, tool skill, cap), QL out (gather, make), tool
pick, wear, break, time, familiarity, stamina cost and rest at 0, the
12-step completion order, `Sim::plan` and `Plan`; `gear.rs` tool part;
formula goldens on `fixtures::tiny()`; properties: monotonic,
conservation.

**Out (do not do):**
- Improve and repair (T19), `Mods` sources (T18; `Mods::of` stays
  empty), rarity sparks (T40; the step is a no-op), food and auto-eat
  (T25), queue (T42), gear slots (T24).

Files touched: `crates/rules/src/work/**`, `crates/rules/src/gear.rs`,
`crates/rules/tests/props/{monotonic,conservation}.rs`,
`crates/rules/tests/formulas.rs`.

## Implementation steps

1. `work/plan.rs`: `Plan` and `Take` of §9.1; `Sim::plan(action,
   target)` (pure): tool pick, takes, `missing` refusals, chance, steps,
   QL range, gain and gain per hour, made per hour, stars.
2. `work/check.rs`: effective skill and margin of §9.3 (skill, parent /
   `parent_divisor`, tool skill / `tool_skill_divisor`, `tool_bonus` of
   effective tool QL, `char_bonus`, `fam_bonus`, `Mods` value); chance
   from `tuning.success`, clamped [1%, 99%] unless `never_fails`.
3. `work/gain.rs`: gain of §9.3 as one `apply_mults` product with one
   floor, capped at `gain_cap`; the parent, characteristic and tool-skill
   shares from `gain_pre_tool`; `Whole` events on crossing a whole point.
4. `work/quality.rs`: gather and make targets and the spread of §9.4.
5. `work/tools.rs` and `gear.rs` (tool part): best owned instance of the
   kind (highest effective QL, then lowest `InstanceId`); `Required`
   refuses, `Helps` runs slower; wear and break (§9.5); time with
   `speed`, `tool_speed`, `fam_speed`, clamped to `min_time`.
6. `work/familiarity.rs`: +1 per completion; level and rewards from the
   `fam_*` curves (§9.7).
7. `work/mod.rs`: `complete` in the fixed 12-step order of §9.2 with
   `Draws<6>` from `rng.work`; stamina and hunger costs, rest at 0
   stamina (`Activity::Resting`), synchronous thresholds.
8. `content/fixtures.rs`: append what the goldens need (one line per
   addition).

Estimated size: about 1,700 changed lines.

## Acceptance criteria

- [x] A card's chance, time and QL range (from `Plan`) equal what the completion rolls with.
- [x] Gain peaks near a 50% chance, falls with skill (headroom), never passes `gain_cap` per attempt; parents gain no tool bonus.
- [x] A completion draws exactly 6 values whether used or not.
- [x] A tool breaks at `Ql::MAX` damage and the work stops unless another of the kind is owned.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (the GDD's skills part already describes this; edit it if the formulas differ).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit / goldens (`tests/formulas.rs`): each formula of §9 as a worked example on `fixtures::tiny()`; tool pick order.
- Property: `props/monotonic.rs` (more skill or tool QL never lowers chance, QL target or speed); `props/conservation.rs` (start + produced = end + consumed, per item).

## Completion notes

**What was done**

- `work/plan.rs`: `Plan` (every §9.1 field) and `Take`; `Sim::plan(action,
  target)`, pure: tool pick, input takes on a copy of the bank (pins
  honoured), `missing` in the order a start refuses (`NoTarget`, `Locked`,
  `NoStation`, `NoTool`, each `NoInputs`, `BankFull`), effective skill,
  margin, chance, steps, target quality and spread, the quality range,
  gain and failure gain, gain per hour, outputs per hour (x1000), pips.
- `work/check.rs`: `Parts` of the effective skill (skill, parent /
  `parent_divisor`, tool skill / `tool_skill_divisor`, `tool_bonus` of the
  tool's effective QL, `char_bonus` of the skill's first (primary)
  characteristic, `fam_bonus`), `eff` and `pre_tool`; `chance` from
  `success`, clamped to [1%, 99%] unless `never_fails`.
- `work/gain.rs`: `per_attempt` as one `apply_mults` product with one
  floor, capped at `gain_cap`; `stars`; `award` gives the skill its gain
  and the parent, characteristics (x `char_headroom`) and tool skill
  their shares of the pre-tool gain, with `Gained`, `CharGained` and
  `Whole` (crossing a whole point).
- `work/quality.rs`: gather and make targets, the spread with the
  familiarity floor, `range` and `roll` (one floor, clamped to [1, 100]).
- `work/tools.rs`: attempt steps (`speed`, `tool_speed`, `fam_speed`, one
  floor, at least `min_time` and 1), wear by `wear_by_ql`, `wear_out`
  (`Damaged`, then `Broke` and removal at 100 damage).
- `work/familiarity.rs`: completions, level by `fam_level`, bonus, speed
  and floor; +1 per completion.
- `work/mod.rs`: `startable` and `start` read the plan; `complete` in the
  twelve steps of §9.2 with `Draws<6>` (`success`, `ql`, `rarity`,
  `fail_kind`, `output`, `count`); the next attempt from a fresh plan,
  `Stopped { ToolBroke }` when a broken tool leaves none of its kind, and
  a rest (`Activity::Resting`) when stamina reaches 0 (also when starting
  with none); a rest ends with stamina full.
- `gear.rs` (tool part): `effective_ql` (QL x `damage_penalty`) and
  `best_tool` (highest effective QL, then lowest `InstanceId`, broken
  ones never). `Bank::best_tool`, 0204's stand-in, is gone.
- `body.rs`: `Body { stamina, hunger }` (a new character full and fed)
  and `BodyTuning { rest }` (a full rest's length, default 4 min, content
  writes `Body((rest: "4m"))`).
- Tests: `tests/formulas.rs` (worked examples of felling birch and sawing
  planks, every number checked by hand; the parent's and
  characteristics' shares; parents and tool skills take no tool bonus;
  gain peak, headroom, failure share, cap and linearity; pips; chance
  clamp and `never_fails`; tool pick order; a `Helps` tool; time and
  wear curves; breaking with and without a second tool; familiarity;
  quality rolls; exactly six draws, none on a stop; the card equals the
  roll over 40 attempts; stamina and rest), `props/monotonic.rs`,
  `props/conservation.rs`, a stamina/hunger bound in `props/bounds.rs`;
  `tests/world.rs` checks completions against the plan instead of the
  stand-in's fixed numbers.

**Deviations**

- `Plan` holds more than §9.1 lists: `parts`, `tool_ql`, `tool_skill`,
  `familiarity`, `target`, `spread` and `pre_tool` (success, failure),
  so the completion rolls exactly what the card shows and a tooltip can
  list the parts.
- The pre-tool gain (the basis of the parent's, characteristics' and
  tool skill's shares) is the same product at the chance the attempt has
  without the tool's two parts (tool skill and tool QL), at the
  attempt's own length; there are no gear `Mods` yet (T18).
- Make's "tool term" is the tool's `tool_bonus` read as quality (design
  `quality.md` §3's "tool bonus"); no new tuning curve.
- Kinds: `Make` uses the make target; every other kind the gather target
  (source cap, else `ql_from_skill`).
- Outputs share the completion's draws: `d[4]` against each output's
  chance, `d[5]` for its count, one rolled quality for all.
- Extra loot (`extra`), effects, rarity (`d[2]`), improve failures
  (`d[3]`), the low-stamina gain penalty, regeneration and auto-eat are
  left to their tickets (T15, T40, T19, T25); `Mods` stays empty (T18).
- Stamina and hunger live in `body.rs` (owned by T15/T25): the engine
  pays them, so their two fields and the rest's length land here. With no
  regeneration yet, a rest is a fixed full-rest time.
- A requirement, station or target lost while working stops with
  `StopReason::Rule("stopped.requirement_lost")` (its text comes with the
  UI).
- GDD: the private repository at this pin has no `docs/gdd/`; the
  formulas follow `docs/design/skills.md`, `actions-and-time.md` and
  `quality.md`, so no design text changes.
- Size: about 1,090 production lines against an estimate of ~700 (ratio
  ~1.5, no friction finding).

**Engine gaps** (`engine-notes.md`)

- None.
