---
id: "0628"
title: Plain ground in the yard where nothing is begun
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0628 — Plain ground in the yard where nothing is begun

## Context

The yard (0625) showed what could be built next as a dashed outline on the grass.
Nick, on that line of the plan: "dont super like this part".

## Nick input

None. His note is the decision.

## Scope

**In:** the outlines are gone, with their pictures, their hits and their part of the
content's check. The list on the left says what can be built.

**Out:** the scaffold of what is begun, and the drop into place.

## Acceptance criteria

- [x] A yard shows what stands and what is begun, and nothing else can be clicked.
- [x] What is begun can still be pointed at, by its scaffold.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/yard.rs`: `nothing_shows_in_the_yard_before_it_is_begun`.

## Completion notes

`YardThing::next` holds only what is begun. The land was painted whole under the
outlines, so the empty places needed no new picture.
