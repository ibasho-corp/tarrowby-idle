---
id: "0692"
title: "Things at home may be stacks, and their rarity counts"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0692 — Things at home may be stacks, and their rarity counts

## Context

`crates/rules/src/home.rs` counts single things only, and doesn't read their rarity: a fabled chair gives what a plain one
does. Plates, teapots and vases (0693) are stacks, and stay stacks: as single things each would take a bank slot.

## Nick input

None.

## Scope

**In:**
- A stack whose item has a `home` part counts once in its spot, at its best unit's quality, locked or not.
- For every thing at home: one step of ten more for Rare, two for Masterwork, three for Fabled.
- The pages that read what stands at home, and the in-use role.

**Out (do not do):**
- The new things at home and `Lasts` (0693).

## Implementation steps

1. `home::best` and `home::stand` answer with a `Holding`.
2. The rarity's steps in the rarity tuning.
3. The readers: the yard, the goods and upgrade pages, the in-use role.

Estimated size: about 500 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [ ] A stack and a single thing in the same spot: the better one stands.
- [ ] Every thing at home gives more when it is rarer, and the page shows the number the rules use.
- [ ] A world whose home things are all plain is as it was.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or is left to 0694, which says so.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: a stack in a spot, a locked one, a rare one; a stack and an instance in the same spot.
- Over the whole content: `every_home_thing_gains_by_rarity`.

## Completion notes

*(Filled in by the session that completes the ticket.)*
