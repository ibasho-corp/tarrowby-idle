---
id: "0231"
title: "Gear never breaks: use lowers its quality, and upgrading brings it back"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0230"]
nick_input: decided 2026-12-22
completed: 2026-12-22
---

# 0231 — Gear never breaks: use lowers its quality, and upgrading brings it back

## Context

Tickets 0220 and 0221 gave tools, weapons and shields damage: at 100 a thing
broke and waited to be mended, and a crude one was gone. Repairing was a skill
and a button of its own beside upgrading.

## Nick input

Decided, 2026-12-22: "I don't think we should allow gear or tools to break, so no
dmg accum, instead just QL lowering, to a floor of 1. Bc ppl dont wanna come back
to a broken tool they spent a lot of time making". And: "so probably combine
repair and imp".

The agent's defaults, told to him and his to change: a thing remembers its best
quality; the switch "Keep my gear up as I work" is on at first; the numbers. They
are in `docs/design/quality.md` §6, apart from his words.

## Scope

**In:** wear as lost quality, in place of damage and breaking; the way back to the
best as the first part of an upgrade; the switch; the pages, words, bots, saves
and documents; the end of the Repairing skill and its action.

**Out (do not do):** upgrading's own steps and numbers, armour, a page for
masonry.

## Acceptance criteria

- [x] No use makes a thing vanish, break or useless, and no work stops for wear.
- [x] A night of 12 hours takes a tenth of a thing's quality at most, whatever the
  work, and the same away as live.
- [x] Below its best a thing gets back quickly, cheaply and surely at any skill;
  past it, upgrading is as it was. One choice and one forecast cover both.
- [x] Every tool, weapon and shield has a way back, the crude ones too.
- [x] Wearing a thing and bringing it back earns no coins, no quality over the
  best and next to no skill.
- [x] A save with damage loads: the damage is dropped, a broken thing works, and
  its quality is its best.
- [x] No page has two buttons for one thing.
- [x] The GDD parts this changes are updated (rule 11).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/upgrade.rs`: the way back by hand, with too little skill,
  short of material, at work, in a fight, away and in a save; no gain from wearing
  and restoring; whatever is done, the best never falls.
- `crates/game/tests/upgrade.rs`: the bound of a night for each kind of tool and a
  fight; everything that wears has a way back.
- `crates/rules/tests/saves/`: a save from before, with damage and a broken saw.
- `crates/game/tests/it/upgrade.rs` and `play.ron`: by the mouse.

## Completion notes

- Wear is by the time a thing is used, not by the action, so the `wear` number of
  every action and step is gone, in the private cookbook and its script too.
- Work that only brings a thing back returns to what it took the place of, as a
  repair did.
- With nothing to bring it back with, a thing that lost under 1 quality is still
  upgraded from where it is: a file that files itself never stops its own work.
- One bots' test compared two runs that chance now parts by a thousandth: it
  allows a hundredth.
- After review: work to "Its best" never starts an upgrade when the lumps run out
  (it says what is missing); the away report names the work gone back to and what
  each thing got back; a worn tool with no lump links to where one is had, and
  one that lost under 1 quality can be upgraded as it is from the page too; the
  log stays newest first; something free says nothing of coins; every drop and
  every skill to come is named on Combat, Tools and Arms.
- The bots asked to sell what they wear, were refused and stood still for the
  rest of the week. They leave it out now, get what restores a
  worn tool before upgrading it, and a refused choice is marked `stuck`.
- A save from before this ticket loads marked as edited, for its hash counted the
  damage. No page shows that mark.
- "Sell worse" goes by the best a thing has been, so a good tool that is worn is
  not sold for a poor one.
- The bots, before and after: no tool stops them any more. Away, the woodcutter
  was idle 48% of the time and is now 1%, the miner 40% and 1%, the digger 28%
  and 2%. The casual bot's longest wait in the week, over 1,000 tries
  (p10 / p50 / p90), was 31m30s / 41m40s / 1h22m and is 31m30s / 40m54s / 1h22m.
  No target changed.
