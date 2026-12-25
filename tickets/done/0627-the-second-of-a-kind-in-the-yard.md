---
id: "0627"
title: The second of a kind in the yard, and what is built away
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0627 — The second of a kind in the yard, and what is built away

## Context

The review of the yard (0625) found things that are built and not seen, the fault
the yard was made for:

- Of eight pens three pictures: the third, the fifth and those after it changed
  nothing.
- Of eight chests that count one showed.
- Males and young stood in the yard as hens, ewes and cows, and of a full ranch only
  the first pen's animals.
- What was finished while the player was away with the page open came up under the
  report, unseen. A grade built again for quality never came up.
- A fuel picked on the second page of fuels went to the first page, out of sight.

## Nick input

None.

## Scope

**In:** these five, each with a check over the content.

**Out:** the look of the males (the ranch's own ticket): the yard takes the pictures
of `skin/ranch.png`.

## Acceptance criteria

- [x] Each pen laid out changes the pens' picture, and each chest that counts stands.
- [x] An animal has one picture everywhere: `pages::ranch::picture`.
- [x] What is built comes up when it can be seen, built again too.
- [x] What is picked in the list of fuels stays where it was.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/yard.rs`: `one_more_of_a_kind_changes_the_yard`,
  `every_animal_stands_in_the_yard_as_what_it_is`,
  `what_is_built_again_or_away_comes_up_too`.
- `tests/it/homestead.rs`: `every_fuel_held_can_be_picked`.

## Completion notes

All five failed before the change. The test over the pictures counted three pens at
most, and compared places on the sheet where it now compares pixels.
`home::stand` gives as many things of a spot as count there. The pens stand in one
row, then in two, clear of the kiln that hid part of them.
