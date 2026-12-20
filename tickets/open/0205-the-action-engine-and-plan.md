---
id: "0205"
title: The action engine and Plan
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: xhigh
status: todo
blocked_by: ["0204"]
nick_input: none
completed:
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

- [ ] A card's chance, time and QL range (from `Plan`) equal what the completion rolls with.
- [ ] Gain peaks near a 50% chance, falls with skill (headroom), never passes `gain_cap` per attempt; parents gain no tool bonus.
- [ ] A completion draws exactly 6 values whether used or not.
- [ ] A tool breaks at `Ql::MAX` damage and the work stops unless another of the kind is owned.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (the GDD's skills part already describes this; edit it if the formulas differ).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit / goldens (`tests/formulas.rs`): each formula of §9 as a worked example on `fixtures::tiny()`; tool pick order.
- Property: `props/monotonic.rs` (more skill or tool QL never lowers chance, QL target or speed); `props/conservation.rs` (start + produced = end + consumed, per item).

## Completion notes

*(Filled in by the session that completes the ticket.)*
