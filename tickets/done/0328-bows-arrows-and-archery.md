---
id: "0328"
title: "Bows, arrows and Archery"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0325"]
nick_input: defaults in docs/design/wood.md §8
completed: 2026-12-23
---

# 0328 — Bows, arrows and Archery

## Scope

**In:** Bowyery and Fletching, with an Upgrade tab for bows; Archery's targets and
hunts; `crates/rules/src/combat/volley.rs`, the shots that open a fight, with a
switch, the arrows left on the fight's page and a notice when they are out.

**Out (do not do):** crossbows, animals that flee, a foe's own time to come near.

## Acceptance criteria

- [x] A foe on its way neither strikes nor is struck by a blade, and one that falls
  there never strikes.
- [x] Without arrows, or with the switch off, a fight is as before, draw for draw.
- [x] Locked arrows aren't shot. An old fight in a save loads.
- [x] A bow wears, is kept up and upgraded as a tool is.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/wood.rs`: the shots, the arrows used, the switch.
- `crates/game/tests/it/wood.rs`: from a log to a fight opened with arrows, by clicks.
