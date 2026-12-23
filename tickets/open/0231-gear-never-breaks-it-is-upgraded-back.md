---
id: "0231"
title: "Gear never breaks: use lowers its quality, and upgrading brings it back"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: decided 2026-12-22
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

- [ ] No use makes a thing vanish, break or useless, and no work stops for wear.
- [ ] A night of 12 hours takes a tenth of a thing's quality at most, whatever the
  work, and the same away as live.
- [ ] Below its best a thing gets back quickly, cheaply and surely at any skill;
  past it, upgrading is as it was. One choice and one forecast cover both.
- [ ] Every tool, weapon and shield has a way back, the crude ones too.
- [ ] Wearing a thing and bringing it back earns no coins, no quality over the
  best and next to no skill.
- [ ] A save with damage loads: the damage is dropped, a broken thing works, and
  its quality is its best.
- [ ] No page has two buttons for one thing.
- [ ] The GDD parts this changes are updated (rule 11).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/upgrade.rs`: the way back by hand, with too little skill,
  short of material, at work, in a fight, away and in a save; no gain from wearing
  and restoring; whatever is done, the best never falls.
- `crates/game/tests/upgrade.rs`: the bound of a night for each kind of tool and a
  fight; everything that wears has a way back.
- `crates/rules/tests/saves/`: a save from before, with damage and a broken saw.
- `crates/game/tests/it/upgrade.rs` and `play.ron`: by the mouse.

## Built in parts

- [x] Wear as lost quality, the best quality, the switch that keeps gear up at
  work and in fights, the end of damage, breaking and Repairing.
- [ ] The way back by hand, as the first part of an upgrade (with 0220).
- [ ] Its page (with 0221).
