---
id: "0528"
title: "One plain word for each thing, and a guide that says what to do"
type: polish
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0528 — One plain word for each thing, and a guide that says what to do

## Context

The audit of 2026-12-22 read every line of the game's text. Repairing had six
names; a creature was also a foe; refusals were half fragments and half
sentences; some lines were quips or bad English. The guide asked for a break when
it waited for a level, said its two upgrading lines the wrong way round, and gave
no instruction for the pine and the tin.

## Nick input

None: his rules for the game's words are in `docs/design/naming.md` §5, and his
"combine repair and imp" is why the word is repair. The words are the agent's and
his to change.

## Scope

**In:** `files/en.ron`, and the code that fills its lines: item names in lower
case inside a line, the hints of the Arms, Tools, Character and Combat pages, the
forecast on the Upgrade tab, the guide.

**Out (do not do):** the save, the away report and the notices of what was gained,
which other tickets of the audit change.

## Acceptance criteria

- [x] One word for one thing (naming.md §5 has the list).
- [x] Every refusal is a sentence that can stand alone.
- [x] Each goal of the guide says what to do and where, and is met by doing it.
- [x] A goal that waits for a level says which, and what to do until then.
- [x] Nothing is cut short or drawn over at 1280 by 720.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- The guide's goal before upgrading is "Reach Blacksmithing 5". Out of iron, it
  sends the player for a batch of ore and lumps, not for one at a time.
- The combat column beside the portrait is narrow: it says Hit, Damage, Speed,
  Block and Flee at.
- `it/names.rs` fails on a refusal that starts with a small letter.
