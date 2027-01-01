---
id: "0787"
title: "Special materials in the bank, on the workbench and in notices"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0765", "0782", "0783", "0784"]
nick_input: done
completed: 2027-01-01
---

# 0787 — Special materials in the bank, on the workbench and in notices

## Context

The prime hide, the pure lump and the clear heartwood make a thing Rare or better for certain (tickets 0765 and 0782
to 0785). The game said of them what it says of any rare material, which is untrue, and told of none when it came.

## Nick input

Decided: such materials exist, and what is made of one is always Rare or better (ticket 0765).

## Scope

- **Workbench:** the strap offers the material where the recipe takes one. Once it is chosen the odds are the rules'
  own, to a tenth of a percent: Rare 96.6%, Masterwork 3.1%, Fabled 0.3%.
- **Bank:** the sheet says what the material does, lists its recipes ("Rare or better" on each) and has a button that
  goes to where it comes from. "Select All Shown" leaves it out; a click on its own tray chooses it.
- **Notices:** a card for each one found, also after a short time away. The away report has a row of each kind with how
  many came. The rules tell of it with `How::Sure`; luck, the Collection and the count of rare finds have no part in it.
- **Pictures:** each of the three has its own (private files).

## Out of scope

The Almanac. Balance.

## Acceptance criteria

- [x] No tray for it on a recipe that makes several things, or while none is held; at most one a job.
- [x] Selling asks first, and no bundles are made of it.
- [x] One that is found is told of once.
- [x] The ticket changes no design document but `quality.md` section 7.

## Tests

- `crates/game/tests/it/sures.rs`: the strap, the odds, the sheet, "Select All Shown", the card, the report.
- `play.ron`: "make a Rare thing from a pure lump".
- `scripts/gallery.sh`: `sure-bank`, `sure-uses`, `sure-strap`, `sure-strap-chosen`, `sure-card`, `sure-away`.

## Completion notes

- The kind `fine_wood` (ticket 0783) has no name for the player: screens name a kind only where a recipe takes it, and
  none takes this one.
- Two older tests of the bank went red with tickets 0782 to 0785. One looked for the three as common units, which they
  never are. In the other the From menu, a row longer since Tracking came, lay over the button the test clicked to
  shut it; the page was right.
