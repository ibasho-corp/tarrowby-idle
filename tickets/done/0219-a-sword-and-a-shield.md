---
id: "0219"
title: A sword and a shield to start with
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0215"]
nick_input: none
completed: 2026-12-22
---

# 0219 — A sword and a shield to start with

## Context

A new player fought with a carving knife. Nick, 2026-12-22, on a picture of the
Combat page: "prob should have a piece of gear to start like a basic 1h sword &
shield".

## Nick input

None: `docs/design/combat.md` records the decision. The numbers are the agent's.

## Scope

**In:** a shortsword and a wooden buckler in a new player's hands; blocking and
the shield's skill; both hands as slots, changed on the Arms page; making both;
crude ones from the trader for who has none; the character's picture with what
is in hand; icons.

**Out (do not do):** armour, two-handed weapons, other metals (the slice has
iron alone to forge), fight modes, wear from fighting.

## Acceptance criteria

- [x] A new player holds a QL 10 shortsword and wooden buckler.
- [x] A shield blocks some hits completely: 7% at the start, 10% at skill 20,
      35% at 90; a block trains its skill and shows in the log and the panel.
- [x] The start is safer than with the knife or the hatchet, and not safe.
- [x] Both can be made, from Blacksmithing 6 and Carpentry 6.
- [x] An old save loads unchanged, keeps its weapon, and is offered a crude
      sword and a crude shield for nothing. No save version changes.
- [x] No picture shows gear the character doesn't have.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `a_new_character_is_safer_with_the_sword_and_the_shield_but_not_safe`.
- `a_shield_blocks_by_its_skill_and_quality_golden`,
  `a_block_takes_the_whole_blow_and_trains_the_shields_skill`,
  `what_is_worn_is_used_and_kept`.
- `a_save_from_before_gear_fights_as_it_did`,
  `a_player_with_no_sword_or_shield_is_offered_crude_ones`.
- `the_arms_page_shows_what_is_in_hand_and_changes_it`.

## Completion notes

`World::equipped` was saved and never filled: `GearCmd::Wear` fills it. With
nothing in a hand the best owned thing is used, as before, so an old save fights
on with what it had. A block takes the swing's spare draw, so every seed's
fights are the same but for the blocks.

A hundred new characters against each foe, unwounded, and the wounds the fight
leaves on average (they flee at 70):

| Foe | Carving knife | Hatchet | Sword and shield |
| --- | --- | --- | --- |
| Barn rat | 100, 1 | 100, 1 | 100, 0 |
| Acorn boar | 100, 32 | 100, 26 | 100, 18 |
| Cinder wolf | 0 | 0 | 3 |
| Moss bear | 0 | 0 | 0 |

The pacing bots, ten casual players over seven days, by the middle one: first
kill 12m30s before and 12m03s after, first wolf 5d09h and 2d00h. Nobody died
before or after. The shield's skill rises about as fast as the sword's.

The rat now falls half a minute sooner, so the guide ends sooner and its tenth
minute was empty: the hatchet's skill starts at 1.7, and crosses 2 there.

The character's picture is drawn once for each group of weapon there is, with
and without a shield (`docs/look/portraits.py` in the private repository). With
a shield the lantern hangs at the belt.

GDD: the combat, start and trader lines change, in the private pull request.

### For the next playtest

- Weapons and shields don't wear from fighting yet, only from dying.
- A better sword that is made isn't taken in hand by itself: the Arms page does.
