---
id: "0714"
title: Herb picking is Foraging work, on its own tab
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0714 — Herb picking is Foraging work, on its own tab

## Context

Herb picking had one tab on the Foraging page and a level of its own, as Stone cutting had
on the Masonry page until ticket 0696.

## Nick input

Decided (2026-12-25): Foraging and Herb picking become one skill, and the tabs stay separate.

## Scope

**In:** the skill goes. Its eighteen herbs use and train Foraging, on the Herbs tab, with
their places, levels and the sickle as before. An old save keeps the higher of the two
levels, once, and the hours, familiarity, collection, sickle, lessons and pet of both. What
the herbs teach is set anew.

**Out (do not do):** new herbs or places; new prices; other levels.

## Acceptance criteria

- [x] Everything a player could do is still open to them, whichever skill was ahead.
- [x] An old save keeps the best of both, and the same when it is loaded again.
- [x] Work under way, waiting or away goes on.
- [x] Neither tab is the short way up, and neither is a waste.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/herbs.rs`; `crates/game/tests/ladders.rs`; `crates/game/tests/it/news.rs`.

## Completion notes

No herb or place opens at another level. What opened by Herb picking elsewhere opens by
Foraging at the same number: string at 5, nettle salve at 6, nettle thread, with the
spindle and the flat iron, at 9. The two ladders lie between each other's steps: at most
two open at one level, and never more than eight levels pass without one.

The herbs taught less than the places, because a good sickle makes them quick and easy. A
herb's base gain is 0.06 now (foxglove 0.065, saffron and candlewort 0.07), from 0.05; the
places keep 0.05. The median of eleven test players, in hours:

| | 30 | 50 | 70 | 80 | 90 |
|---|---|---|---|---|---|
| Before: Foraging alone | 2 | 9 | 27 | 43 | 81 |
| Before: Herb picking alone | 3 | 12 | 31 | 55 | 114 |
| Now: the places alone (seven players) | 3 | 10 | 27 | 43 | 81 |
| Now: the herbs alone | 2 | 10 | 26 | 45 | 86 |
| Now: whichever teaches more | 2 | 8 | 25 | 39 | 75 |
| Now, with the herbs left at 0.05 (seven players) | 3 | 10 | 27 | 43 | 80 |

The clothes that helped both skills, and the road to the meadows, help Foraging once. Herbs
trained Attunement and Finesse, and gave Foraging a fifth of their gain; they train what
Foraging does now, Endurance and Attunement. The pet of Herb picking stays with who has it,
helps Foraging until Foraging's own comes, and comes to nobody new.
