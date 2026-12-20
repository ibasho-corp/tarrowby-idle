---
id: "0406"
title: Bank and shop
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: todo
blocked_by: ["0403", "0205"]
nick_input: none
completed:
---

# 0406 — Bank and shop

## Context

The bank holds one stack per item, rarity and tier with an exact average
QL, plus instances for tools and gear; selling pays by QL; the shop sells
items and more bank slots ([`docs/architecture.md`](../../docs/architecture.md)
§10.1, §7.3, §13.6, §13.7; [`docs/design/economy.md`](../../docs/design/economy.md)).
The engine has no slot grid yet (proposal P10), so the bank grid is the
game's own (§15).

**Mouse only** (Nick, 2026-12-20, ticket 0010;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)):
no keyboard shortcut, focus, key path or help row naming keys; every
control is a click, and Harness tests click. Where this ticket's text
below still says keys, ADR-0011 wins; ticket 0408 removes whatever a
merged ticket added for the keyboard.

## Nick input

None.

## Scope

**In** (build plan T14): rules `bank_cmd.rs` (`Sell`, `SellBelow`,
`Lock`, `Split`), `shop.rs` (`Buy`, bank-slot upgrades with price
growth), coins and `price_by_ql`; `pages/{bank,shop}.rs` (grid of
6×3-cell slots on `ListCursor` rows, QL band bars, rarity frame, damage
bar, search via `NameBox`, tag tabs, detail pane, ItemMenu on
right-click, shift-click bulk, wheel and a scroll bar) and painters; rules tests (sell math,
conservation with sales); Harness tests.

**Out (do not do):**
- Equip/unequip (T24), tooltips (T43), any keyboard path (ADR-0011), price
  tuning (the bots).

Files touched: `crates/rules/src/{bank_cmd.rs,shop.rs}`,
`crates/game/src/{pages/{bank,shop}.rs,skin/glyph/{bank,shop}.rs}`.

## Implementation steps

1. `bank_cmd.rs`: `BankCmd::Sell { what: Holding, count }`,
   `SellBelow { below: Ql }`, `Lock { what, on }`, `Split { item, below }`;
   value = `ItemDef.value` × `price_by_ql(ql)` × `sell_ratio`, one floor;
   locked stacks never sell; `Event::Coins`.
2. `shop.rs`: `ShopCmd::Buy { shop, offer, count }`; `Give::Item`,
   `BankSlots` (price × `growth` per purchase, `limit`), `Upgrade`;
   `NotEnoughCoins`, `BankFull` refusals.
3. `pages/bank.rs`: `BankView`/`SlotView` of §13.6: slot grid (6×3
   cells), QL band bar, rarity frame, damage bar, locked and new marks;
   search with `NameBox`; tag tabs; detail pane (QL number always shown,
   colour never the only cue); right-click → ItemMenu (Sell, Sell all
   below, Lock); shift-click (`pointer.held` has `Bulk`) sells in bulk;
   a game-side 2D cursor until engine 2354.
4. `pages/shop.rs`: offers with price, growth and limit; Buy with a
   Quantity modal.
5. Painters `skin/glyph/{bank,shop}.rs` (`SLOT`, `OFFER` hits); routing
   lines in `shell/intent.rs`; text keys in `en.ron`.

Estimated size: about 2,000 changed lines (split rules and UI into two
PRs if it passes 2,000 before tests).

## Acceptance criteria

- [ ] Selling pays the documented value; locked stacks never sell; `SellBelow` sells only below the QL.
- [ ] Bank-slot offers grow in price and stop at their limit.
- [ ] Conservation holds with sales and purchases (start + produced + bought = end + consumed + sold).
- [ ] Click selects, right-click opens the item menu, shift-click sells in bulk; the wheel and the scroll bar scroll the grid.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit (rules): sell math, refusals, slot price growth.
- Property: conservation with sales.
- Harness: shift-click sells in bulk; right-click opens the item menu; the scroll bar scrolls the grid.
- View snapshot: bank for a fixture world.

## Completion notes

*(Filled in by the session that completes the ticket.)*
