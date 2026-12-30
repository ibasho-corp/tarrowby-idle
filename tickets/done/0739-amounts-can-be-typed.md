---
id: "0739"
title: Amounts can be typed
type: feature
milestone: M6 Polish
model: opus-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0735"]
nick_input: none
completed: 2026-12-27
---

# 0739 — Amounts can be typed

## Context

Where the player sets a number, only buttons moved it (-10, -1, +1, +10, Max). A number in
the middle of a large stack took many clicks.

## Nick input

`None.` What he asked for is in `docs/design/ui.md` §5, "An amount can be typed".

## Scope

**In:**
- `shell/amount.rs`: the one number being typed, its clamping and its keys, for every place
  that has one. `NumberView` is what a page or a window shows of it.
- The window that asks how many (make, sell and break up bundles), the shop's picker, the
  quality of Auto-Sell, and the quality at which the bank's Select cuts.
- The shop's picker shows its number, which it had only in its tags. What comes in packs is
  typed in what comes home; the count is the whole packs in it.
- Auto-Sell takes a typed quality once the typing ends, not at each digit.

**Out:** buttons that do a fixed amount at once (fill 5 or 1, take one) and those that choose
when an upgrade stops: they show no number to type in. Volumes, which are dragged.

## Acceptance criteria

- [x] A click on the number marks it; typing replaces it, within 0 and the most.
- [x] Letters, signs and numbers of any length do no harm; an empty field is 0.
- [x] Enter, Escape or a click elsewhere ends the typing, and neither closes the window nor
      makes, buys or sells anything.
- [x] With 0 the button is dimmed. The other buttons go on from what was typed.
- [x] The longest number fits in every place.

## Test plan

Unit tests of `shell/amount.rs`; `bundles::`, `auto_sell::`, `select::`, `bank::` and `fits::`
of `it`; two scenarios in `play.ron`.
