---
id: "0716"
title: The fighting styles have no levels, Fighting takes their place
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0716 — The fighting styles have no levels, Fighting takes their place

## Context

Onslaught, Footwork and Guard were three skills under Fighting, and half of the one in
use was added to the defense. Whoever changed to a style never used was weak in it.

## Nick input

Decided (2026-12-25): the styles stay without levels, and Fighting may raise defense.

## Scope

**In:** the three skills go. The three buttons keep their names, hints, levels to open at
and effects. Defense takes Fighting where it took the style's skill. Fighting's pace and
the characteristics a fight trains stay about as they were. An old save keeps the highest
of the four levels.

**Out (do not do):** the weapon skills, which stay apart; Bare hands; Shield blows (0715);
skill trees (0717).

## Acceptance criteria

- [x] The three styles are chosen and work as before, and no list, page or text has them as skills.
- [x] An old save keeps the highest level, the style chosen and the fight under way or
      away; lessons in a style are paid back once.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/ladders.rs`, `crates/rules/tests/hunt.rs`, `crates/game/tests/it/combat.rs`.

## Completion notes

- Defense is 25 + 60% of Fighting + Finesse + the style's own +10 or -10
  (`fighting_defense` in `tuning/combat.ron`). It was a tenth of Fighting and half of the
  style's level, so one style used all along gives the same number as before.
- The style in use still decides which characteristics are trained, in the shares its skill
  had: Footwork Quickness and Finesse, Onslaught Might and Quickness, Guard Endurance and
  Resolve. They stand beside the style in `tuning/combat.ron`.
- Fighting's own gain is 0.031 instead of 0.025 and a style's 20%. Measured on four seeds a
  style, in hours to Fighting 50, 70 and 90: Footwork 33, 77, 208 before and 33, 77, 207
  after; Onslaught 50, 108, 285 and 50, 108, 287; Guard 23, 55, 146 and 22, 53, 145.
- Defense, wounds, kills an hour and the words of the places at Fighting 1 to 90 are the same
  as before for who used one style all along. Who changes to a new one at Fighting 90 has 18
  more defense than before.
- A goblin camp's foes teach 1.25 to 2.5 times the Fighting, and now that counts for the part
  that came from the style too: 4% to 13% more Fighting there.
- Tests of the removed skills now test what took their place: the style's characteristics
  (`hunt.rs`), a new weapon against a weak foe (`lessons.rs`), the three buttons' names
  (`it/combat.rs`), the skills a swing trains (both `combat.rs`), 65 skills (`it/sheets.rs`).
- The rules' tiny test world has no style skill in use any more, so its fight save
  (`v2_in_combat.ron`) and two pictures of its lists are written anew.
- GDD: part 03 updated (and the counts in 01, 05 and 06).
