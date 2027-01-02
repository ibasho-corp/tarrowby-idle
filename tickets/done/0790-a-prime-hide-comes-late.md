---
id: "0790"
title: "A prime hide comes late"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0784", "0785", "0786", "0788"]
nick_input: done
completed: 2027-01-01
---

# 0790 — A prime hide comes late

## Context

All eight trails of Tracking ended in a prime hide, so a thing that is Rare for certain could be had from level 1. The
pure lump, the same for metal, comes from Prospecting 92.

## Nick input

Decided: all three sure materials have a level gate like the pure lump's, each by something special that opens at 92.
The numbers are ours, to tune.

## Scope

**In:**
- An action's `trail` is `(signs, leaves, count)`.
- A ninth trail, the champion stag's, at Tracking 92, is the only one that ends in a prime hide.
- The eight others end in a stack of ordinary hides after 20 to 40 minutes.
- Ordinary hides at a trail's end are sold, banked or held as other gathered things are. No card tells of them.
- The Rare Items page shows a prime hide with a padlock and "Needs Tracking 92" until the trail opens.
- A card counts "Trails finished". The source link of ordinary hides still goes to the hunt.

**Out (do not do):**
- Ancient trees and the clear heartwood (a ticket of its own).
- Any price.

## Acceptance criteria

