---
id: "0415"
title: "Using rare material on the workbench"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0234"]
nick_input: none
completed: 2026-12-23
---

# 0415 — Using rare material on the workbench

## Context

0234's command needs a place on screen.

## Nick input

None. The agent's defaults, his to change, are the questions at the end of
`docs/design/quality.md` §7.

## Scope

**In:** the trays beside Start with the odds, the lesson and the quality; Make one; Use it in
the bank and on the card, with the list of recipes.

**Out (do not do):** the kitchen's Discover tab.

## Acceptance criteria

- [x] With no rare thing held the sheet is as it was.
- [x] The odds shown are the plan's.
- [x] Another recipe clears the choice.
- [x] A rare log goes from its card to the saw by four clicks.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/game/tests/it/finds.rs`; pictures by `scripts/gallery.sh` (`rare-*`, `find-*`).

## Completion notes

Four kinds have room; those chosen come first, then the best.
