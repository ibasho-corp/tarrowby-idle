---
id: "0691"
title: "The recipes use wares, and the screens say so"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0690"]
nick_input: none
completed: 2026-12-25
---

# 0691 — The recipes use wares, and the screens say so

## Context

0690 built the rule. No recipe names a ware yet, and nothing on screen speaks of one. The screens' rules are in
`docs/design/ui.md`: every material shown leads to where it comes from.

## Nick input

None.

## Scope

**In:**
- The bowl for soups, stews, broths, porridges and puddings; the jar for preserves, salves and tonics; the jug for all
  drinks; the crucible for the alloys from steel up and the three star metals.
- A recipe shows its ware after the inputs, with how many are held. With none it is dim, not a lack. A click leads to
  where it is made. The breakdown of the quality has a row for it. A load of the jar shelf shows the same.
- The bank says what a ware is used for. The report of a time away says how many broke. One notice when the last one
  broke. The items' texts.

**Out (do not do):**
- Plates, teapots and vases (0693); the check over every good (0694).

## Implementation steps

1. The recipe lists through the generators in the private repository, the rest by hand.
2. The recipe's row and the breakdown, the load, the bank, the report, the notice.
3. Texts; pictures of each changed screen in the private repository.

Estimated size: about 850 (200 of them private) changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] Each ware is used by the work its texts name, and by no other.
- [x] A click on a ware shown leads to where it is made, held or not.
- [x] A recipe without its ware doesn't look as if it lacked something.
- [x] The player sees what the ware did and how many are left.
- [x] The rows hold on the narrowest window and with the longest names.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or is left to 0694, which says so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Over the whole content: `each_ware_is_used_as_its_name_says`, `no_work_stops_for_a_ware`, `no_ware_earns_by_itself`.
- Screens: the row with some and with none, its click, the breakdown, the load, the report, the notice.
- Scenario (`play.ron`): a recipe with its ware held.

## Completion notes

257 recipes name a ware: 118 the bowl, 43 the jar, 83 the jug, 13 the crucible. The cookbook's `recipes.json` has a
`ware` for each row, and the cloth and alchemy generator gives every salve and tonic the jar. Both generators' prices
have drifted from the files since they were last run, so only their action files were taken.

`pages/ware.rs` builds what the screens show: the row on a recipe and on a load, the line in the breakdown, and the hint.
On a load with two ingredients the row is one line, for want of room, and the hint says how often one breaks. The guide
doesn't count a ware as something its goal needs. A notice comes only with the last one. The bank's mark and
"Used for" come from `rules::in_use`.

An hour with wares of quality 50, at skill 60: vegetable soup 10% more in coins, nettle salve 8%, steel 3%.
