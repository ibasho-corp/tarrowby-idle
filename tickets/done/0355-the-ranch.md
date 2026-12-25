---
id: "0355"
title: The ranch
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-23
---

# 0355 — The ranch

## Context

Eggs, milk, wool and feathers were bought or found; nothing gave them. Livestock,
Milking and Taming were three empty skills with one page between them.

## Nick input

None. The defaults and the open questions are in `docs/design/ranch.md` §9.

## Scope

**In:** one skill, Ranching, in place of the three, old saves keeping the
highest; pens built and widened; eight kinds of animal with a sex, a coat, three
numbers and traits; stores that fill live and away, hay and troughs; the rounds, which
go back to the work before; milking, shearing, care and hay as work; breeding with what
the young may be shown first; the herd book; the Pens tab with a drawing of every animal.

**Out (do not do):** butchering farm animals, renaming, a button that pairs by itself.

## Acceptance criteria

- [x] Any split of the time, live or away, gives one ranch.
- [x] The rounds end however good the animals are, and nothing without room is lost.
- [x] An animal that is kept, carrying or at work can't be sold; a sale takes two presses.
- [x] The stand-ins for wool and feathers are gone.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/ranch.rs`, `props/ranch.rs`: the rules and the time laws.
- `crates/game/tests/it/ranch.rs`: the page by the mouse; `going_on.rs`: the rounds and
  sold animals among all other work.

## Completion notes

A pen has no clock (`docs/architecture.md` §10.6): what is in a store is worked out
from the time since it was settled.
