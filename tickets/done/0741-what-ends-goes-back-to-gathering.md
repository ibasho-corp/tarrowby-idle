---
id: "0741"
title: "Work that ends by itself goes back to the last gathering"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-27
---

# 0741 — Work that ends by itself goes back to the last gathering

## Context

Only Make 1, a building and a round went back to the work before them. A loop out of iron ore, a road out of sand
or a fight given up left the character idle, often for a whole night. Design:
`docs/design/actions-and-time.md` §1, *What goes on when work ends*; `docs/design/ui.md`, *What goes on then*.

## Nick input

Decided on 2026-12-27: a standing rule for everything that can run out or has an end, live and away. It goes
back to the last gathering that uses nothing up, never to a craft.

## Scope

- `World.gathering`, saved: the last gathering a command put something else in the place of, or that stopped by itself.
- `work::ended`, asked for by the time loop and `Sim::run`, in no kind of work: it begins that gathering again.
- "Then back to: ..." on a recipe, a road, a fight, a building, the farm, the ranch and the grove; one notice with
  why; a line each in the report of a time away.
- Bait is optional (`without: "2"` in the row of the five waters that take it): without it a cast takes twice as long;
  out of bait the character fishes on, and it goes back to such a water without bait.
- The bots count the job they set going as over when the character went back. Before a night of mining they look
  for that ore alone, as they did before a search: without it a night's rock gave them any ore.

## Out of scope

- Loads in stations, which burn beside the work.

## Acceptance criteria

- [x] Every action, road, building, round and fight of the content that can end ends in the gathering before it, live
  and away alike (`crates/game/tests/ends.rs`).
- [x] Never back to what uses things up; Stop and Flee stop; no room stops cleanly; a death for good; a save, and
  one from before (`crates/rules/tests/goes_back.rs`).
- [x] From any state, an idle character's last gathering truly can't go on (`crates/rules/tests/going_on.rs`).
- [x] The five waters go on without bait when it runs out, and are gone back to without, live and away alike
  (`crates/game/tests/ends.rs`).
- [x] The last bait used up is told of, live and in the report, and missing bait has no "!":
  `the_last_bait_is_told_of_and_the_water_is_fished_on`, `without_what_only_speeds_it_up_gathering_goes_on_slower`.
- [x] The line leaves the ranch's products and the trap's slot their places:
  `what_goes_on_after_the_rounds_leaves_every_product_its_place`, `a_fight_with_a_trap_says_what_goes_on_after_it`.
- [x] A gathering that stopped by itself (a full bank) is remembered too, live and away, and a full bank starts none over
  and over: `gathering_that_stopped_by_itself_is_gone_back_to`, `a_full_bank_starts_no_gathering_over_and_over`;
  so many that are done stay done: `gathering_done_as_asked_is_over`.
- [x] Scenarios in `play.ron`.
