---
id: "0694"
title: "Every made good has a use, or is on the list of those only sold"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0691", "0693"]
nick_input: none
completed: 2026-12-25
---

# 0694 — Every made good has a use, or is on the list of those only sold

## Context

Pottery's goods had no use and no check said so. After 0690 to 0693 a test over the whole content keeps it from coming
back, and the documents catch up.

## Nick input

None.

## Scope

**In:**
- `every_good_has_a_use`: each item some work makes is used by the rules, or is on a named list in the test, which fails
  too when an item on it has got a use.
- The `worth` example counts what breaks.
- The design documents and the GDD: quality, food and cooking, smithing, stations, economy, roster.

**Out (do not do):**
- Uses for the goods on the list: each a ticket of its own.

## Implementation steps

1. The test, seen failing on the content before 0691.
2. `worth`, then the documents.

Estimated size: about 400 (100 of them private) changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] The list names every good that is only sold, and nothing else.
- [ ] `worth` stays within its band for the four skills that use wares.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `every_good_has_a_use`, over the whole content.

## Completion notes

- **The test** (`crates/game/tests/goods.rs`) goes over all that any work gives, finds too. A use is one of the rules' own: a
  tool, worn, food, a remedy, fuel, shot, at home, a bed, a ware, sown, fed, or taken by a plot, a pen, the compost or a
  wish. Work gives a use to what it takes when it builds, betters or heals, or makes something that has a use. So a part of a
  thing that is only sold has none.
- **The lists** hold 92 things: 26 finds, 4 thanks from Healing's patients, 14 parts and 48 made goods. (Ticket 0697 took the
  four thanks out of the game, and their list with them.) With the uses of
  0690 to 0693, the clay lamp and its raw one are all that is left of Pottery.
- **Seen failing**: with empty lists it names those 92; with the porcelain teapot's use at home taken away it names the
  teapot and its raw one.
- **`worth`** counts the share of a ware that breaks at a try. It takes 8% off the
  worth of a recipe at most, and 1 or 2% off most. One recipe leaves the band by it (salt fish in white sauce, at its lower edge).
  **The band itself isn't kept** by these skills: 266 lines were off it before, mostly cheap steps of cooking and baking, and
  267 are now. That isn't the wares' doing, and no price was changed here.
- **Documents**: `economy.md` §2 has the rule, `stations.md` what Pottery makes. The others were brought up to date by 0690
  to 0693 and 0700.
