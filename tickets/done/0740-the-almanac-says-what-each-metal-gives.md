---
id: "0740"
title: The Almanac says what each metal gives
type: feature
milestone: M6 Polish
model: opus-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0732"]
nick_input: none
completed: 2026-12-27
---

# 0740 — The Almanac says what each metal gives

## Context

Each metal gives tools a bonus of their own, and makes weapons and armor stronger or weaker.
The bank and the Tools page say so of a tool; the Almanac said it nowhere.

## Nick input

`None.` The numbers are in `docs/design/smithing.md` §2; where they are shown is in
`docs/design/ui.md`, *Almanac*.

## Scope

**In:**
- By Material, on the page of a tool, a tool's part, a weapon and a piece of armor, after
  Builds From: the thing itself, then the same in every other metal by level, each with what
  the metal gives.
- Metal Bonus, on the page of a lump: Tools, Blades, Hammers and Armor.
- Traps (ticket 0737) are on both lists: how much stronger than of iron, a row for each kind on
  a lump's page, since the kinds differ.
- What By Material names isn't among the Related Items.

**Out:** jewelry, arrowheads and shields. A shield blocks the same in every metal.

## Acceptance criteria

- [x] The lines of weapons and armor match the content's own damage and protection, and a
      tool's is the bank's.
- [x] A lump's page says of each kind what the page of every such thing says.
- [x] No list where every material gives the same.
- [x] Nothing on the list is repeated in Related Items.

## Test plan

`tests/almanac.rs`; the scenario *the Almanac says what each metal gives a weapon* in
`play.ron`; `almanac-bludgeon`, `almanac-steel-hatchet`, `almanac-armor` and `almanac-lump` of
`scripts/gallery.sh`.
