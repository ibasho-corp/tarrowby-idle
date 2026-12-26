---
id: "0700"
title: Work says when it begins to use a ware, and the odd recipes take one too
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0691"]
nick_input: none
completed: 2026-12-25
---

# 0700 — Work says when it begins to use a ware, and the odd recipes take one too

## Context

The review of tickets 0690 to 0693 found small faults. A player who has had bowls and jars for long
isn't told that work now uses them and that they can break. The sheet of a load can show a jar as
used that a full bank then leaves. Some recipes of a kind take a ware and others don't.

## Nick input

None: the design (`docs/design/quality.md` §4) stands.

## Scope

**In:**

- A notice at the first use of each kind of ware, live or in the report of a time away. The hint of a
  ware and the bank's sheet of it mention Lock.
- The sheet of a load says whether its units use a ware when it is done.
- Picking a ware looks at its own stacks, not at the whole bank.
- Raisins take a jar; Boar stewed in ale, Stewed apples, White sauce, Oat flummery, the two fools, the
  trifle and the syllabub a bowl.
- The private repository's generators (`docs/cooking/build.py`, `docs/cloth/build.py`) write what the
  files hold, and `docs/cooking/check.py` runs again.

**Out (do not do):** what a ware adds and how often it breaks.

## Acceptance criteria

- [x] Each kind of ware is told of once, live and away, and the save keeps that.
- [x] A load's sheet and what the load does agree with a full bank.
- [x] Dishes of a kind take the same ware.
- [x] Running the generators changes no file.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/wares.rs`: the first use told once, a load's sheet with a full bank.
- `crates/game/tests/wares.rs`: a pick in a large bank, the words, where they lead, and the ware of each kind of dish.
- `crates/game/tests/it/wares.rs`: the notice is read whole.

## Completion notes

- `Event::WareUsed` is sent once for each item, which `records.wares` keeps. A world that never used
  one is saved as before.
- The sheet of a load was wrong: `Room::bettered` never asked for room. It now asks what the load asks when it
  is done (`ware::fits`), with the slots that a load of the most units leaves free.
- `Bank::pick_item_as` and `Bank::owns` read `stacks_of`: every pick by item gained, not only a ware's.
- 266 recipes now take a ware: 126 the bowl, 44 the jar, 83 the jug and 13 the crucible (0691 had 257).
- The mill's `KINDS` in `build.py` holds the price that meat had when the dishes were priced: with it all
  45 prices edited by hand come out by themselves.
