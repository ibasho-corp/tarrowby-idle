# ADR-0010: The title is one variable; the source MMO's and Melvor's names are renamed

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0007, 0113, 0203

## Context

Nick said the working title will not be the final one. The source MMO's
name is a trademark, and its invented proper nouns belong to its owner;
Melvor Idle is a UX reference only (AGENTS.md rules 13–15, ADR-0002).
([`docs/architecture.md`](../architecture.md) §16.)

## Decision

1. The player-facing title is `shuyi.ron`'s `app.name` (with `web.title`,
   kept equal by a test); text writes `{game}`; `app.id` and
   `app.storage` are fixed before any build is handed out (0113, 0007).
2. The source MMO's proper nouns (deities, kingdoms, servers, moon
   metals, uniques, spells, meditation paths, coined system names) and
   Melvor's names never ship; a test builds the content refusing the list in
   `crates/game/tests/deny.ron`; our names are Spark, Rested, Talent, Familiarity, Homestead and
   the renamed characteristics (Might, Endurance, Finesse, Reason,
   Quickness, Resolve, Attunement; Brawn, Craft, Spirit).
3. Wurmpedia-derived and player-sheet data go to the private repository
   only, through `examples/import.rs`; structure may follow a source,
   every name, number and combination is our own.

## Consequences

- Renaming the game is a one-line change; a test guards it.
- The content of both repositories is tested against the one list.
- The public repository holds only invented stand-in numbers.

- 2026-12-21: Nick chose "Tarrowby Idle"; the id and storage are
  `com.ibasho.tarrowby` and `tarrowby`, final from here (0007, 0113).
- 2026-12-22 (ticket 0223): the deny list is a test's file, not one of the
  game's files, so it isn't in the package. A `deny` list in a content file is refused, and a
  test finds the source game's or Melvor's name in any shipped file,
  comments too. A credit a data file needs goes in the private
  repository's `docs/research/sources-of-numbers.md`.

## Alternatives considered

- **The title as a constant in Rust** — leaks into code and text.
- **A manual review for names** — misses things; validation doesn't.
