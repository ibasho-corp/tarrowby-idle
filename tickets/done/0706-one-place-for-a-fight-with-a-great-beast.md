---
id: "0706"
title: "A fight with a great beast is watched and steered in one place"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0706 — A fight with a great beast is watched and steered in one place

## Context

The Great beasts tab had the chance to win, the rounds left and Fight; the fight itself was only on Places.

## Nick input

Nick, 2026-12-25, after demo 19:

- He doesn't like having to manage both the Places and the Great beasts tab while he fights a great beast.
- On the character after a lost round: probably no fault, since it rests and butchers between attempts; it may be on
  purpose, and he isn't sure how much it matters.

## Scope

**In:**
- While a great beast is fought its tab has the fight's panels, the same as Places has of any other fight.
- Places leads to that tab meanwhile and shows no half of the fight.
- Camps: the same split mended.
- The rest between rounds says what goes on and what comes after.

**Out (do not do):**
- Any rule of the fight. The wounds bar, which fills with wounds.

## Implementation steps

1. The fight's panels as one view and one painter for both tabs. 2. The tab, Places and Camps. 3. Words, hints, tests, pictures.

Estimated size: about 800 changed lines.

## Acceptance criteria

- [x] Each point above, with tests over the view and the clicks.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Start, a round lost, the rest, leaving, winning, the last round lost, dead, back after a time away; a camp from Clear on.

## Completion notes

- **A camp's fight stays on Places**, not on the Camps tab: most camps are entered by themselves in the middle of a hunt
  there, and the page would have to change tabs under the player. Clear on the Camps tab goes to Places.
- **The beast's row on Places** leads to its tab and no longer starts the fight.
