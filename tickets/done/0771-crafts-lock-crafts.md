---
id: "0771"
title: "A craft is locked by crafts, not by gathering"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0771 — A craft is locked by crafts, not by gathering

## Context

Pine and oak planks asked for Woodcutting, the other woods for Carpentry (tickets 0768, 0769). Woodcutting says
where a wood is felled; one that was bought or found may be sawn by who has the Carpentry. Ticket 0747 has the
rule that nothing opens before its parts, which stays.

## Nick input

None. The rule is decided: choosing a log for planks is a carpentry task.

## Scope

**In:**
- Pine and oak planks open at Carpentry 5 and 15.
- Every other recipe of a workbench that is plainly the same.
- A test that no such recipe is locked by a gathering skill, but for those it names.

**Out (do not do):**
- Recipes whose trade would lose its first work, or get a gap in its ladder.

## Implementation steps

1. The levels in the content's files, public and private.
2. The test in `crates/game/tests/ladders.rs`, and `docs/design/skills.md` §4.

Estimated size: about 250 changed lines.

## Acceptance criteria

- [x] The window "Which log" reads in one order, all by Carpentry.
- [x] Nothing opens before its parts, nor far too late.
- [x] An old save at work it may no longer start goes on sensibly.
- [x] The ticket changes no game system: the design document stays true.

## Tests required

- Integration (`crates/game/tests/ladders.rs`): the locks of every recipe; an old save that saws oak.
- Integration (`crates/game/tests/it/one_of.rs`): the levels in the window.

## Completion notes

- Changed: pine and oak planks; smelting iron, copper, zinc, lead, silver, dawnsilver and hollowgold (Smithing at
  the ore's level); resin, tarred cord and oars for boats (Carpentry, as the trade itself; the sail with them).
- An old save that saws oak with too little Carpentry finishes the attempt in work, then goes back to its last
  gathering. It loses nothing.
- Left as they were, and named in the test with a reason: first works of a trade, early steps of a ladder, tin (the
  guide has it smelted early, and Smithing 5 held up a new player's first tool), and gold, rose gold, skyiron and
  sky steel (Smithing would go too long with nothing new).
