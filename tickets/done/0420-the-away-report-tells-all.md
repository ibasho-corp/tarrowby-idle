---
id: "0420"
title: The away report tells all of a time away, and leads on
type: bug
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0420 — The away report tells all of a time away, and leads on

## Context

The audit of 2026-12-22 (a returning player, a newcomer, a comfort check and a
code review) read every state of the "While you were away" card. Crates and tools
made were only counted, a fight with no kill said "Nothing was running", three
days away said "Worked the whole time", large items were drawn over the button,
one stray click lost the only account of the night, and nothing led on from "the
bank is full".

## Nick input

`None.`

## Scope

**In:** what the report holds (`rules::away`), its card, the short gap's toasts,
the log's way back to it, the page a load opens on.

**Out (do not do):** a fight that goes on after a retreat (the rules'), a list of
work to come (0430).

## Acceptance criteria

- [x] Things that don't stack are listed with what came in, with their quality.
- [x] A fight is named by its foe, killed or not; an upgrade by its thing.
- [x] Work cut short by the most time that counts says for how long it went on.
- [x] The card never paints over its buttons, and rows that show +0.00 are gone.
- [x] A card closed or replaced unread can be read: from the Log, or joined.
- [x] Work that stopped has a button for what to do about it.
- [x] A gap of a minute to five tells of levels, a full bank and what stopped.
- [x] The GDD needs no change: the card is as it describes, and is now in the Log.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `rules::away` (two reports join, single things by item), `shell::modal`
  (each case above), `skin::glyph::modal` (large things fit).
- Integration: `tests/it/modal.rs`, `tests/it/upgrade.rs`, `tests/it/kitchen.rs`.

## Completion notes

- `AwayReport` gained the fight under way at its start, the things made by item,
  and what got too worn with nothing to bring it back. An open run in an older
  save reads without them.
- "Out of" is one phrase now, for one item or any of a kind ("out of bait").
- `cheat_away_3d` shows a gap far past the limit in the gallery.
- Changed 2026-12-23 (demo 15): gathering, a walk or a cast with no room for one
  find leaves it behind and goes on; it stops only when nothing it gives has
  room. Said once on screen and in the log. The report lists how many of each thing were
  left, also by a fight, in place of how many kills left some (`rules/tests/finds.rs`).
