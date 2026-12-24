---
id: "0530"
title: A creature may have a bought figure
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0502"]
nick_input: none
completed: 2026-12-23
---

# 0530 — A creature may have a bought figure

## Context

The creatures past the treeline are drawn by our scripts. Bought battlers are better
for some of them, and any of those must be easy to put back.

## Nick input

Decided (2026-12-23): put the study's human-made creatures in the fights, and keep a switch for each.

## Scope

**In:** `skin/figures.ron` (private) has a line a creature: `true` shows its bought figure,
`false` ours, in the fight, the lists and the bounties alike. Both are on the portraits'
sheet as `<id>` and `<id>.bought`, each with its face. A figure may be drawn at the
screen's own pixels, twice as fine as ours. Megatiles is credited, in builds that
have the sheet.

**Out (do not do):** a setting for the player; other creatures' figures.

## Acceptance criteria

- [x] One line changes a creature and its face, with nothing drawn again.
- [x] A creature named without both pictures stops the game's checks, and says which.
- [x] The asset registry and the credits name the packs.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `skin/art.rs`: `a_creature_goes_back_to_our_figure_by_one_line`.

## Completion notes

The rules and the content know nothing of it: it is the look's.
