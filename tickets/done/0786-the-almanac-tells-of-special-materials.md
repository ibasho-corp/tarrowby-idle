---
id: "0786"
title: "The Almanac tells of special materials"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0782", "0783", "0784", "0785"]
nick_input: none
completed: 2027-01-01
---

# 0786 — The Almanac tells of special materials

## Context

Three materials make a thing Rare for certain (tickets 0765, 0782 to 0784). Their Almanac pages had only a list of
sources, without what the material is for, and a trail's page said that it gives a prime hide at 0.2%.

## Nick input

None: the pages show what was decided in those tickets.

## Scope

**In:**
- The page of a sure material: the odds of each rarity, what one unit replaces, the recipes that take it, and its
  sources. A pure lump has the chance of each search at the player's own level; below the level of pure seams, the
  chance at that level with a padlock. A clear heartwood says how its tree is tended.
- The page of a trail: the prime hide comes first, with its signs and its best quality.
- A page "Rare Items" with every way to a Rare thing: the lucky moment, a rare material or part, the sure materials and
  the wishbone. A search for "rare" finds it, and the pages of the materials, the wishbone and the Character page link
  to it.

**Out (do not do):**
- The bank's sheet, the workbench's strap, the notices and the away report. Balance.

## Acceptance criteria

- [x] The odds and chances are read from the rules.
- [x] Each link leads somewhere, and the pages a Rare thing comes from lead back.
- [x] The Almanac opens as fast as before (`almanac_quick`, its limit unchanged).

## Tests

- `crates/game/tests/almanac_rares.rs`: each material's page, a pure lump below and above its level, the trails, and the
  page of the ways.
- `crates/game/tests/almanac/numbers.rs`: a trail's page names its signs, where it had a chance.
- `play.ron`: "the Almanac lists the ways to a rare thing". `scripts/gallery.sh`: `almanac-rare`, `almanac-pure-lump`,
  `almanac-clear-heartwood`, `almanac-prime-hide`, `almanac-tracking`.

## Completion notes

- Rare things had no place in the Almanac, and the Collection page has no page in it, so "Rare Items" is a page of its
  own (`Entry::Rare`). Its button goes to the Collection.
- The odds are rounded to a tenth of a percent, so that the three are 100% together. The workbench cuts them off.
  They stand in one line: in three the prices under them left the page.
- A kind no recipe asks for (mail links, the finest woods) has no page, so its items are listed by themselves.
- The page of a thing that is made does not name the sure material its recipe takes.
