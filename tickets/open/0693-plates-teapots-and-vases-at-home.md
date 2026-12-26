---
id: "0693"
title: "Plates, teapots and vases stand at home"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0691", "0692"]
nick_input: none
completed:
---

# 0693 — Plates, teapots and vases stand at home

## Context

With 0692 a stack can stand at home. Plates, teapots and vases have no use yet.

## Nick input

None.

## Scope

**In:**
- `Lasts`, a target for dishes and for drinks: how long a meal's effect lasts, read by eating and by the food pages.
- Plate: dishes last 2% longer for each ten of quality. Teapot: drinks 3%. Vase: 0.1% more skill from all work.
  Porcelain vase: 0.2%, in the same spot.
- Their places in the yard's picture, their texts, the news of the version (the four wares too).

**Out (do not do):**
- Lights and garden pieces.

## Implementation steps

1. `Lasts` in `mods.rs` and one function in `body.rs` that all readers ask.
2. The content's three spots, the yard's pictures, the texts, the news.

Estimated size: about 700 (300 of them private) changed lines (code, tests, docs, this file).

## Acceptance criteria

- [ ] What a food page shows is what eating gives.
- [ ] A meal eaten before keeps its time. Food that is neither dish nor drink is unchanged.
- [ ] Each of the four can be seen and pointed at in a full yard.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or is left to 0694, which says so.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: how long a dish, a drink, a rare meal and a berry last with and without each thing.
- The yard's three tests.

## Completion notes

*(Filled in by the session that completes the ticket.)*
