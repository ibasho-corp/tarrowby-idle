---
id: "0742"
title: "Small faults that the reviews of 0.6.3 found"
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-28
---

# 0742 — Small faults that the reviews of 0.6.3 found

## Context

The reviews of 0.6.3 found no blocker, and some small faults. The worst: tools and stacks could get lost when a save was
opened in a build that doesn't know an item.

## Nick input

`None.`

## Scope

- Loose tools and each bundle of them, and a loose stack and its bundles, all wait when the build doesn't know the item:
  each has a key of its own among the orphans. A build that knows the item again has them all, loose.
- A thing by itself that an edited save numbers as the plain copies are numbered waits like an unknown one, and the
  others of its bundle come loose.
- The best unit known of a stack from before the fine bands stays known where the rest is as good to the whole point.
- What a thing took over is still told in a report from before its skill or its ware was renamed.
- The report of a time away tells of a repaired thing once. Things of one item are told together: a thing that was as
  new and is used again has another number, so two saws can't be told from one saw repaired twice.
- The guide's bundle of crates counts the kind of crate nearest a bundle, not a rare one beside them.
- A misspelled kind of tool in `tool_practice` is an error (a warning on the public stand-ins, which lack two kinds).
- Metal's hint says "items", as it stands on weapons, armor and jewelry too.
- The made-up items of a test are of silver. Amounts worked out from private content go from three tickets and ADR-0018.

## Out of scope

- `check-leaks` compares no private words: `shuyi.ron`'s `leaks` lacks `text: ["files/content/text/**/*.ron"]`. With it,
  8 lines that are in both repositories must be reworded first.
- All of 100,000 things chosen at once takes 3.1 of the 4 ms there are.

## Acceptance criteria

- [x] Unknown goods there and back three times, the odd numbers, the old best unit and the renamed roles
      (`crates/rules/tests/saves/main.rs`).
- [x] The forecast of a road counts what comes back (`crates/rules/tests/roads.rs`), lost in ticket 0708.
- [x] When every load ends, told and done (`crates/game/tests/ends.rs`).
- [x] The repaired saw's one row (`crates/game/tests/upgrade.rs`), the crates (`crates/game/src/shell/guide.rs`), the
      misspelled kind (`crates/rules/tests/content.rs`).
