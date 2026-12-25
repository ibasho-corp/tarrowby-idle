---
id: "0631"
title: All four coats give a bonus
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0355"]
nick_input: none
completed: 2026-12-24
---

# 0631 — All four coats give a bonus

## Context

The herd book kept the coats owned of each kind, and nothing read it.

## Nick input

None: asked for after demo 17 (`docs/design/ranch.md` §5).

## Scope

**In:** a `set` for each kind, a source of the lasting bonuses once all four coats were owned: 3% more of
what the kind gives, harder blows of a beast, faster outdoor work for horses; an event for a coat first owned.

**Out (do not do):** a bonus for a part of a set.

## Acceptance criteria

- [x] A save that has all four coats of a kind has the bonus as it loads.
- [x] Live, away and any split of the time give the same ranch and the same report.
- [x] Every kind of the content has a set.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/coats.rs`: the bonuses, the event, an old save, live against away.
- `crates/game/tests/coats.rs`: a set for every kind.

## Completion notes

`Target::Gives` and `Target::Strikes` name one kind. Content can't write them: a species' `set`
makes them, so a store reads its own kind's set alone and not the whole list.
