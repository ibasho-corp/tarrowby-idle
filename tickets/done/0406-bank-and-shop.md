---
id: "0406"
title: Bank and shop
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0403", "0210"]
nick_input: none
completed: 2026-12-19
---

# 0406 — Bank and shop

## Context

The bank holds one stack per item, rarity and tier with an exact average
QL, plus instances for tools and gear; selling pays by QL; the shop sells
items and more bank slots ([`docs/architecture.md`](../../docs/architecture.md)
§10.1, §7.3, §13.6, §13.7; [`docs/design/economy.md`](../../docs/design/economy.md)).
The engine has no slot grid or 2D focus yet (proposal P10, engine 2354),
so the bank grid is the game's own (§15).

## Nick input

None.

## Scope

**In** (build plan T14; its rules half, `bank_cmd.rs` and `shop.rs`, was
split out to ticket 0210, as this ticket asked past 2,000 lines):
`pages/{bank,shop}.rs` (grid of
6×3-cell slots on `ListCursor` rows, QL band bars, rarity frame, damage
bar, search via `NameBox`, tag tabs, detail pane, ItemMenu on
right-click, shift-click bulk) and painters; Harness tests.

**Out (do not do):**
- Equip/unequip (T24), bank keyboard polish and tooltips (T43), price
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

- [x] Selling pays the documented value; locked stacks never sell; `SellBelow` sells only below the QL. (Ticket 0210.)
- [x] Bank-slot offers grow in price and stop at their limit. (Ticket 0210; the shop page shows the next price, the growth and the stock.)
- [x] Conservation holds with sales and purchases (start + produced + bought = end + consumed + sold). (Ticket 0210.)
- [x] Click selects, right-click opens the item menu, shift-click sells in bulk; every hit has a key path.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit (rules): sell math, refusals, slot price growth.
- Property: conservation with sales.
- Harness: shift-click sells in bulk; right-click opens the item menu.
- View snapshot: bank for a fixture world.

## Completion notes

**Split.** Past 2,000 lines before its tests, as this ticket foresaw, its
rules half went to ticket 0210 (`bank_cmd.rs`, `shop.rs`, the `Sold` and
`Bought` events, purchase counts in the world and its save, the rules
tests and the conservation property), on which this branch stands. This
ticket is the pages.

**What was done.**

- `pages/bank.rs`: `BankView` (search box, tabs, slots, the grid's
  columns, rows shown and first row, slots used, the sellable value, the
  picked slot's `ItemDetailView`, an open `BankMenuView`), `SlotView` (the
  holding, item, icon, count, QL text and band, rarity, damage, marks
  `Locked`/`New`/`Selected`/`Focused`), `BankLayout` (6 × 3-cell slots in
  the page left of a 40-column detail pane), `BankUi` in `UiState` (the
  search, its `NameBox`, the picked slot, the menu, a `ListCursor` over
  the grid's rows, what has been seen). Input: a click picks, a
  shift-click (`held` has `Bulk`) sells the whole slot, a right-click
  (`ItemMenu` over a `SLOT` hit) opens the menu (Sell one, Sell all, Sell
  all of lower QL, Lock/Unlock), hover moves the focus and clears the new
  mark, the wheel scrolls the rows; the keys move a 2D cursor (Left at the
  first column goes to the sidebar), `Confirm` picks, `ItemMenu` opens
  the menu, `NextRegion` reaches the detail's buttons, `Search` opens the
  search box, `NextTab`/`PrevTab` change tabs, `Cancel` closes the menu or
  the box before it pauses.
- `pages/shop.rs`: `ShopView` (each content shop a tab, the offers with
  the next price, the growth and the stock, why one can't be bought, the
  purse) and its quantity picker (×1, ×10, ×100, Max: what the purse,
  the stock and the bank allow; Buy; Cancel) with the whole price.
- Painters `skin/glyph/{bank,shop}.rs` record `SLOT`, `TAB`, `BUTTON`,
  `OFFER` and `MODAL` hits; the shell's painter calls them. Routing lines
  in `shell/intent.rs` (`page_view`, `page_regions`, `page_action`,
  `page_pointer`, and two new ones: `page_close` for Cancel and
  `page_item_menu` for a right-click), the search box's typing in
  `Shell::update` (the frame's actions are the box's while it is open),
  `Shell::layout` and `Shell::ui_mut` public. Text keys `bank.*`,
  `shop.*`, `refused.*` in `en.ron`.
- Tests: Harness (a click picks and shows the detail; a shift-click sells
  a whole slot, a plain click doesn't; a right-click opens the menu and
  its Lock row locks, a locked slot doesn't sell, a click outside closes
  it; the keys reach every slot, the menu and the detail's Sell all; the
  search box and the tabs filter; the shop's picker buys and the slots'
  price grows, Cancel closes it), the view golden
  `tests/views/bank_fixture.ron`, and three `play.ron` scenarios (the bank
  and its item menu, selling from it, buying from the shop).

**Deviations.**

- The item menu and the quantity picker are drawn by their pages, inside
  the shell, not as `ModalView::ItemMenu`/`Quantity`: ticket 0405, which
  makes the modal layer, was worked at the same time on the same base.
  Moving them into it once both land is a small follow-up (no ticket
  filed here, to keep 04xx numbers free for the parallel tickets: worth
  one when 0405 merges).
- Tabs are by kind of item (All, Materials, Tools, Gear, Food), read from
  the item's parts; player-named tabs are bank polish (T43).
- The slot's QL bar is a full bar in its band's ink (the number is above
  it and in the detail), not a fill by QL.
- `PageView::Bank` holds a `Box<BankView>` (clippy's large-variant rule).

**Engine gaps** (`engine-notes.md`): no slot grid or 2D focus (engine
2354, P10), no pop-up menu at a hit (P14), no held repeat or double
click for counts (P15); each worked around as architecture §15 says.

**Engine friction:** estimate 1,200 production lines for the two pages
with a slot grid and pop-ups from the engine; measured about 1,850
(1.5×): under 2×.

GDD: no system change written there: `private/docs/` holds no GDD yet at
the pinned private revision.

### For the next playtest

- Shift-click sells a whole slot at once, with no question first.
- A new world shows nothing as new; anything that comes in later is
  marked new until the pointer passes over it or it is picked.
- "Sell all of lower QL" sells every unlocked unit and instance of the
  same item below the slot's QL.
- The shop's Max buys as many as the purse, the stock and the bank allow,
  up to 9,999 at once.
