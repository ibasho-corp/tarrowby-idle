---
id: "0006"
title: One character, or a household later
type: design-decision
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0006 — One character, or a household later

## Context

The save's shape depends on how many characters a game holds. The
proposal: one character per save, and the engine's profiles give several
saves side by side ([`docs/architecture.md`](../../docs/architecture.md)
§12, §17 D05; [`docs/design/progression.md`](../../docs/design/progression.md)).
Save version 1 freezes at the first playtest build Nick keeps (ticket
0207); before that, nothing needs to stay compatible.

**Work proceeds on the default.** Answer before save v1 freezes; a
household later is a save migration, not a rewrite.

## Nick input

**Decision.** Asked with `ask-nick`:

### Does a save hold one character, or a household of several?

**A. One character per save — like Melvor Idle and the MMO** *(default)*
Every skill on one person; a second character is a second save
(profile). Simple, and every skill page reads one set of numbers.

**B. A household that grows — like IdleOn's several characters**
Several characters, each doing one thing at once; more parallel idling
and a reason for a big homestead, but every page needs a character
picker and balance gets harder.

**C. One character plus hired helpers — like Melvor's Township workers or Kittens Game's villagers**
One main character; helpers run simple gathering on their own. Middle
ground; helpers would be a new system (M3).

**My recommendation:** A now — it ships the slice soonest and keeps the
MMO's "one person who learns everything"; C can come later without
breaking saves.

**Or describe your own.**

## Scope

**In:**
- Ask; record in `docs/design/progression.md`; update `docs/design/README.md`.
- If B or C: a new `02xx` ticket for the system and its save migration,
  and a line in `docs/ROADMAP.md`.

**Out (do not do):**
- Any code.

## Implementation steps

1. Ask; record; file the follow-up ticket if needed.

Estimated size: about 60 changed lines.

## Acceptance criteria

- [ ] `docs/design/progression.md` records the answer as decided.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

*(Filled in by the session that completes the ticket.)*
