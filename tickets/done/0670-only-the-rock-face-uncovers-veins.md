---
id: "0670"
title: Only the rock face uncovers veins
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0385"]
nick_input: decided 2026-12-25
completed: 2026-12-25
---

# 0670 — Only the rock face uncovers veins

## Context

An ore never found yet could turn up while a vein was mined (ticket 0385), and each try at a vein
raised the chance of the next find.

## Nick input

Only the rock face uncovers veins; one vein never leads to another.

## Scope

**In:** the rule, the chances at the face, `--example veins`, which measures them.

**Out:** Prospecting, which searches for one ore as before.

## Acceptance criteria

- [x] Mining any vein of the content uncovers nothing and moves no chance.
- [x] An hour brings about as much ore as before, and a new ore is found about as soon.
- [x] The first iron vein is found as soon as before.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/veins.rs`: `mining_a_vein_uncovers_no_other`, the test of the old rule turned round.
- `crates/game/tests/it/veins.rs`: `no_vein_of_the_game_leads_to_another`, over every vein of the content.

## Completion notes

Mining a vein did two things more than bring its ore: it could uncover an ore never found yet, and
each try at it raised the chance of the next find. With both gone the harder ores came up to 13% later
and the easy ones filled the bank. So the chances at the face moved: the ores found before share 3%
and 4 points more with each try (were 8% and 0.3); an ore never found yet has three times the first
iron vein's chance (was three times its part), and comes before any vein of an ore found before. Else
the guide's tin could wait behind a second iron vein, for up to eight minutes.

`cargo run --release -p tarrowby-idle --example veins -- 300 16`, a player who mines on, before and
after (one who prospects is within 3% of it):

| | before | after |
| --- | --- | --- |
| Ore an hour, to 10 h / 50 h / 200 h / 300 h | 489 / 786 / 994 / 967 | 471 / 763 / 985 / 964 |
| Gold first found, hours (median) | 22.4 | 22.5 |
| Skyiron | 53.8 | 54.1 |
| Dawnsilver | 100.8 | 101.5 |
| Hollowgold | 213.7 | 217.2 |
| From an ore's level to its first vein (median) | under a minute | 0 to 8 minutes |

The wait that is left is the rest of the vein being mined when the level comes.

A player who came back to the rock for a new ore had to empty the iron vein left there first: the
guide's tin took a minute or two of nothing new. So work begun at the rock with a vein open looks for an
ore never found yet first, a few tries; a vein just found is mined at once as before.

The guide's opening, over 96 worlds, its first eleven minutes before the first upgrade:

| | before | without that | now |
| --- | --- | --- | --- |
| Minutes with nothing new, all worlds | 87 | 97 | 71 |
| Worlds with none | 36 | 22 | 40 |
| First upgrade asked for, seconds (median) | 609 | 611 | 624 |

A night of 8 hours at levels 5, 20, 50 and 80 brings 2 to 5% less ore than before, a third to nine tenths
more stone and the same skill, whether it begins at the rock or at a vein. Work never stops.
