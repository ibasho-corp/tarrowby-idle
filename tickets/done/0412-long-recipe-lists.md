---
id: "0412"
title: "Long recipe lists: search, filters, order"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0412 — Long recipe lists: search, filters, order

## Context

Nick asked why there are only 38 recipes: about 700 are coming, 350 or more on
one tab. The workbench showed nine at a time in one order, with no way to look
for one.

## Nick input

None: how the page finds recipes is recorded in `docs/design/ui.md` §3.

## Scope

**In:** on a workbench's tab with more than 12 recipes, a search box, Can make,
an order by level or by a food value, a menu of kinds of ingredient, the count
and Clear filters; low rows; the pick kept by the recipe and not by its row;
links that clear the filters and scroll to the recipe; a sheet with room for
seven ingredients and tools; a debug channel and a timing with 350 recipes.

**Out (do not do):** the recipes themselves, finding recipes, dish Talents,
favourites: each its own ticket.

## Acceptance criteria

- [x] A dish is found by name, by ingredient, by kind, by what can be made now
  and by food value, in one or two clicks.
- [x] The recipe picked stays when a filter leaves it out, when it runs out of
  stock and when recipes are added over it.
- [x] A link to a recipe shows it, on screen, whatever was filtered.
- [x] The sheet's lines keep apart with a name of 24 characters.
- [x] A tab of 12 or fewer looks as before.
- [x] The frame stays well under its budget with 350 recipes on a tab.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `pages/bench_list.rs`: each filter alone and together, each kind of order,
  ties, the first pick, the pick kept.
- `tests/it/bench.rs`: the same by clicks and typing.
- The bank's search tests, unchanged.

## Completion notes

After a review: a row shows what the list is sorted by, and a lock with its
level or how many ingredients are held; one rule for the search; kinds of
ingredients taken by name; a mark that clears the search, in the bank too; an
ingredient that is bought or dropped leads to the shop or the fights.

Only the rows on screen are planned, so the list's length costs little; Can
make plans every recipe on the tab. `cargo run --release -p tarrowby-idle
--example speed --features tools` times both with `cheat_long_list`, which
gives one tab 350 recipes.

Long lists' pictures: `bash scripts/gallery.sh <folder> long long-search ...`.
