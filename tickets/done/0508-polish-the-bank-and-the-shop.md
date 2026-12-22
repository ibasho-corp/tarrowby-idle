---
id: "0508"
title: Polish the bank and the shop
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0505"]
nick_input: none
completed: 2026-12-21
---

# 0508 — Polish the bank and the shop

## Context

[`look.md`](../../docs/design/look.md), its kit (0504) and the shell (0505)
are in; the bodies of the bank and the shop were still painted in rows of
the console's cells. One of the page tickets that follow 0505.

## Nick input

`None.` The look is a proposal he confirms or changes in his own time.

## Scope

**In:**
- The bank: a drawer of trays, the free slots and the boarded ones, a sheet
  of vellum for the picked item or the whole bank, the item menu.
- The shop: offers as cards on the bench, and its quantity picker.
- A debug channel with every quality band and rarity, and gallery pictures.

**Out (do not do):**
- Sorting, filters, splitting, equipping or eating from the bank.
- New art; sounds; what the trader sells and for how much.

## Acceptance criteria

- [x] Quality and rarity are both read on every slot, the picked one too.
- [x] Everything that worked by mouse on both pages still does.
- [x] The pages lay out the same without the private files.
- [x] The ticket changes no game system (no GDD part to update).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the bank's parts stay apart; the key matches the quality bands.
- Integration: the sheet with nothing picked, an empty tab, an offer too
  dear; the bank's golden.

## Completion notes

Done as scoped.

- The shell lays its sheet of leather under both pages; the painters cover
  it with the bench. When the page tickets are together, `shell.rs` can
  leave it out for them.
- Prices and counts are in the body's face: the display face's figures are
  old ones, and its 0 reads as an o.
- `CheatCmd::Stock` (tools only) is the one change to the rules crate: no
  grant gives a rarity or damage.
- The shop scrolls by rows of cards.

GDD: no system change.

### For the next playtest

- With nothing picked, the sheet shows what the bank holds and how to read
  a slot's mark and rim.
- Slots not bought yet are boarded over.
- "Sell all" is now the copper button on an item.
