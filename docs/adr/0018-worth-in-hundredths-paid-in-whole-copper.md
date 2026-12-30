# ADR-0018: A thing's worth is counted in hundredths, and paid in whole copper

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related tickets:** 0719

## Context

Every price in the game goes to a hundredth of what it was. Copper, silver and
gold stay and there is no smaller coin, so many goods are now worth less than a
copper, a nail far less. What is cheap is to sell only in
bundles, each for whole copper, and making a bundle is a step of its own. The
rules have no floats, a purse is a whole number in every save, and a save from
before must not have its money divided twice.

## Decision

1. Two units. `Worth` is hundredths of a copper: the value of an item, the price
   of an offer, what a patient or a casket holds. `Coins` is whole copper: a
   purse, a payment, a report. Only `Worth::copper` (down), `copper_up` and
   `copper_near` go from one to the other.
2. Content writes `Worth` with two decimals (`"0.15c"`) or as a count of
   hundredths (`"{m.worth*5}%c"`). Any other form but `"0"` is an error, so an
   amount of the old scale can't come back in a merge.
3. What is sold together is added up in thousandths of a hundredth and floored
   once (`trade::Goods`). A buyer pays up to the next copper, for a pack that the
   build sizes to come to whole copper (`shop::packs`).
4. Whether a thing is cheap, and how many go in a bundle, is by its kind, rarity
   and quality (`trade::cheap`, `Goods::bundle`), never by a bonus to prices.
   What it pays is by the prices when it is sold.
5. A bundle is state of the bank: `Bank::bundles` holds, by stack key, piles of
   one size with their very units in them. Nothing that asks the bank for goods
   sees them. Breaking one up puts the same units back.
6. Small pay that isn't goods (patients, caskets) is paid a copper as often as its
   part of one is large, from the seeded randomness.
7. Saves are version 3. The step from 2 divides the purse and the report of a
   time away by a hundred, rounded up. Every save written after says 3, so the
   step can't meet the same money again. Bundles are saved beside the stacks, and
   the units of one whose item is gone or now stacks otherwise are read as loose.

## Consequences

- A screen shows a `Worth` with its decimals or asks what a sale pays
  (`bank_cmd::sale_of`, `bundle::Offer::pays`); it never divides one itself.
- A sale of one cheap thing is refused (`bundle::REFUSED_LOOSE`), so a bot or a
  test that sells one by one makes bundles first or uses dearer goods
  (`fixtures::dear`).
- Older builds refuse a save of version 3.
- Amounts in code, `play.ron`, `balance/` and the texts are not read by the
  content build: nothing refuses an old one there.
- The game's test `prices` holds the bundle sizes that were decided, and that
  nothing a shop offers sells back for a gain.

## Alternatives considered

- **A smaller coin.** Decided against for the game.
- **The purse in hundredths, shown rounded.** A price that looks affordable
  wouldn't be, and a sale would add coins nobody sees.
- **Flooring each unit.** Whatever is worth less than a copper would bring
  nothing.
- **Paying whatever a heap comes to, with no bundles.** A nail sold by mistake
  would bring nothing, and the step of making a bundle is part of the design.
- **A bundle as an item of its own.** Every item, quality and rarity would need
  one, and breaking it up would lose the units' own qualities.
- **Finding out by its amounts whether a save is old.** A poor player's old purse
  looks like a rich one's new one. The version says it.