- [x] One trail ends in a prime hide, in about 8 hours at 92 and less at 99.
- [x] A trail that got shorter ends at the next sign in an old save, and prime hides held keep working.
- [x] A full bank loses nothing that other gathering would keep.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/rules/tests/trail.rs`: the stack, a full bank, and a save with more signs than the trail has.
- `crates/game/tests/trails.rs`: the time of each trail, and the ninth one's lock.
- `crates/game/tests/almanac_rares.rs`: the padlock on the Rare Items page and on the prime hide's.

## Completion notes

- The stacks and the small finds were tuned by measurement: `cargo run -p tarrowby-idle --example worth -- trails`
  (levels may follow). "Worked" is the dearest of the hides sold as they are, scraped or tanned, with the time of that
  work, and the small finds. "Middle" is the middle one of the five gathering skills, copper an hour. "Hunt" is the
  trail's own animal, or the nearest one that leaves such a hide, with the time to cut it up; "best hunt" is the most
  any open hunt brings of that hide.

| Trail | Level | Hides/h | Raw c/h | Worked c/h | woodcutting | mining | digging | foraging | fishing | Middle | Raw/middle | Worked/middle | Hunt | Hides/h | Best hunt |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| wild boar | 1 | 13.3 | 0.2 | 0.2 | 0.4 | 0.3 | 0.8 | 0.4 | 0.6 | 0.4 | 0.55 | 0.55 | - | - | - |
| wild boar | 9 | 19.3 | 0.6 | 0.7 | 1.0 | 0.7 | 1.7 | 1.4 | 1.4 | 1.4 | 0.44 | 0.51 | wild boar | 25.7 | 25.7 |
| black wolf | 12 | 15.4 | 0.9 | 1.0 | 1.4 | 1.0 | 2.4 | 1.9 | 1.8 | 1.8 | 0.52 | 0.58 | brown bear | 27.5 | 27.5 |
| black wolf | 20 | 22.4 | 1.8 | 2.4 | 2.4 | 1.9 | 4.9 | 3.8 | 3.3 | 3.3 | 0.56 | 0.71 | red deer | 32.2 | 32.2 |
| red deer | 24 | 18.1 | 2.7 | 3.2 | 3.2 | 3.3 | 6.5 | 5.6 | 4.3 | 4.3 | 0.63 | 0.75 | red deer | 36.2 | 36.2 |
| red deer | 32 | 26.3 | 5.0 | 5.9 | 6.1 | 6.9 | 11.6 | 9.8 | 10.2 | 9.8 | 0.51 | 0.60 | red deer | 44.6 | 46.7 |
| lynx | 36 | 21.1 | 7.3 | 8.0 | 8.0 | 8.9 | 14.6 | 12.1 | 13.8 | 12.1 | 0.60 | 0.66 | honey bear | 52.6 | 52.6 |
| lynx | 44 | 30.8 | 12.6 | 13.6 | 14.8 | 19.4 | 27.6 | 23.2 | 35.7 | 23.2 | 0.54 | 0.59 | cliff ram | 54.1 | 61.5 |
| bog ox | 48 | 17.6 | 17.6 | 17.6 | 20.4 | 25.4 | 43.7 | 29.8 | 48.6 | 29.8 | 0.59 | 0.59 | bog ox | 27.9 | 39.2 |
| bog ox | 56 | 26.0 | 31.2 | 31.2 | 39.7 | 51.1 | 77.0 | 55.1 | 82.2 | 55.1 | 0.57 | 0.57 | bog ox | 29.1 | 50.5 |
| cliff ram | 60 | 29.7 | 44.0 | 44.0 | 59.8 | 70.0 | 125.9 | 92.4 | 103.8 | 92.4 | 0.48 | 0.48 | cairnback | 55.3 | 55.3 |
| cliff ram | 68 | 41.2 | 80.0 | 80.0 | 97.7 | 168.1 | 233.6 | 148.1 | 197.6 | 168.1 | 0.48 | 0.48 | cairnback | 73.1 | 73.1 |
| snow cat | 72 | 47.5 | 107.9 | 183.4 | 119.9 | 210.3 | 280.4 | 177.6 | 259.0 | 210.3 | 0.51 | 0.87 | stonehusk | 80.3 | 80.3 |
| snow cat | 80 | 65.2 | 188.3 | 345.0 | 216.5 | 345.6 | 491.5 | 436.4 | 562.9 | 436.4 | 0.43 | 0.79 | stonehusk | 103.7 | 103.7 |
| split stag | 84 | 75.8 | 234.9 | 433.2 | 252.0 | 449.4 | 847.7 | 511.5 | 677.6 | 511.5 | 0.46 | 0.85 | stonehusk | 121.2 | 121.2 |
| split stag | 92 | 103.9 | 333.5 | 650.2 | 392.3 | 712.3 | 1083.1 | 918.7 | 901.3 | 901.3 | 0.37 | 0.72 | stonehusk | 152.2 | 152.2 |

- Before, the trails paid 0.04 to 0.24 of the middle skill with the hides sold as they are. Now the best one pays 0.44
  to 1.01 of it, worked, at every level from 1 to 99. At level 1 no corpse can be cut up, so there is no hunt.
- Where pay and hunt clashed the hunt won: a stack of hides alone can't pay as gathering does without beating the hunt.
  So the small finds carry the rest: garnets, truffles, amber, topaz, great antlers, pale fur and sunder shards. The
  bog ox's stack went down, for it beat the hunt of bog oxen. Between the levels of the table a few easy trails bring
  more of their hide than their own animal does, which is a small one by then, but not more than the best hunt.
- The champion's trail has the same small finds as the split stag's or better: it had fewer.
- Tracking's exception in `balance/targets.ron` is out; it passes the limit at every level the check looks at. The
  one in `crates/game/tests/ladders.rs` is out too: the ninth trail ended that stretch.
- The champion's trail, played 20 times in a row: from 92 the first took 8.9 hours and the first four 7.9 on average; at
  99 the first took 6.9 and all 20 took 6.3 on average. Its 690 signs stay.
- A full bank holds a stack as one kind, whatever its size. No gathering has Auto-Sell, and the trails are no exception.
- The champion's card shows the great antlers, which are the game's own picture. There is no other stag.
- The gallery's `sure-card` and `sure-away` followed the first trail, which ends in ordinary hides now, so
  `finds::a_card_holds_its_buttons` had no card. They follow the champion's trail at 99, with the new tools' channel
  `cheat_skill_99`. The test waits as long as the work's luck asks for, and checks that the card is the prime hide's.
  The game was right: a prime hide found has its card.
