---
id: "0717"
title: Whether Fighting and the weapons get skill trees, and when
type: design-decision
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0717 — Whether Fighting and the weapons get skill trees, and when

## Context

The three fighting styles stopped being skills with levels (ticket 0716). With that
(2026-12-25) Nick raised an idea: a tree of passive bonuses for Fighting that coins are
spent on, and a tree for each weapon skill. It is to be explored in the version right
before the release, to see whether it is worth the larger scope or comes after 1.0.

Combat as it is: [`docs/design/combat.md`](../../docs/design/combat.md). What coins buy
today: [`docs/design/economy.md`](../../docs/design/economy.md).

## Nick input

**Decision**, asked with the `ask-nick` skill in the version right before the 1.0 release,
not earlier:

1. A tree of passive bonuses for Fighting, bought with coins: do we want it, and what is
   it like?
2. A tree of its own for each weapon skill (Swords, Axes, Hammers, Polearms, Knives,
   Shields, Archery): do we want them, and what are they like?
3. For each of the two: in 1.0, after 1.0, or not at all?

## Scope

**In:**
- Ask the three questions at once, each with options drawn from real games and what each
  would add to the work left before 1.0.
- Record the answer in `docs/design/combat.md`, and in `docs/ROADMAP.md`: under M4 for what
  goes in 1.0, under *After 1.0* for what comes later.
- File the tickets for what goes in 1.0 (`write-ticket`).

**Out (do not do):**
- Code, content, or a design of the trees before Nick has answered.

## Implementation steps

1. Ask with `ask-nick`.
2. Record the answer; file what follows from it.

Estimated size: about 100 changed lines, no code.

## Acceptance criteria

- [ ] `docs/design/combat.md` has Nick's decision and the answer to each of the three questions.
- [ ] `docs/ROADMAP.md` says what is in 1.0 and what comes after.
- [ ] What goes in 1.0 has its tickets.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None: a decision, no code.

## Completion notes

*(Filled in by the session that completes the ticket.)*
