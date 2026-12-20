# ADR-0006: Content is data, with dense ids in the rules and string ids outside them

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0203, 0301

## Context

The game has about 130 skills, hundreds of items and recipes, and its real
tables live in the private repository while the public one holds
stand-ins. Content must be editable without Rust, checked with clear
errors, and safe for saves across content versions. The engine has no row
ids or row references for data files yet (proposal P7, engine 2516).
([`docs/architecture.md`](../architecture.md) §6, §11.)

## Decision

1. Every `files/content/**.ron` is a `Pack` (all kinds optional), merged
   in path order, with material templates (`{m}`); the private
   repository replaces public stand-ins path for path.
2. `Content::build` resolves string ids to dense `u16` ids and reports
   every problem with file and line (references, cycles, reachability,
   text keys, the source MMO's proper nouns); saves, commands written to
   disk and text keys use string ids.
3. Rust never names a skill, item, creature or number; a new skill is a
   data change, a new kind of mechanic is a code change.

## Consequences

- Content tickets touch only RON and run in parallel.
- Dense ids are valid only for one built `Content`; saves must convert
  (ADR-0007).
- Validation must grow with each new kind (one call line per kind).

## Alternatives considered

- **Content in Rust** — every recipe a code change; no private overlay.
- **One file per kind** — content tickets collide on the same files.
