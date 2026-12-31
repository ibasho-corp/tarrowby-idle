---
id: "0757"
title: "The wounds to step back at are a choice"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0757 — The wounds to step back at are a choice

## Context

The character stepped back from every foe at 70 wounds. `docs/design/combat.md` §7 named a line of the player's own
as not built.

## Nick input

Decided: 2026-12-30. A choice of 50, 70 and 90 wounds, 70 at first, and no "never". The rest still goes down to 20.

## Scope

- **Step Back at** on the fight page: a strap across the foot of the character's portrait, over the bar that marks the
  line, with a menu of the three. It takes the place of the line "Rests at 70".
- One function, `combat::flee_at`, says the line, and all that read the fixed one ask it: the fight, a fight begun
  wounded, what a kill costs (the words Easy to Deadly, the traps' setting, whether a camp is dared), the skill an
  hour.
- A round with a great beast always ends at 70 (`combat::flees_from`), and its chance, time and word go by that. Its
  fight says "Steps back at 70", with no menu. One gone after with more wounds waits for a rest.
- `FightCmd::StepBack`; the save keeps the choice, and one from before has none, which is 70.
- The first tip of the page says the line chosen.

## Out of scope

The choice against great beasts: at 90 a dragon that is about even in ordinary gear at 70 fell nearly always, and at 50
never.

## Acceptance criteria

- [x] At 50, 70 and 90 the character leaves there and not before, and a night away is the same as one watched.
- [x] The skill an hour told holds at 50 and 90 within the margin it has at 70.
- [x] No choice moves a great beast's chance, time, word or fight.
- [x] A save from before steps back at 70.
- [x] The strap and its menu fit the page, and a pick changes what is told of the creatures.
