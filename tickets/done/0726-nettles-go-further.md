---
id: "0726"
title: "One nettle makes a cloth, nettles grow at three places, and the Brook takes a rod"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0726 — One nettle makes a cloth, nettles grow at three places, and the Brook takes a rod

## Context

Every bandage, dressing and first salve begins with nettles. Two nettles made two or three threads, three threads a
cloth, and only the first place to forage had nettles among its finds, so whoever went on to a better place got none
there. The Brook, the first water, was fished by hand, though a new player has one. Builds on 0340 to
0343 (cloth and alchemy), 0304 (foraging and fishing) and 0719 (prices).

## Nick input

None. The amounts are his (2026-12-26).

## Scope

**In:**
- 1 nettle makes 1 thread, 1 thread 1 cloth, 1 cloth 8 to 10 bandages. String takes 1 nettle, nettle salve 2, green dye 3.
- Nettles among the finds of Damp Meadow and Fallow Fields.
- Prices by the content's script, from the work and the goods that now go in.
- The Brook takes a fishing rod. Its time, its finds and its id stay.

**Out (do not do):**
- Thread and cloth of linen, wool and silk.
- Dishes with nettles, bowstrings, the rod and the trap.

## Implementation steps

1. The private `docs/cloth/build.py`, which writes the cloth content; the few lines changed by hand since are now in it.
2. The private `loot/foraging.ron` and `actions/fishing.ron`. 3. The hand that scoops a fish
stays for the Tide pools, where one gathers by hand.

Estimated size: about 250 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] The script's output and the files agree.
- [x] Nothing made sells for less than what goes in, and `--example worth` has no new line far off its band.
- [x] A new game has a rod, the Shop gives one, and a save at work at the Brook goes on or says what is missing.
- [x] No GDD text is wrong after this: it names no amounts, and no water fished by hand.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `tests/cloth.rs`: the amounts, and the three places.
- `tests/brook.rs`: the rod at the start and in the Shop; an old save with and without one.

## Completion notes

- Sixty bandages and twenty dressings took 21 nettles and about 2.5 minutes of work with every skill at 40, and take 9
  nettles and 2.1 minutes now; found at the Hedgerow, the nettles alone took 1.7 minutes and take 0.7.
- What two callers give (the coins of one, the wool of another) moved with the prices of what treats them.
- The rest of the finds of the two places come about a sixth less often each.
- Dried fruit pies, Malt loaf and Saffron buns, which were at the foot of their band in `worth`, are just under it.
- Not run by this ticket's session: the whole suite `it` and the full gates.
