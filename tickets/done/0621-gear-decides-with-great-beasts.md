---
id: "0621"
title: Gear decides a fight with a great beast
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0621 — Gear decides a fight with a great beast

## Context

Nick, after demo 17, on dragons: "gear should matter yes". No great beast ever beat a
fighter of the level it turns up from: a beast was worn down however long it took.

## Nick input

None: decided. The numbers are the agent's (`docs/design/combat.md` §10).

## Scope

**In:** ten rounds to beat a great beast in; health by gear; the chance to win and what
would help on the page before the fight; back to what the character did after a win or
a loss.

**Out (do not do):** focus, and other foes' numbers.

## Acceptance criteria

- [x] At its level a grown dragon beats poor gear, is an even fight in ordinary gear and
  falls to good gear. The others lean the same way less.
- [x] A loss costs nothing but wear: the beast is whole and stays its time, and the
  character goes back to its work or its hunt, live, away and through a save.
- [x] The chance told is about what comes of the fight, and what is told to help helps.
- [x] Better gear costs less against every creature of the game.
- [x] The GDD says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

`gear_decides_a_fight_with_a_great_beast`, `what_would_help_is_told_and_helps`,
`better_gear_helps_against_every_foe`,
`a_great_beast_not_beaten_in_its_rounds_has_won`,
`after_a_great_beast_the_character_goes_back_to_what_it_did`,
`the_page_tells_the_chance_to_win_and_what_would_help`.

## Completion notes

- `Fight::bout` is gone: `Beast::rounds` counts, so that leaving and coming back wins
  no rounds back. A save that has the old field still loads.
- The odds are worked out, not played out (`combat/odds.rs`). They leave out arrows,
  which only better them. Ticket 0623 counts a tamed beast.
