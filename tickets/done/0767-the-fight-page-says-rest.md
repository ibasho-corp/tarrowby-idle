---
id: "0767"
title: "The fight page says Rest, not Step Back"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0767 — The fight page says Rest, not Step Back

## Context

The drop-down of ticket 0757 said "Step Back at 70", while the same page calls it "Resting" once it happens. One word
for one thing: Rest.

## Nick input

None.

## Scope

**In:**
- The four texts of it in `crates/game/files/en.ron`: the drop-down, the line against a great beast, the hint, and the
  count after time away ("Rests to heal", since "Rested" is a bonus of its own).
- The tests and `docs/design/combat.md`, which quote them.

**Out (do not do):**
- Text keys, code names and saves: they stay.

## Implementation steps

1. Change the texts, then the tests and the design document that quote them.

Estimated size: about 80 changed lines (this file is most of them).

## Acceptance criteria

- [x] No shown text of the game says "step back".
- [x] The new words fit the drop-down.
- [x] The ticket changes no game system.

## Tests required

- Integration: the tests of the fight page (`combat::`, `great::`) and the kept views expect the new words.

## Completion notes

Only words changed.
