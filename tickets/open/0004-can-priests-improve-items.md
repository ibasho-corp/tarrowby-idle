---
id: "0004"
title: Can an ordained priest improve items
type: design-decision
milestone: M2 All skills
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0004 — Can an ordained priest improve items

## Context

In the source MMO, a follower who becomes a priest gains spells
(enchants) but can no longer improve items, the core crafting loop. The
proposal keeps that rule: improving is refused with a clear reason while
ordained (`Mods::blocks(Improve)`,
[`docs/architecture.md`](../../docs/architecture.md) §9.6, §17 D03;
[`docs/design/spirit.md`](../../docs/design/spirit.md)). It matters from
the faith tracks (T23 in [`docs/plan/build-plan.md`](../../docs/plan/build-plan.md), M2).

**Work proceeds on the default.** The block is one modifier in the faith
data, so another answer changes data and the faith ticket's text.

## Nick input

**Decision.** Asked with `ask-nick`:

### Should becoming a priest stop you improving items?

**A. Yes, strict — the source MMO's rule** *(default)*
A priest enchants and blesses but can't improve; renouncing the faith
costs faith and favor. A real choice between crafter and priest.

**B. Priests improve slower — a softer trade-off, like RuneScape's prayer drain**
Improving works at, say, half speed while ordained. Less painful, less
of a choice.

**C. No trade-off — like Melvor Idle, where every skill stacks**
Ordination only adds. Simplest, but one save becomes best at everything.

**My recommendation:** A — it keeps one of the MMO's most distinctive
choices, and an idle game with months of play benefits from a choice that
matters.

**Or describe your own.**

## Scope

**In:**
- Ask; record in `docs/design/spirit.md`; update `docs/design/README.md`.
- If not A: update T23's row in `docs/plan/build-plan.md` (or its ticket
  if filed) and §9.6 of `docs/architecture.md`.

**Out (do not do):**
- Faith code (T23).

## Implementation steps

1. Ask; record; edit the faith ticket's text if the answer changes it.

Estimated size: about 50 changed lines.

## Acceptance criteria

- [ ] `docs/design/spirit.md` records the rule as decided.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

*(Filled in by the session that completes the ticket.)*
