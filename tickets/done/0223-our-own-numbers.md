---
id: "0223"
title: Our own numbers, and a clean package
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0517"]
nick_input: none
completed: 2026-12-22
---

# 0223 — Our own numbers, and a clean package

## Context

The game's files ship inside its package, comments and all. The list of
names the content may not use was one of them, and so were the source
comments of three data files. The list is for the tests, and the comments
are for whoever works on the data, so neither belongs in the package. In the
same pass, item weights, the characteristics' curves and groups, and some
combat numbers are set for this game.

## Nick input

None. The money and Rested (0224), the skill list (0222) and improving (0220)
have their own tickets.

## Scope

**In:**

- The list of refused names is a test's file (`crates/game/tests/deny.ron`),
  no longer one of the game's files; content files lose their `deny` field.
- The credits in `improve.ron`, `items/metal.ron` and `items/wood.ron` move,
  word for word, to the private `docs/research/sources-of-numbers.md`.
- 16 item weights of our own (and four crude tools' beside them).
- Characteristics: bonuses count from 10; the curves turn at 10 and 40;
  Finesse joins Reason and Quickness, and that group shows as Craft.
- Combat: a critical hit's default is ×1.6; the plans for Defensive (Fighting
  15) and Focus (a bar over 60 seconds, +15%) are ours.

**Out (do not do):** the skill list and links (0222), improving (0220), the
money and Rested (0224), the credits in the rules' comments and design notes.

## Acceptance criteria

- [x] No file that ships names either other game, in any case.
- [x] The content, public and private, holds none of the refused names.
- [x] A Windows release package holds none of the names on the list.
- [x] The bots' pace is about the same.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/names.rs`: every shipped file, and the content built
  against the list.

## Notes

- The four golden saves were written again (`print_fixtures`), as the tests'
  own content starts its characteristics at 10 now. `before_0212_resting.ron`
  is still a save from before, and loads.
- Bots, 10 tries of 7 days, before and after: the casual player's longest wait in
  the first day 19m00s and 19m00s; woodcutting 20 at 1h19m and 1h19m, 50 at
  8h58m and 8h59m, 70 at 1d04h and 1d01h (one check-in sooner, now 2 hours under
  its target's floor of 1d03h); mining 50 at 10h03m and 10h10m, 70 at 1d02h
  both.
- The exported Windows package was searched for every name on the list, in any
  case, with spaces or underscores: none. (The `.debug` file beside it, which
  is never published, holds the build folder's path, with the old working
  title.)
