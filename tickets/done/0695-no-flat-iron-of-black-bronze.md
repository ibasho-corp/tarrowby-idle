---
id: "0695"
title: Leave out the black bronze flat iron
type: chore
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: ["0665", "0669"]
nick_input: none
completed: 2026-12-25
---

# 0695 — Leave out the black bronze flat iron

## Context

Black bronze gives a chance of a second one of what is made or gathered
([`smithing.md`](../../docs/design/smithing.md) §2). A flat iron is used for nothing but upgrading cloth, and an
upgrade has no second one. So this tool cost a rare metal and did no more than an iron one.

## Nick input

None. Decided on 2026-12-25: it is left out.

## Scope

**In:** the tool and its recipe go; a test that no tool is made in a metal that does nothing for its work; the
documents.

**Out (do not do):** a new effect for black bronze; other tools.

## Acceptance criteria

- [x] The game has no black bronze flat iron: no item, no recipe, no sign.
- [x] Every metal helps some work of each tool made of it.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/metal_tools.rs`: `each_metal_helps_some_work_of_its_tool`; the tests of every metal know the
  one tool that isn't made.

## Completion notes

- The Tools tab has 137 recipes, one fewer. In black bronze it lists 22, in each other metal 23. The Tools page lists
  kinds of tool, and a flat iron is still one.
- No casket holds black bronze tools, no shop sells them and no other content names this one.
- The tool was never in a demo, so no save holds one and nothing is paid for it.
- Its picture went with the run of the skin's script in ticket 0697.
- Tests changed: five tests of `metal_tools.rs` went over every tool in every metal and now leave this one out
  (`made_of`). The count of tools and heads with a picture of their own is 114 (was 115).

GDD: part 01, "Tools come in six metals".

### For the next playtest

- Smithing, Tools, Black bronze: no flat iron in the list.
