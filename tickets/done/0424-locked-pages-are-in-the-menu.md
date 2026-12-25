---
id: "0424"
title: Locked pages are in the menu, with a padlock
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0424 — Locked pages are in the menu, with a padlock

## Context

Nick looked for Roadbuilding while playing early demo 16 and it was not in the
menu: "I thought u already said, no more hiding skills, only a padlock". Tabs
had padlocks already (ticket 0392). Whole pages, and some things inside pages,
were still left out until a level was reached.

## Nick input

`None.` The rule is his (2026-12-24). It is in `docs/design/skills.md` §9, and
answers questions 26 and 28 of `docs/design/open-questions.md`.

## Scope

**In:**
- Every page with something in this version is in the menu from a new game's
  start, dim and with a padlock until it can be used.
- A locked page's own body: what it is for, what opens it, how far the player
  is, a button to the work that gets there, and what waits on it.
- The same rule where the fault was found elsewhere (Completion notes).

**Out (do not do):**
- Recipes to discover and rare finds: finding them is the game.
- A new layout of the menu.

## Acceptance criteria

- [x] A test names every page and says if it is open, locked or empty in a new
  game, so none is left out unseen.
- [x] Pointing at a locked page says what opens it, and a click shows it.
- [x] Nothing starts from a locked page.
- [x] The notice of a page that opens stays, and its row says New.
- [x] A group of padlocks alone is folded at first and says how many they are.
- [x] The guide's next page is in sight on a 1280x720 screen.
- [x] An old save has the padlocks, and no false news.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Integration: `tests/it/closed.rs`.
- Scenario (`play.ron`): a locked page says what opens it.

## Completion notes

- `view/sidebar.rs` has `Standing` (open, locked, empty). What opens a page is
  read from the content by `pages/closed.rs`: the levels its first works ask for
  of skills that can rise now, so a page is never said to open at a level of its
  own skill. Several ways are each told, with a button each.
- Also hidden before, and now shown with a padlock: Homestead, Collection, the
  seed stall, free tools whose work isn't open, the ranch's den, the ores past
  the next three, and corpses never had. Buttons that lead to a skill's work or
  to where a thing comes from now lead to a locked page too.
- Gear is open from the start: the first sword and shield are on it.
- Unchanged: the skill tree already named what opens each skill.
- The menu scrolls to the page of a new goal of the guide, once.
