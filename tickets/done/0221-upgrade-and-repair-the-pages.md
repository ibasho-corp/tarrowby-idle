---
id: "0221"
title: "Upgrading and repairing: the pages"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0220"]
nick_input: decided 2026-12-22
completed: 2026-12-22
---

# 0221 — Upgrading and repairing: the pages

## Context

Ticket 0220 put the rules in with nothing to press: a broken tool couldn't be
mended by hand and nobody could upgrade anything. Nick said yes on 2026-12-22 to
building it with our own steps and numbers.

## Nick input

Decided, as above. The three defaults of ticket 0220 are still his to confirm:
repairing as you work starts switched on; a broken tool can be mended; the tab is
called Upgrade.

## Scope

**In:** an Upgrade tab on Smithing and Carpentry; the switch and Repair all on
Tools and Arms; Upgrade and Repair on the Bank's sheet and item menu; the header,
toasts, log and away report; a motion and a sound for each kind of step; the
guide's last goal and the hints.

**Out (do not do):** any rule or number of upgrading, the steps of later trades,
armour, work orders.

## Acceptance criteria

- [x] Before Start, the tab says what quality it gets to, how long that takes,
  what it uses, and what runs out first.
- [x] A step that lacks something is red, and a click goes where it is had.
- [x] A broken thing is repaired from the tab or the Bank, after a question.
- [x] A repair asked for goes back to the work or the fight it took the place
  of, also while the game is closed.
- [x] Every word is whole for every thing, at the lowest level and at 50.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/upgrade.rs`: the tab locked, short, running, at the
  limit and broken; how far to go; the Bank's buttons; the switch and Repair all;
  the away report; the guide's goal; no word cut.
- Six scenarios in `play.ron`; the motions' own tests cover every step.

## Completion notes

- The list keeps one order (broken, in use, spare), so a row never moves as a
  thing gets better.
- The forecast plays hundreds of passes: the shell works it out only when what it
  rests on changes.
- `improve::steps` is new in the rules: each step of a pass as it would go now.
- Repairing sits with the tool skills, not under a heading of its own: the Tools
  page keeps its large tiles.
- The guide's note "Take a break" now gives way to "Upgrade a tool" at
  Blacksmithing 5; after that the guide is done.
- The trader offers a crude file to a player with none, as a file has a use now.
- Pictures: `bash scripts/gallery.sh <folder> upgrade upgrade-running ...`.

- What a repair goes back to is in the world (`World.back`), not in the shell:
  a save, live play and time away agree.

GDD: 01 (Upgrading, Damage and repair) and 05 (Pages) updated.

### For the next playtest

The agent's starting rules, to agree or veto:

- "My limit" is chosen at first, not "+5".
- Repair all leaves broken things alone, since mending costs quality.
- A repaired tool is told of in a notice, also when it repairs itself.
