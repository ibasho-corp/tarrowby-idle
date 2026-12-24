---
id: "0396"
title: Focus
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0396 — Focus

## Context

`docs/design/combat.md` §4 has had focus since ticket 0223: the longer a fight
lasts, the surer the blows. Its place in the fight and in the save was laid with
the ground for ticket 0332.

## Nick input

`None.`

## Scope

**In:** the bar that fills in the first minute with a foe, what it gives, the
estimates that count it, the bar on the Combat page.

**Out (do not do):** stances, weak zones, special moves.

## Acceptance criteria

- [x] It is empty as a foe comes, full after 60 seconds, and still under arrows
  and in a rest.
- [x] Splitting the time changes nothing; a fight saved without it goes on and
  has it at the next foe.
- [x] The Combat page shows it, and *Hit* and *Damage* count it.
- [x] A creature's threat word, the bots and *Level N in* count its average.
- [x] It teaches as much an hour as before, within 5%.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/focus.rs`; focus runs in half the cases of `props/fight.rs`.
- Game: `tests/it/combat.rs` (the bar, the hint), `tests/bows.rs` (what it is
  worth at eight levels), `play.ron`.

## Completion notes

- It gives 10%, not the 15% of the first design: with 15% a fighter felled up
  to 80% more of what lives longest.
- A swing teaches by its chance without focus. With it counted, fights taught up
  to a tenth less an hour, since a sure blow teaches less.
- The fighter bot, 24 seeds of a week, before and after (median): Fighting 30 at
  12 h 29 and 12 h 57, 50 at 2 d 1 h both, 70 at 5 d 7 h and 5 d 8 h. Two of its
  great beasts fall half a day sooner. Fighting 10 comes at 1 h 30 for the bot (it
  was 1 h 16): it goes for the hardest foe it is up to, which is a harder one now.
