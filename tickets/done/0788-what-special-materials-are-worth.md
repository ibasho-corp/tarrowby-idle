---
id: "0788"
title: "What special materials are worth"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0778", "0782", "0783", "0784"]
nick_input: none
completed: 2027-01-01
---

# 0788 — What special materials are worth

## Context

Three sure materials make one thing Rare or better for certain: the prime hide, the pure lump and the clear
heartwood. Nothing measured what that is worth beside plain work, or said when it is too much.

## Nick input

None. The limit of 85% is ours, to tune.

## Scope

**In:**
- `--example worth -- spread` prints, for each material and level, the hours for one at the best pace, its dearest
  use, what that sells for on average over the tiers, and its share of the best work.
- A test holds that share under `sure` in `balance/targets.ron`. The remedy is a longer wait, never a lower price.
- The ranking counts a trail's prime hide as the thing it makes Rare. Tracking has pace rows like other skills.
- The wait for a lucky moment stands still on a trail (private files), as it does on a search.
- `docs/design/economy.md` §2 and `docs/design/quality.md` §7.

**Out (do not do):**
- Any price, and the waits for the materials: none passes the limit.
- What Tracking earns, and how fast it is learned (see the notes).

## Acceptance criteria

- [x] The test fails when the dearest use of a material passes the limit, and names the material, level and use.
- [x] No lucky moment is lost on a trail.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/game/tests/prices.rs`: the limit, at the levels of the rule, at 99 and where pure seams begin.
- `crates/game/tests/trails.rs`: a lucky moment waits until the trail is left.

## Completion notes

- The largest share is the pure lump's: a sky steel mail shirt, 20% of the best work at 99. The ore mined on the way is
  not in that. The prime hide reaches 12% at 75, the clear heartwood 7% at 90.
- The best pace is quicker than the hours of tickets 0782 and 0784, which count a character without good attributes or
  on the hardest trail: about 4.6 hours for a lump at 99, and 2.5 for a hide, on an easier trail.
- What has no cost in the ranking (ordinary heartwood, a great beast's loot) counts at its price.
- With the hide counted, Tracking earns 14c an hour at 50, 117c at 75 and 199c at 90: a tenth, an eighth and a
  fourteenth of the best work. So it keeps its exception in `balance/targets.ron`, with a new reason.
- A lucky moment came on a trail before, and was lost whenever the try found nothing: 44 to 80 of 100 successes.
- `every_kind_of_work_can_give_a_rare_thing` lets trails opt out beside searches and the grove's round.
- By the bots, Tracking reaches 50 in 7.6 hours and 70 in 20, quicker than the rows' 10 and 27. Foraging, which has no
  rows, is about as quick.
