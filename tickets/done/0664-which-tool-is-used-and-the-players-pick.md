---
id: "0664"
title: Which tool is used, and the player's pick
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0663"]
nick_input: none
completed: 2026-12-25
---

# 0664 — Which tool is used, and the player's pick

## Context

The game used the tool of the highest quality, with its rarity counted in. With metals that are good at different
work the player needs a say.

## Nick input

None: decided (`docs/design/quality.md` §4, *Which tool is used*).

## Scope

**In:** `gear::tool_rank`; the picks for all work and for one skill's (`SettingCmd::Tool`), kept in the save;
`gear::best_tool` for every caller; `in_use::Role::ToolFor`; the words of the bank and the tool at a page's head
follow it.

**Out (do not do):** a way to pick on screen (0667, 0668).

## Acceptance criteria

- [x] What is in use, the plan, the forecast and the work name the same tool.
- [x] A pick holds live, away and however time is split; it waits when the last of its item goes.
- [x] A save without a pick is written as before; what no longer fits is dropped on loading.
- [x] The bots do the same as before.
- [x] The GDD says it (`01-skills-and-quality.md`).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/metal_tools.rs`; `props/refusal.rs`; `crates/game/tests/in_use.rs`: the same tool named
  everywhere, and only the rule compares tools.

## Completion notes

The player's own pick is told of by no notice. A skill's pick may be "the best one", over another for all work.
