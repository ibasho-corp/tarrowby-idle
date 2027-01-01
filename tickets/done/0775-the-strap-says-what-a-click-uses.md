---
id: "0775"
title: "The strap of rare material says what a click uses"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---


# 0775 — The strap of rare material says what a click uses

## Context

Beside Start, the strap of rare material (tickets 0414 and 0415) said "Click one to use it", which doesn't say what
"one" is.

## Nick input

None left: the words asked for were like "Click to use a rare lump".

## Scope

**In:**
- With one tray the strap names the thing: "Click to use 1 × rare iron lump". With more, "Click to use a rare material".
- The hint over a tray names its thing the same way, and says when a click takes it out.

**Out (do not do):**
- The line of chances once something is chosen.

## Implementation steps

1. `RareTray::says` in `crates/game/src/pages/rares.rs`, read by the strap and by `shell/hint.rs`.

Estimated size: about 120 changed lines.

## Acceptance criteria

- [x] The words read right for every thing, plural names too.
- [x] The longest names have room.
- [x] The ticket changes no game system.

## Tests required

- Integration (`crates/game/tests/it/finds.rs`): the words of one tray, of more, and the hints.
- Integration (`crates/game/tests/it/fits.rs`): the 40 longest names that can stand there, as a Masterwork.

## Completion notes

The count is written `1 ×`, as in what a recipe uses: "1 rare nettles" would be wrong, and no item says whether its
name is plural.
