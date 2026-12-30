---
id: "0712"
title: "One way to pick a metal on every tab of Smithing"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-25
---

# 0712 — One way to pick a metal on every tab of Smithing

## Context

Tools listed one metal at a time from a menu (ticket 0665). Weapons, Armor and Jewelry listed all metals in one long list.

## Nick input

Nick, 2026-12-25: the tools' tab has a way to pick a metal, while Blacksmithing offers only iron and Weaponsmithing works in a wholly different way.

## Scope

**In:**
- The same menu of metals on Tools, Weapons, Armor and Jewelry, with the same start and the same Clear filters. A tab
  gets it by what it makes: at least two metals with two recipes or more each.
- What is of one metal alone is under the metal of its lump; what is of no metal is listed under each.
- The iron shortsword and its blade move from the Blacksmithing tab to Weapons.

**Out (do not do):**
- New recipes in other metals for the Blacksmithing tab.

## Implementation steps

1. `bench_list::metals` by content. 2. The two recipes' tab. 3. The skill in the head of a tab with two trades.

Estimated size: about 300 changed lines.

## Acceptance criteria

- [x] The four tabs have the menu, and begin with the best metal with at least half its recipes open.
- [x] Weapons in iron are whole, and the shortsword keeps its skill, level and id.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The start, the menu and the count of each tab; no other tab gets the menu; the head shows the skill of the recipe picked.

## Completion notes

- **Not on other pages**: smelting, mining, planks and trees have one recipe for each material, so a menu would hide all
  but one. Bows, cloth and leather are different things, not one thing in several materials: "All ingredients" sorts those.
- **The Blacksmithing tab** has nine recipes, each in one metal, which the sheet names among what it takes. It needs no menu.
- **A metal chosen** holds on the other tabs too; a tab that has nothing of it begins with its own best.
- **Weapons has no padlock any more**: fitting the iron shortsword's blade needs no level, so something on the tab is
  open from the start. Saves name recipes by id, so old ones load as before.
- **The head of the page** shows Blacksmithing while the shortsword is picked, for that is the skill it raises.
