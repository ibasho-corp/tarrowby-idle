---
id: "0667"
title: The Tools page lists the tools, and a tool can be picked
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: open
blocked_by: ["0664"]
nick_input: none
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

- [ ] One click picks a tool, with no question. The one that holds is lit.
- [ ] A pick with none of its item left says so.
- [ ] A kind whose work isn't open has a padlock and what opens it.
- [ ] The page is on `scripts/gallery.sh`'s list, and holds with the longest names.
- [ ] The GDD part this changes is updated (`05-screen-progression-and-scope.md`).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- The rows are walked, not listed; a click sends `SettingCmd::Tool`; a scenario in `play.ron` picks the lower of two.
