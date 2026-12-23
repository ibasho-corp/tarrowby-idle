---
id: "0220"
title: "Upgrading and repairing: the rules, the saves and the content"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: decided 2026-12-22
completed: 2026-12-22
---

# 0220 — Upgrading and repairing: the rules, the saves and the content

## Context

A tool kept the quality it was made with, wore out and was gone. The files had
a stand-in list of improving steps, not in use yet. Nick said yes on 2026-12-22
to building it with our own steps and numbers.

## Nick input

Decided, as above. Three defaults to confirm: repairing as you work starts
switched on; a broken tool can be mended for three of its material and a tenth
of its quality; the tab is called Upgrade.

## Scope

**In:** passes of five steps for metal and for wood, the limit by skill, repairs
by hand and as the character works, broken things that stay and are mended, wear
on weapons and shields, a forecast for the page, saves, the content, the bots.

**Out (do not do):** every screen (ticket 0221, which ships in the same build),
rarity from materials, armour, the steps of later trades, whether priests can
upgrade (ticket 0004).

## Acceptance criteria

- [x] The step lists, formulas, thresholds, failure rule and repair rule are
  set for this game and written in `docs/design/quality.md`.
- [x] The quality rises once, at the end of a pass, never past the limit, and
  never falls but when a broken thing is mended.
- [x] Work stops for a reason it names, and a stopped pass resumes, also after a
  save.
- [x] What is in use is repaired at 25 damage, live and away alike; with nothing
  to repair with, the work goes on and says so once.
- [x] Old saves load unchanged, with no new save version.
- [x] Upgrading earns at most a fifth of what forging nails does.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/upgrade.rs`: the numbers by hand, a pass, each stop, each
  refusal, repairs, breaking, weapon and shield, the forecast against 200 seeds,
  and away equals live.
- `crates/game/tests/upgrade.rs`: how long an item takes, what it earns, and
  that all it takes can be had without a fight, on the game's own content.

## Completion notes

A new world starts with a file; an old one takes a crude file from the trader.
Where the trader sold a whetstone and a file there are now fat and a crude file.
The page that upgrades is not here: until ticket 0221, tools are repaired as
they are used and one that breaks can't be mended by hand. Ship the two in one
build.

Bots, 10 seeds over 7 days, before and after: no target moved but mining 70,
from just too fast to in its band. The crafter upgrades first after about 1d12h
and holds a tool of quality 20 at 2d00h; before, never.
