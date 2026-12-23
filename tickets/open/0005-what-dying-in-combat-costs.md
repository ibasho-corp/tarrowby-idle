---
id: "0005"
title: What dying in combat costs
type: design-decision
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0005 — What dying in combat costs

## Context

Idle combat runs while the player is away, so a death can happen with
nobody watching. The proposal: a death starts a short `Dead` timer, the
equipped gear wears a little (ticket 0231: as an hour of use does), and coins, items and skills are kept
([`docs/architecture.md`](../../docs/architecture.md) §10.5, §17 D04;
[`docs/design/combat.md`](../../docs/design/combat.md)). Combat v1 is
ticket 0208.

**Work proceeds on the default.** 0208 reads the death cost from
`tuning/combat.ron` (gear wear, timer length).

## Nick input

**Decision.** Asked with `ask-nick`:

### What happens when your character dies in a fight?

**A. Gear wear only — like the MMO's item damage, softened** *(default)*
Your weapon and armour lose a little quality, which upgrading brings back
cheaply; you respawn after a short timer and the fight auto-stops. Away
play can't wipe out a bank.

**B. Lose one random unprotected item — like Melvor Idle's death rule**
Stakes are real and eating well matters, but an 8 h absence can end in
losing your best item.

**C. Drop everything carried to a corpse you go back for — like the MMO and Old School RuneScape**
Highest tension; poor fit for idle play where you weren't there.

**D. Skill loss — like the MMO's old death penalty**
A small loss of the weapon skill. Punishes the thing the player grinds.

**My recommendation:** A — an idle game should never punish being away
with something the player can't undo, and nothing ever
breaks.

**Or describe your own.**

## Scope

**In:**
- Ask; record in `docs/design/combat.md`; update `docs/design/README.md`.
- If not A: edit ticket 0208's steps and acceptance criteria (still in
  `open/`) and the tuning numbers.

**Out (do not do):**
- Combat code.

## Implementation steps

1. Ask; record; edit 0208 and the combat tuning if the answer changes them.

Estimated size: about 60 changed lines.

## Acceptance criteria

- [ ] `docs/design/combat.md` records the death rule as decided.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

*(Filled in by the session that completes the ticket.)*
