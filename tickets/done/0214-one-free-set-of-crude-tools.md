---
id: "0214"
title: The shop's tools are one free set, and a saw can be forged
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0214 — The shop's tools are one free set, and a saw can be forged

## Context

The shop gave a crude hatchet and pickaxe away and sold a saw, a hammer and a
carving knife at other qualities and prices, though a new player has all
five. Nick, playing: "point of selling basic tools here when we already get
them by default? and shouldn't higher tiers be craftable?", then "why are
some free and some cost money then, just make them uniform across the board
in QL and being free I think?". And of the bank's empty tab: "guessing "Gear"
is combat gear right?".

## Nick input

None: decided above.

## Scope

**In:** a crude hammer, carving knife and saw beside the crude hatchet and
pickaxe, all QL 5, free and worth nothing; the shop shows one only to a
player with no tool of its kind, one at a time; a saw blade to forge and fit
to a handle; no bank tab for a kind of item the game has none of, and Gear
called Combat gear; the new icons.

**Out (do not do):** tiers of tools in other metals, which come with the full
smithing content.

## Acceptance criteria

- [x] A player with no tools and no coins gets all five crude tools, all alike.
- [x] A player who has a tool of a kind is not offered a crude one.
- [x] From nothing, a hammer and a saw can be made from ore and logs.
- [x] The bank shows only All, Materials and Tools for now.
- [x] Old saves keep what they bought: every offer kept its place.
- [x] `docs/design/economy.md` and the GDD say so.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `a_player_without_a_tool_takes_a_crude_one_for_nothing`.
- `a_player_with_no_tools_and_no_coins_recovers`, which now makes a saw too.
- `with_nothing_picked_the_sheet_tells_of_the_whole_bank`, for the tabs.

## Completion notes

A free offer's picker takes one at most. The free tools stand first in the
shop, and say Free. The debug channel `cheat_sell_tools` shows them.
