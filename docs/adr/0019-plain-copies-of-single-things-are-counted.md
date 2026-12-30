# ADR-0019: Plain copies of single things are counted

- **Status:** Accepted
- **Date:** 2026-12-27
- **Related tickets:** 0722

## Context

Tools, weapons, gear and their single parts are kept one by one, for each has its
own quality, wear, lock and enchantments. They take no bank slot any more, so
nothing bounds how many a player keeps: a smith left at work makes thousands. A
cap was turned down. Each on its own, 100,000 of them would make the save and
every list as long.

## Decision

1. A thing with nothing to remember (at its best, not locked, never worn or
   changed) and in no use is a **plain copy**. `Singles` counts those: item and
   rarity, then quality to the hundredth, then how many. The size is bounded by
   the 10,001 qualities, whatever is made.
2. A plain copy has a number too, `address(item, rarity, quality)`, from
   `FIRST_COPY` (1 << 29) up. All alike have the same one, and it works in every
   command as the number of a thing of its own does. The two bits above belong to
   the screens (what a click is on).
3. What is done to a copy (locked, worn, put on, worked on) takes it out of the
   count first, under a new number of its own (`World::own`). At the end of each
   command, and of each pass of the time loop, what has nothing left to remember
   is counted again (`World::gather`). So numbers change; a page that holds one
   follows it (`pages/follow.rs`).
4. The one in use stays in use while it has lost less than a point of quality.
   Else each of a hundred alike would be worn a hair in its turn, and get a
   number and a tray of its own.
5. A save writes the counts as `copies`: the item's text id, the rarity, and the
   qualities as steps in base 32 with `*n` for how many.
6. The pages never walk the copies in a frame. `pages/alike.rs` works out what a
   tray comes to (its groups, worth, sales, bundles) once and keeps it until
   those copies change. It knows by `Singles::look`: the counts are behind an
   `Arc`, and a change moves them while a `Weak` of the old place is held.

## Consequences

- What a tray comes to costs a frame nothing, however many copies there are. Which
  copy is in use is asked for every kind there is, so `InUse` gathers the tools of
  a kind, the work clothes and the things at home once for all it is asked, and
  what the content alone decides is worked out with the content (`Uses`). Bundles
  are counted once until they change. A long Upgrade list has the words only of the
  rows in sight.
- With 100,000 copies every page's frame is within 4 ms and sorting or opening a
  tray within 16. Selling a tray of 10,000 takes 16.5 and bundling it 20, and an
  ordinary full bank's frame 2.7, which was 1.8 before copies were counted. The
  example `speed` measures them (`-- copies` for the rows with copies alone).
- A list that asks for the best copy of each kind (`Singles::of_items`) must ask for
  more where several count at once, as eight chests at home do.
- Counted or one by one, the same commands come to the same:
  `state/alike.rs` checks the two against each other.
- A test must find a thing again by item and quality after a command, or take it
  out with `World::own` before it changes it.
- Of things equally good, which one is used goes by what they are, never by their
  numbers, which counting changes (`singles::turn`): one with use on it, so the one in
  use stays in use; then a locked one; then the lower item; then the lower rarity; then
  the one worn most. It holds for tools, weapons, shields, bows, work clothes, beds and
  things at home. No more the one that was had first: a counted copy has no age.
- Upkeep that makes a thing as new to the step leaves one step of use on it. As new it
  would be one of its like at rest, and a locked one would be used in its place.
