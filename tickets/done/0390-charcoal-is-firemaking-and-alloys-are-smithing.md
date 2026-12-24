---
id: "0390"
title: Charcoal is Firemaking work and alloys are Smithing
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0390 — Charcoal is Firemaking work and alloys are Smithing

## Context

Played in early demo 15 (`docs/design/skills.md` §5.1). Charcoal burning and
Metallurgy each had one tab of a page and no idea of their own.

## Nick input

Decided (2026-12-23). Charcoal burning: "this is probably one of those useless
flavor skills we should discard like yoyoing". Metallurgy: "make it part of
generic smithing skill or whatever the process for turning iron ore to lump is".

## Scope

**In:** both skills go. Charcoal, tar, pitch, briquettes and the piles are Firemaking
work on the Charcoal tab, on its one ladder; alloys are Smithing work on the
Smelt tab at the levels they had, bronze at Smithing 5. Jewelry making is under
Smithing and opens at Smithing 8. Leather aprons, smelters, icons and bots follow.

**Out (do not do):** new fuels or metals.

## Acceptance criteria

- [x] Nothing of either ladder opens later than its old level did.
- [x] An old save keeps the higher level (0391).
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/smithy.rs`, `crates/rules/tests/saves/main.rs`.

## Completion notes

Every good of Charcoal burning is a fuel or goes into something, so none was
cut. Firemaking alone reaches 50 in the time its target asks.
