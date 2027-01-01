---
id: "0789"
title: "A Rare head makes a Rare tool"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0234", "0788"]
nick_input: none
completed: 2027-01-01
---

# 0789 — A Rare head makes a Rare tool

## Context

A pure lump makes a Rare pickaxe head for certain, and then 6 in 10 such heads were lost on the shaft: fitted parts
passed a tier by their share of the units (ticket 0234). The rule against that was agreed with the sure materials
(ticket 0765) and never built.

## Nick input

None.

## Scope

**In:**
- Where a job fits parts together and takes exactly one unit of the part whose rarity the product keeps
  (`keeps_rarity_of`), that part's tier passes for certain. A better rare unit beside it keeps its own share.
- The odds on the workbench and on a rare thing's list of recipes (both read the plan), the Almanac's page of Rare
  things, `docs/design/quality.md` §7 and `docs/design/economy.md`.
- The worth test of the sure materials counts the tool or ring fitted from a part that one made Rare.

**Out (do not do):**
- More than one unit of the part (a mail shirt's links), a Rare shaft alone, ordinary rare material: as before.
- A miss still keeps the rare units.

## Acceptance criteria

- [x] A Rare head on a plain shaft makes a Rare tool for certain, a Masterwork head a Masterwork.
- [x] A Rare shaft alone keeps its 40%.
- [x] No sure material passes the limit of 85% in `balance/targets.ron`.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/rules/tests/rarity_pass.rs`: the one part, a better and a worse unit beside it, and a part of two units.
- `crates/game/tests/rarity.rs`: every tool that keeps a part's rarity takes one of it.
- `crates/game/tests/prices.rs`: the limit, with fitted things counted.

## Completion notes

- The dearest use of each sure material is as before: the pure lump's is a sky steel mail shirt, 20% of the best work
  at 99. Its dearest fitted thing, a sky steel scythe, earns about a third of that, 220c an hour.
- The rule also covers clothes and dragonhide pieces made of one cloth or hide, as the product keeps its rarity.
- `what_a_seed_gave_before_there_was_sure_material_it_gives_still` now picks the saw's plank instead of its blade: the
  draws and the chance (40%) are the same, and so is what comes.
