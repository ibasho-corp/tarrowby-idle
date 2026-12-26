---
id: "0704"
title: "Small mends from the review of the screens"
type: polish
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0704 — Small mends from the review of the screens

## Context

The review of version 0.6.2's screens found small things that are wrong or read oddly, none worth a ticket of its own.

## Nick input

None.

## Scope

**In:**
- The window to buy a lesson says what it gives, and offers no amount beyond what is left.
- What a lesson does is worded so that it is right for a skill named after a tool too.
- The skill gain panel: every line with the same decimals, the sum right for what is shown.
- Less than one made in an hour is shown with decimals, not as 0.
- Woodcutting and Mining have the menu's icons among the lessons.
- The whole gallery's tests (`TARROWBY_GALLERY=all`) are green.

**Out (do not do):**
- Another word for the recipes of Healing: see the notes.

## Implementation steps

1. The shop's window and words. 2. The two numbers. 3. The gallery's faults, by their causes.

Estimated size: about 250 changed lines.

## Acceptance criteria

- [x] Each point above, with a test where a test can tell.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The shop's lessons, the slip under a skill, the numbers' words, a notice beside a long name, the credits on a ground.

## Completion notes

- **The credits** differed by one step of color because the tiles were painted in floats, and the engine paints in integers
  since 0.1.0. They now use its own rules (`shuyi_ui::frame::blend`).
- **A notice** lay over the name of what the pointer is over in the yard when both are long. The name now keeps
  beside the notice. (The notice going under the name was tried: it then lay on the thing itself and took its click.)
- **Healing's list still says recipes.** The game has no word of its own for the people healed: their rows are called by
  what ails them. A test bans the word patient, which would need Nick's word.
