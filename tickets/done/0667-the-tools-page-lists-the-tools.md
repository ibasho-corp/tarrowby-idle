---
id: "0667"
title: The Tools page lists the tools, and a tool can be picked
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0664"]
nick_input: none
completed: 2026-12-25
---

# 0667 — The Tools page lists the tools, and a tool can be picked

## Context

The table and the rules are in `docs/design/smithing.md` §2 and `docs/design/quality.md` §4. The rules are built
(0663, 0664). Nothing on screen picks a tool. The Tools page shows skills, so a file or a needle has no row.

## Nick input

None.

## Scope

**In:** a first tab on the Tools page with a row for each kind of tool some work takes; for the kind picked, the tool in use
and what may be picked: the best one, or an item owned, for all work or for one skill; the widget that shows this, to
be used at a page's head too (0668).

**Out (do not do):** the head of a page (0668).

## Acceptance criteria

- [x] One click picks a tool, with no question. The one that holds is lit.
- [x] A pick with none of its item left says so.
- [x] A kind whose work isn't open has a padlock and what opens it.
- [x] The page is on `scripts/gallery.sh`'s list, and holds with the longest names.
- [x] The GDD part this changes is updated (`05-screen-progression-and-scope.md`).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The rows are walked, not listed; a click sends `SettingCmd::Tool`; a scenario in `play.ron` picks the lower of two.

## Completion notes

The page has two tabs: Tools (new, first) and Tool skills (the sheet it had). The window is the list of 0661 with one row lit
(`pages/tool_pick.rs`, `AllowView`), opened from the page and, with 0668, from a page's head. An item has one row, whatever the number held.

The game's own pick changed: a metal counts only at work it helps (`gear::tool_rank` takes the work, `gear::Work`).
So a skill may use two tools at once; `rules::in_use` names both. For each kind and skill the content keeps one
piece of work for each way the metals help (`Content::tool_work`).

Tests: `crates/game/tests/tool_pick.rs`, `a_metal_counts_only_at_work_it_helps` in `crates/game/tests/metal_tools.rs`,
`fits::` with the longest names, and three scenarios in `play.ron`.
