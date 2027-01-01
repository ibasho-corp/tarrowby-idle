---
id: "0768"
title: "Planks are one entry of the list"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0768 — Planks are one entry of the list

## Context

Carpentry listed a recipe of planks for each of the twelve woods, a third of the tab. They are one job on
different logs. The metals of ticket 0665 are folded by the page too, with the rules unchanged.

## Nick input

None.

## Scope

**In:**
- `one_of` on an action, in data: the entry it shares, with its text `entry.<id>`. The loader checks that such work
  has the same skill and tab, takes an item of its own first, and makes one thing.
- The workbench's list shows one row for each entry: the material picked, else the one in work, else the last one
  picked, else the best open one that is held.
- Search, Can make, the count, links and the guide go by entries.

**Out (do not do):**
- The window that picks the material: ticket 0769.
- Other families (lumps, thread, cloth): a decision first.
- The rules, saves and balance: each wood keeps its own action.

## Implementation steps

1. The field and its checks in `crates/rules/src/content/`.
2. `bench_list::shown_of` and the fold in `bench_list::kept`; the row in `pages/workbench.rs`; the guide's aim.
3. Tag the planks, here and in the private files.

Estimated size: about 380 changed lines.

## Acceptance criteria

- [x] Carpentry has one row of planks.
- [x] A link to one wood's planks opens the entry on that wood.
- [x] A look at another wood never changes the running one; the row shows the one that runs.
- [x] A world that saws birch opens on birch.
- [x] The game's private design document says nothing of how planks are listed, so it stays.

## Tests required

- Unit (`crates/rules/tests/content.rs`): the loader's checks.
- Integration (`crates/game/tests/it/one_of.rs`): the row, links, a look at another wood, the default, search, and
  what happens when the logs run out.

## Completion notes

The row's icon is that of the wood in work, and its sheet that of the wood picked.
