---
id: "0719"
title: "Every price at a hundredth, and cheap goods sell in bundles"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-26
---

# 0719 — Every price at a hundredth, and cheap goods sell in bundles

## Context

Prices had grown to numbers nobody reads: a purse of the first week showed thousands of copper. At a hundredth most
goods are worth less than a copper, and there is no smaller coin. `docs/design/economy.md` §1 to §4 and §6,
ADR-0018.

## Nick input

Decided: every price drops to a hundredth, and what took so many hours to afford still does. Copper, silver and gold
stay. What brings less than 1c apiece sells only in bundles, which the player makes in the bank as a step of its own
and can break up again. Locked things are neither bundled nor sold.

## Scope

**In:**
- Every amount in the content, and the purse of an old save, once, rounded up.
- A worth in hundredths of a copper, all payments in whole copper. The shop sells what is cheaper in packs.
- Bundles: "Turn into bundle (125)" asks how many and shows the bundles, the items used, those left over and the pay.
  A slot of bundles sells one, some or all, or breaks up. Work never takes what is in one, and says where it is.
- The guide's sale of a crate comes last, as a bundle of them.
- The pacing bots make and sell bundles.

**Out (do not do):**
- A smaller coin. Other prices than a hundredth of the old ones, but for the shares hens and goats sell at, which
  whole copper would have thrown off.

## Implementation steps

1. The units, the content and the save. 2. Sales, packs and pay in whole copper. 3. Bundles in the rules. 4. The bank's
buttons, questions and slots. 5. Where work, the guide and the shop speak of them. 6. The bots, and the table below.

Estimated size: about 5,600 changed lines: two pull requests, prices and saves first, then bundles.

## Acceptance criteria

- [x] No amount of the old scale is left in the content, and none can come back: `units::dec`,
      `an_amount_at_the_old_scale_is_refused`.
- [x] A bundle is as large as was decided, on the test content and on the game's own: `rules/tests/bundles.rs`,
      `a_bundle_of_quality_50_is_as_large_as_was_decided`; `game/tests/prices.rs`,
      `bundles_of_quality_50_are_as_large_as_was_decided`.
- [x] Nothing bought sells back for a gain: `what_is_bought_never_sells_back_for_a_gain`,
      `nothing_bought_sells_back_for_a_gain`, and for animals `nothing_bought_sells_at_a_gain_with_any_coat`.
- [x] A cheap thing sells only in a bundle, and many at once pay no less than in parts:
      `a_cheap_thing_sells_only_in_a_bundle`, `many_bundles_at_once_pay_no_less_than_in_parts`.
- [x] Work, meals, fires and the other sales never take what is in a bundle, and breaking it up gives the same units
      back: `bundles_are_out_of_reach_of_work_and_of_the_other_sales`, `breaking_up_gives_back_the_same_units`.
- [x] Locked things stay: `a_locked_stack_is_neither_bundled_nor_its_bundles_sold`,
      `what_is_locked_is_not_bundled_and_a_rare_bundle_asks_before_its_sale`.
- [x] All of it by clicks: `it/bundles.rs`, `bundles_are_made_sold_and_broken_up_by_clicks` and five more; `demo.rs`,
      `sell_and_buy`; the two bank scenarios of `play.ron`.
- [x] An old save's money moves once and rounds up, and bundles are saved: `saves/main.rs`,
      `an_old_saves_money_moves_once_and_rounds_up`, `an_old_reports_money_moves_once_and_rounds_up`;
      `bundles_are_saved`.
- [x] A perfect ranch still earns about a second job: `coats.rs`,
      `a_perfect_ranch_of_any_kind_earns_about_a_second_job`, `a_played_ranch_earns_what_its_numbers_say`.
- [ ] What took so many hours to afford still does. True of what a session of work is worth: within a
      twentieth from level 5 on, a tenth less at level 1 (the notes).
      **Not true of a player who makes many tools or weapons**: see the open fault.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass. Not ticked: the whole suite `it` and the full gates have not finished on
      this branch, and the fault below is to be mended first.

## Tests required

- Named above. The table and the weeks of the bots are measurements, not tests.

## Completion notes

**What an hour brings**, before (a hundredth of the old copper) and now: the best-paid work of each skill at levels 1,
5, 20, 50 and 90, with stations and tools of its quality, all that it made sold at the end, what it used taken off, by the
median of 1 to 5 games with the same seeds on both sides. Sold after one hour, whole copper takes about a third at level
1, less than half at 5, an eighth at 20 and next to nothing from 50 on. Sold after eight hours it takes a tenth at level 1
and a twentieth or less from 5 on.

**Hours to afford**, before and now, for tools, seeds, animals, bank slots and lessons, each at the level it is bought
at: the same within a twentieth or so from level 20 on, a little more for the first hen and the first bank slots, and
about twice as long only for a mallet, which is still a matter of minutes.

A pen costs planks, nails and shafts, as before. A new game starts with 50c, so the first bank slots wait for nothing.

**Where whole copper shows.** Only when there is little to sell. Nothing in a new player's bank after the first hour
makes a bundle, and after 4 hours and after a day the bank brings about a seventh less than it was worth before.
What is left over is kept and goes into the next bundle. The first hour's marks (first lump, kill, tool, upgrade)
come as early as before.

**Open fault: cheap single things fill the bank.** Tools, weapons and their parts take a slot each and don't stack. At
low quality a bundle takes many of them. Until there are enough of one kind they can't be sold at all,
one by one or together with others, and the bank has no way to throw them away. In one game the blacksmith bot has 53 such things in its 80
slots after 4 hours, and its work stops for want of room. After a week, before and now (the median of 5 games):

| Bot | Level before | Level now |
|---|---|---|
| blacksmithing | 63 | 25 |
| armoursmithing | 49 | 8 |
| weaponsmithing | 53 | 32 |
| bowcraft | 72 | 43 |
| archery | 85 | 22 |
| alchemy | 52 | 19 |
| healing | 49 | 1 |
| fishing | 93 | 73 |
| carpentry | 74 | 66 |

With such things thrown away in a trial copy, blacksmithing, carpentry, archery, alchemy, healing, fishing and
boatbuilding came back to where they were; the other smiths and bowcraft were not tried. Gatherers, masons, potters,
cooks and jewelers are where they were.

Tailoring went from 46 to 38, and stayed at 38 in the trial. That was a fault of the bot, now mended. With a full bank it
sold its biggest stack, which freed a slot. That stack was its own wool, and since a bundle leaves some behind no slot came
free: it bundled and sold a little of its wool at every look and hardly sewed. Now it sells first what goes to the last unit, and
never what its own skill works with when no slot comes free. In the trial copy Tailoring is back at 45 (cooking rose too,
from 41 to 47); with the cheap things kept it is at 39, so what is left is the fault above. The bot of a new player keeps all its targets, but its bank is full five times as often, and what
it has earned and holds after a week is a quarter less.
