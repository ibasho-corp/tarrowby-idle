---
id: "0217"
title: "The pantry: food and ingredients have their own room"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0308"]
nick_input: none
completed: 2026-12-22
---

# 0217 — The pantry: food and ingredients have their own room

## Context

0307 and 0308 brought about 700 foods, and a new bank has 32 slots. Nick, asked
whether to give food and ingredients their own space, separate from the bank:
"Ok sure" (2026-12-22).

## Nick input

None: `docs/design/economy.md` §3 records the decision.

## Scope

**In:** a rule, worked out from the content, for which items the pantry keeps;
bank slots counted without them everywhere; the Pantry row and page, on the
bank page's code; words, links and hints that name the right one.

**Out (do not do):** finding recipes (0215), more bank slots, sorting.

## Acceptance criteria

- [x] Food and ingredients take no bank slot, and there is no limit to them.
- [x] A full bank never stops food being gathered, cooked, dropped or bought.
- [x] A walk that finds food and branches stops only at a branch with no room.
- [x] An old save loads and saves unchanged, and gets its slots back.
- [x] The bank shows no food and the pantry nothing else.
- [x] The header's meal leads to the pantry, and recipes say "in pantry".
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/pantry.rs`: the rule, the slots, work, a walk, the shop,
  a fight; `tests/saves` an old save; the bots' own in `bots.rs`; the cheats'
  in `tests/world.rs`.
- `crates/game/tests/it/bank.rs`: the two pages by clicks.

## Completion notes

The pantry is no second store: its stacks are the bank's, and only take no
slot. So saves, work, auto-eat, selling, locks and splits are as they were. A
page of the content says `pantry: true` (Cooking) and
`rules::content::pantry` works out the items; none needs an exception of its
own. If the content gives an ingredient a second use, it can move to the bank.

Also fixed: with a bank over full, work that needed no new slot was refused;
and a search marked everything new when all of the bank was.

A pantry holds hundreds of stacks, which made Can make on 350 recipes take
11.7 ms a frame: a plan now copies only the stacks its inputs can take, and it
takes 2.6 ms.

`page.pantry` has a glyph; its picture and its painted place (the bank's
storeroom) are rows of the private skin.

GDD: the Bank, screen, pages and spoiling lines change, in the private pull
request.

### For the next playtest

- The agent's starting rule: nettles and shrimp are in the pantry though
  fishing uses them; branches, worms and minnows are in the bank though a dish
  or two does.
