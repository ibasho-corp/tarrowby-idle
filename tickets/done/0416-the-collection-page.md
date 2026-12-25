---
id: "0416"
title: "The Collection page, and the pet beside the work"
type: feature
milestone: M3 Depth
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0235"]
nick_input: none
completed: 2026-12-23
---

# 0416 — The Collection page, and the pet beside the work

## Context

The rules bring pets (0235). The player needs to see which came, which may still
come and where, and have one in sight (`docs/design/pets.md` §4).

## Nick input

None. The defaults are Q27 to Q30 of `docs/design/open-questions.md`.

## Scope

**In:** the page with its tabs of pets and of rare finds; the notice that it opened;
the pet in a page's head; the card, the sound, the Log's line and the away report's
row when one comes; the cheats, the scenarios and the gallery.

**Out (do not do):** the pictures (0518); tabs for things, creatures and progress.

## Acceptance criteria

- [x] The page shows after an hour of work, a pet or a find, and a notice says so once.
- [x] A click picks a pet, shows it, puts it away, or goes to a missing one's work.
- [x] One that comes has a card, after the away report if there is one; work goes on.
- [x] The pet covers nothing that can be clicked on any page.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

`crates/game/tests/it/collection.rs`; `play.ron`, four scenarios.

## Completion notes

The Finds tab reads what 0232 already kept. The pet moves by the look's clock alone:
no rule knows of it.
