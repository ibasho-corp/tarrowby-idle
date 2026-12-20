---
id: "0210"
title: Bank and shop rules
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0204", "0205"]
nick_input: none
completed: 2026-12-19
---

# 0210 — Bank and shop rules

## Context

Split from ticket 0406 (build plan T14), as that ticket asks when it
passes 2,000 lines before its tests: this ticket is its rules half, 0406
keeps the bank and shop pages. The bank holds one stack per item, rarity
and tier with an exact average QL, plus instances; selling pays by QL;
the shop sells items and more bank slots
([`docs/architecture.md`](../../docs/architecture.md) §7.3, §10.1;
[`docs/design/economy.md`](../../docs/design/economy.md) §2-§4).

## Nick input

None.

## Scope

**In:** `crates/rules/src/bank_cmd.rs` (`Sell`, `SellBelow`, `Lock`,
`Split`, `sale_value`), `crates/rules/src/shop.rs` (`Buy`, bank-slot and
upgrade offers with price growth and limits, `Shops` purchase counts),
coins and `price_by_ql`; `Event::Sold`/`Bought`; the purchase counts in
the world and its save; `legal_commands` selling half of each unlocked
stack; rules tests (sell math, refusals, slot price growth, conservation
with sales and purchases, saves).

**Out (do not do):** the pages (0406), equip/unequip (T24), rarity's
price factor (T40), price tuning (the bots).

Estimated size: about 1,000 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] Selling pays the documented value; locked stacks never sell; `SellBelow` sells only below the QL.
- [x] Bank-slot offers grow in price and stop at their limit.
- [x] Conservation holds with sales and purchases (start + produced + bought = end + consumed + sold).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit (rules): sell math, refusals, slot price growth.
- Property: conservation with sales.

## Completion notes

**What was done.**

- `bank_cmd.rs`: `BankCmd::Sell { what: Holding, count }` (a stack's
  `count` is capped at what it holds, so `u64::MAX` sells it all; an
  instance sells whole), `SellBelow { item: Option<ItemId>, below }`
  (every unlocked stack whose average QL is below the line and every
  unlocked, unused instance below it; of one item or of all),
  `Lock { what, on }` (unlocking an empty kept stack lets it go) and
  `Split { item, below: Option<Ql> }` (sets the line new units sort by;
  `None` folds each tier-1 stack back into tier 0). `sale_value` is
  `value × price_by_ql(ql) × undamaged share × sell_ratio`, one floor
  (`apply_mults`); the undamaged share is cut to a `Mult`. Each sale sends
  `Event::Sold` and one `Event::Coins` for the command. Refusals:
  `Unknown`, `Rule("refused.locked")`, `Rule("refused.in_use")` (worn,
  or the activity's target), `Rule("refused.nothing_to_sell")`.
- `shop.rs`: `ShopCmd::Buy { shop, offer, count }`; `price_at` and
  `total_price` (each purchase's price grows by `growth`, floored at each
  step, stopping early at a fixed point); `left` (a limit, or once for an
  upgrade); `fits`. Refusals in order: `Unknown`, `Rule("refused.no_count")`,
  `Locked(req)`, `Rule("refused.sold_out")`, `NotEnoughCoins { need }` (the
  whole price), `BankFull`. Items send `Event::Bought`, every purchase
  `Event::Coins` (negative).
- `World.shops: Shops` counts purchases per shop and offer place, saved
  as `shops: { "trader": { 5: 3 } }` in `WorldDto`, an unknown shop or
  offer orphaned as `shop:<id>:<offer>` and adopted back. Both are left
  out of the hash and the save while empty, so every world that never
  bought hashes as before and the golden saves didn't change.
- `legal_commands` now ends with selling half of each unlocked stack of
  two or more (the soak and the properties play it).
- `Holding`, `StackKey` and `Rarity` derive `JsonSchema` under `schema`
  (the bank's view carries them); `Holding` is `Ord`.
- Tests: `bank_cmd` and `shop` units (sale math at QL 20/25/50/75 and
  damaged, refusals change nothing, slot prices 20c, 30c, 45c... stop at
  20), conservation now books `Sold` and `Bought` with random purchases
  between picks, a save test for purchase counts and their orphans.

**Deviations from 0406's plan.**

- `SellBelow` takes an `item: Option<ItemId>` beside `below` (the item
  menu's "sell all of lower QL" acts on one item; `None` is the whole
  bank).
- Rarity's price factor (rare ×2...) waits for the rarity system (T40),
  which makes the first rare item: until then a rare unit sells as common.
- The design's damage factor ((100 − damage) / 100) is applied to
  instances' sales.

**Engine gaps.** None for the rules.

GDD: no system change written there: `private/docs/` holds no GDD yet at
the pinned private revision, so there is no part to update.

### For the next playtest

- A sale pays the full `sell_ratio` (40%) of the QL-scaled value with one
  floor per command: selling one QL 10 log pays nothing, selling a stack
  of them pays its share.
- Buying several of a growing offer at once costs the same as buying them
  one by one.
- Unlocking an empty locked stack frees its slot.
