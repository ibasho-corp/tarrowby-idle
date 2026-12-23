# ADR-0015: One ground for the systems to come

- **Status:** Accepted
- **Date:** 2026-12-22
- **Related tickets:** 0309

## Context

Fourteen pieces of the game are built at the same time: rarity, pets, metal,
wood, combat areas, fires and clay, cloth, the shrine, the farm, the ranch,
roads, ghosts, tales and ruins. Each wrote down what it needs, and several
needed the same thing under different names: a list of bonuses, a thing built
piece by piece, work that goes on by itself for hours, a short job that goes
back to the long one, slots for what is worn, a count of what was done. Built
twice, they would not add up, and joining them would be a rewrite.

## Decision

1. **One list of lasting bonuses**, `mods::lasting`. A system chains its own
   modifiers there, one line, and folds none itself. The characteristics stay
   apart, as they act before an action's shortest time.
2. **"2% faster" means 2% more jobs an hour.** The shares of all bonuses are
   added, and the time is divided by one plus their sum. So a bonus is worth
   the same whatever else the player has, and no limit has to cut any off.
   What slows work multiplies the time.
3. **Projects** are built piece by piece by a `Build` action, and a station is
   a project of a grade. **Loads** burn in a station's rooms by themselves:
   kilns, charcoal piles, tanning pits and jars are rows, not systems.
4. **An errand** is work started `Until::Due`. When it is over the character
   goes back to what it took the place of.
5. **`records`** is the one count of things that came in, kills and named
   deeds.
6. A system that isn't built yet has its file, its place in the world, its
   command, its event and its clock already, all empty. An empty part is left
   out of the hash and the save, so old saves load as the worlds they were.
7. The skill curve (`headroom`) is set once, for skills with work at every
   level. A system tunes its rows, never the curve.

## Consequences

- `d[3]` of a completion now says whether it brings double or gives its
  materials back. No draw was added, so luck runs as it did.
- A skill with little work is slower past level 30 than before, until its
  other rows are in.
- The time loop asks twelve systems for their next event in place of eight;
  the empty ones cost a function call.
