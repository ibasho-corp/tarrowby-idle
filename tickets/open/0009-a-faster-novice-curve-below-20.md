---
id: "0009"
title: A faster novice curve below skill 20
type: design-decision
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0009 — A faster novice curve below skill 20

## Context

Skills are decimals from 0 to 100; a skill rises a little on every
attempt. The source MMO once had a faster start below 20 (gains shaped
like `2x - x²/100`). The proposal leaves it off: the stand-in curves and
the bots set the early pace instead
([`docs/architecture.md`](../../docs/architecture.md) §9.3, §17 D08;
[`docs/design/skills.md`](../../docs/design/skills.md)).

**Work proceeds on the default** (off). It is one tuning curve
(`headroom` in `tuning/core.ron`), so the answer changes data only.

## Nick input

**Decision.** Asked with `ask-nick`, with sample numbers from the bots
(ticket 0601) when they exist:

### How fast should a brand-new skill rise?

**A. One smooth curve, tuned so the first whole points come in minutes — like Melvor Idle's early levels** *(default)*
Every skill follows the same headroom curve; the bots set it so a new
skill reaches about 10 in the first session.

**B. A novice boost below 20 — like the source MMO's early fast gains**
Skills below 20 rise about twice as fast, then fall onto the normal
curve. Trying a new skill feels quick; 130 skills reach 20 easily.

**C. Slow from the start — like the MMO's grind**
Every point is earned; first sessions feel slow in an idle game.

**My recommendation:** A — one curve is easier to read and tune; if the
first session feels slow, the bots move the curve without a new rule.

**Or describe your own.**

## Scope

**In:**
- Ask; record in `docs/design/skills.md`; update `docs/design/README.md`.
- If B: the curve in `tuning/core.ron` and a balance target in
  `balance/targets.ron`.

**Out (do not do):**
- Code.

## Implementation steps

1. Ask; record; edit the tuning data if needed.

Estimated size: about 40 changed lines.

## Acceptance criteria

- [ ] `docs/design/skills.md` records the early-curve rule as decided.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

*(Filled in by the session that completes the ticket.)*
