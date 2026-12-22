---
id: "0601"
title: "Slice closure: the slice played through, scenarios, speed"
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0404", "0405", "0406", "0208", "0407", "0408", "0602", "0211"]
nick_input: none
completed: 2026-12-21
---

# 0601 — Slice closure: the slice played through, scenarios, speed

## Context

The slice closes when every page has a `play.ron` scenario, bots play it
for days of game time and report pacing against targets, and the bench
proves catch-up fits its budget
([`docs/architecture.md`](../../docs/architecture.md) §4.5, §14 (bots,
bench, `play.ron`); [`docs/plan/build-plan.md`](../../docs/plan/build-plan.md)
§2). The bots and their report (`crates/rules/src/bots.rs`,
`crates/game/examples/balance.rs`, `balance/targets.ron`) are ticket
0602's; the slice can't close while no tool can be made (0211).

**Mouse only** (Nick, 2026-12-20, ticket 0010;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)): a
scenario never presses a key in the shell. It reaches a page or starts
an action with a click step once engine 3472 lands, and until then with
a tools-only debug channel (explicit ids, as `cheat_away_1h`); the pause
menu opens from the header's Menu button (ticket 0408).

## Nick input

None. What is left to judge by playing goes in the Completion notes
under `### For the next playtest` (0108's itch page).

## Scope

Trimmed on 2026-12-21 to what the first demo needs; the rest is ticket
0604.

**In:**
- The slice played end to end as a player plays it, by clicks, with a wall
  clock: every bug found is fixed.
- A `play.ron` scenario for every page of the slice.
- The heaviest work timed against its budgets, on native release.
- `docs/design/slice.md`: what a player can do.

**Out (do not do):**
- The bots' smoke job on CI, the engine's `bench` scenarios, the web's
  numbers (0604).
- The personas and the balance report (0602); the numbers (0603).

## Implementation steps

1. `crates/game/tests/demo.rs`: New game, gather, a tool and a crate from
   the ground up, sell, buy, fight, flee, fall, an hour away, save, quit,
   Continue three hours later.
2. `play.ron`: the pages with no scenario yet.
3. `crates/game/examples/speed.rs`: a day away gathering 250 ms, a day away
   fighting 600 ms, a frame of the heaviest pages 4 ms, a save 20 ms.
4. `docs/design/slice.md`.

Estimated size: about 800 changed lines, 60 of them the game's code.

## Acceptance criteria

- [x] The whole slice plays from a new world to the next day by clicks.
- [x] Every slice page has a passing `play.ron` scenario.
- [x] The heaviest work is within its budget on native release.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/demo.rs`; `play.ron` scenarios; the guide's.

## Completion notes

Played through, three bugs turned up, all fixed:

- **Work that stopped by itself left the header saying "Nothing running:
  pick something to do"**, the reason gone with its toast. The header now
  says why until something runs again ("Stopped: out of Birch log"), as
  `ui.md` §4 asks; after time away too.
- **The guide sent a player who sawed before smithing to make a crate with
  no nails.** It now goes back for what the next recipe is short of: the
  ore, the lump, the nails.
- **The shop sold four tools nothing uses** (whetstone, file, mallet, bucket
  of water: improving's, ticket T19 of the plan). It shows what the player
  has a use for; they come back by themselves with improving.

Speed, native release, on the owner's machine: a day away gathering 22 ms,
a day away fighting 16 ms, a frame of any page under half a millisecond
(without the window's own drawing), a save 0.05 ms.

The first ten minutes by the casual bot (20 seeds): 13 new things at the
median, the longest wait 2m45s against a target of 3m. Later targets are
missed (the casual's first lump at 24 minutes, wanted by 10; no quality 20
tool in a day; most first hours have a wait past 10 minutes): 0603's.

Follow-up: 0604.

GDD: no system change.

### For the next playtest

- **Nobody can fall in the slice.** The character flees at 70 wounds and
  the hardest blow there is does 16, so falling, its minute out and its
  damage to gear are tested only with the wounds put there by hand. Should
  something in the woods be able to kill? (0005 asks what a fall costs.)
- An item's sheet in the bank says "Improved by Blacksmithing", and nothing
  can be improved yet.
- With no logs at all, a recipe that takes any log says "Out of Birch log".
