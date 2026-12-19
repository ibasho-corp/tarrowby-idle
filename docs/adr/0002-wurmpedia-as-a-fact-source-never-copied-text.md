# ADR-0002: Wurmpedia as a fact source, never as copied text

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0100

## Context

The game takes the skills, items, materials, recipes and creatures of a
sandbox crafting MMO and turns them into an idle game. The deepest record
of those is Wurmpedia (wurmpedia.com), a wiki written by that game's
players, plus spreadsheets players made (a data-mined cooking recipe list,
among others). Wurmpedia's text belongs to its contributors and is
licensed only to the MMO's owners; the spreadsheets belong to their
authors. The MMO's own invented names (gods, kingdoms, servers, moon
metals, unique creatures, spells) and its name are its owner's, and the
name is a trademark. The site also protects itself from bots.

## Decision

- **Facts, in our own words.** Research reads Wurmpedia and player sheets
  for facts (which skills exist, what an item is made from, a parent and
  child skill, rough timings), and the game's data and text state those
  facts in our own words and our own numbers. No prose, table layout,
  image or icon is copied, and no sheet is committed or shipped.
- **Name the source.** A data file or research note written from a page
  names that page (its title or URL) in a comment or in the research
  notes, so a later reader can check the fact and see it was rewritten.
- **Rename the owner's inventions.** Every invented proper noun is
  renamed to an original; generic words (iron, carpentry, a wolf) stay.
  The word "Wurm" never appears in shipped text or asset names.
- **Polite access.** Never more than one page every several seconds, an
  honest client name, and never around the site's bot protection (no
  CAPTCHA solving, no rotating clients). Research notes live in the
  private repository (`private/docs/`), never in this public one.
- **Balance is ours.** Numbers are tuned for an idle game (ticket blocks
  `06xx`), not copied from the MMO.

## Consequences

- The game can be as deep as its source without copying it; a content
  ticket costs a rewrite and a source line per fact.
- A reviewer (a test, CodeRabbit, Nick) can trace any fact to its page.
- Some facts will be wrong or out of date in the wiki; the game's numbers
  are its own anyway.

## Alternatives considered

- **Import the wiki's tables directly** — lost: the text isn't licensed to
  us, and copied tables bring the owner's names with them.
- **Use only general knowledge** — lost: the depth of the source's skill
  tree is the point of the game.
- **Ask the wiki's maintainers for a license** — possible later, and
  Nick's call; nothing here waits on it.
