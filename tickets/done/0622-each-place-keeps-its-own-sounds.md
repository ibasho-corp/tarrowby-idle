---
id: "0622"
title: Each place keeps its own sounds
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0622 — Each place keeps its own sounds

## Context

Nick, after demo 17: "for some reason when I swapped from combat to smithing, it kept a
battle song during smithing scene". The 20 seconds that keep a tune through a visit to
the bank held for a fight's music too.

## Nick input

None.

## Scope

**In:** the music of a fight goes when its page does; a fight's blows are heard on its own
pages, and work's strokes not over a fight; every page names its mood.

**Out (do not do):** new sounds.

## Acceptance criteria

- [x] Out of a fight's page its music is gone within two and a half seconds, a fight that
  goes on or not. Between calm pages a tune stays 20 seconds.
- [x] News (work that stopped, a level, a fall, a find) is heard on every page.
- [x] The great beasts' tab is a fight's page too: it had the home's music.
- [x] The GDD says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

`no_mood_is_heard_on_a_page_of_another` over every pair of moods,
`a_fight_is_heard_on_its_own_pages_alone` over every page of the menu,
`each_place_keeps_its_own_sounds`.

## Completion notes

`Mood::of` names every page, so a new one doesn't build until it says which it is.
