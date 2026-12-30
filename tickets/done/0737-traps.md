---
id: "0737"
title: "Traps are made at the forge and used in fights"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
---

# 0737 — Traps are made at the forge and used in fights

## Context

Traps was a skill with nothing to do. `docs/design/combat.md` §15.

## Nick input

Decided: traps are no skill. They have a tab on the Smithing page and a slot in combat. One is used up a fight, from the
stack the player picked. Two settings: which trap, and for which fights (All fights, Fair and up, Hard and up, Deadly
only). A trap wounds, slows or tangles the creature as the fight starts.

## Scope

**In:** three kinds in three metals, their recipes and prices; the rules, the commands, the save, time away; the end of the
skill. Part 2: the slot and its two settings on the fight page, what a trap does on its sheet, the three icons.

**Out:** traps that catch game, and traps in places.

## Acceptance criteria

- [x] Each kind does its own thing, more with quality: `spikes_wound_the_creature_and_never_kill_it`,
  `jaws_make_every_swing_of_the_creature_longer`, `a_net_makes_the_first_attacks_miss`, `quality_makes_a_trap_do_more`.
- [x] One is used a fight, and the fights go on without: `each_foe_takes_one_until_they_are_gone_and_the_fights_go_on`.
- [x] Each setting holds, by the word the fight page shows: `a_trap_is_only_used_for_a_foe_as_strong_as_the_setting_says`.
- [x] Live, away, and saved and opened again in the middle come to the same: `hours_with_traps_are_the_same_live_and_away_and_saved`.
- [x] An old save loads with no trap picked, and the skill's level goes: `a_save_from_before_traps_loads_with_none_set`, `old_ids.ron`.
- [x] The trap picked counts as in use: `the_trap_set_counts_as_in_use`.
- [x] A trap helps in a hard fight and makes no Deadly creature easy: `crates/game/tests/traps.rs`.
- [x] The nine recipes pay as other wares of their level do: `--example worth -- blacksmithing`.
- [x] The fight page has the trap slot and its two settings, all by mouse: `a_trap_and_its_foes_are_picked_by_mouse`,
  `with_no_trap_the_slot_leads_to_where_they_are_made`, and on Great beasts `a_great_beast_is_fought_on_its_own_tab`.
- [x] A trap's sheet says what it does at its quality: `every_sheet_says_what_a_trap_does_in_the_same_words`.
- [x] The foe and the fight's log say what a trap did: `the_foe_in_a_trap_says_so_and_the_log_tells_of_it`,
  `the_last_trap_is_told_of_and_the_slot_keeps_the_kind`.
- [x] A great beast's chance to win and its time count the traps set: `traps_help_against_a_great_beast_as_its_page_tells`.
- [x] A save from when Traps was a skill loads: `a_save_with_the_old_traps_skill_loads`.
- [x] A page of the Almanac is written in under 0.7 ms: `it_is_quick` has room to spare.
- [x] The word for how strong a creature is and its Skill / hr count the trap, and the setting goes on without:
  `the_rating_counts_the_trap_and_the_setting_does_not`, `the_rating_and_the_skill_an_hour_told_count_the_trap`,
  `the_word_for_how_strong_a_creature_is_counts_the_trap`.
- [x] An open trap menu closes with its beast, and spikes leave a hurt great beast its last point of health:
  `an_open_trap_menu_closes_when_the_beast_leaves`, `spikes_leave_a_worn_down_great_beast_its_last_point`.
- [x] A scenario in `play.ron`.
- [x] Icons for the spike, the jaw and the net trap, in each metal.

## Test plan

The rules' tests in `crates/rules/tests/traps.rs`, the game's in `crates/game/tests/traps.rs` and
`dragons.rs`, the clicks in `crates/game/tests/it/traps.rs`; the pictures `combat-trap*` of `scripts/gallery.sh`.
