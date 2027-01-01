---
id: "0772"
title: "Treating a patient always pays"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0772 — Treating a patient always pays

## Context

Patients pay in small things to sell (ticket 0770). As with any work on goods,
what comes out has to be worth more than what went in, for each cure used.

## Nick input

**Decision:** healing raises the value of what it uses. It may earn more than
other work of its level, but not by far (2026-12-31).

## Scope

**In:**
- What a patient gives is as good as the cure, whatever the healer's skill. An
  action says so with `ql_by: Inputs`; all eighteen do.
- A test over all patients: at the level they come, 15 later and at 99, with cures
  from quality 5 to 100, what they give sells for at least 1.3 times what an
  attempt uses.
- A test that an hour of each, with the making of the cures, is within the band of
  made goods of the `worth` example, and no less than an hour of an earlier one.

**Out (do not do):**
- The amounts: no patient needs more or less.
- A rule for how far apart the best kinds of work may be.

## Acceptance criteria

- [x] Both tests pass; the sale is by the bundle, for the cures as for the pay.
- [x] The sheet of a patient doesn't name the skill as a limit to the quality.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/game/tests/cloth.rs`: the two tests over all patients.
- `crates/rules/tests/pay.rs`: the quality goes by the cure alone.

## Completion notes

- The amounts were sound. The loss was from quality: what a healer of skill 1 was
  given had quality 6 at most, so a bandage of quality 80 brought half of what it
  sells for.
- The sums of the `worth` example are in `examples/worth/hours.rs`, so that the
  test counts an hour as the example does.
- The shop sells no cure. It sells all that three salves are made of (chamomile,
  lavender, rosemary), at quality 20: what the patients give for those sells for
  well under what the herbs and the fat cost.
