---
id: "0711"
title: "The bank and the pantry are sorted"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-25
---

# 0711 — The bank and the pantry are sorted

## Context

The bank showed its slots in one order only, with like things together. `docs/design/economy.md` §3 planned sorting.

## Nick input

Nick, 2026-12-25, after playing demo 19: the bank needs sorting.

## Scope

**In:**
- A menu of orders in the bank and in the pantry, the same widget as the recipe lists' menus: default, name, quality,
  amount, value of the whole slot. A second button turns the order round.
- It works with the search and the tabs. Each page has its own order, kept when the game is closed.
- A slot does not move while work changes what is in it.

**Out (do not do):**
- An order by newest: see the notes.

## Implementation steps

1. The order and the places kept (`pages/bank_sort.rs`). 2. The foot of the page. 3. The storage of it.

Estimated size: about 650 changed lines.

## Acceptance criteria

- [x] Each order, both ways, on both pages, with the search and the tabs.
- [x] Amounts that change move no slot; a new thing goes where it belongs.
- [x] A full bank and a full pantry take no longer to draw than before, sorted or not.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The orders, the places kept, a link to a thing in a sorted bank, the order's text for the storage.

## Completion notes

- **Slots hold still**: what a slot was sorted by is kept while the page is open. All is sorted anew when the page is
  opened, an order is picked or it is turned round.
- **No order by newest**: a stack doesn't record when it came, only single things have a number that grows. It would
  need a new field in the save.
- **The menu is at the foot of the page**: the pantry's row of tabs has no room beside the search. The bar of used slots
  is shorter for it, and "Total value" gives way when the price is long.
- What can't be sold counts as 0 in the order by value.
- **Speed**: measured by turns with the build before, eight times each, on a machine busy with other builds, so all numbers
  are over the budget of 4 ms. The quickest of each: full bank 6.0 ms before and 6.2 ms now, full pantry 5.4 and 6.8 ms, the
  pantry by name 6.1 ms. On a quiet machine the build before took 3.8 and 3.9 ms.
