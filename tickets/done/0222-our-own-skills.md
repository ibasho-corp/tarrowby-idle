---
id: "0222"
title: Our own skills
type: content
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0219"]
nick_input: none
completed: 2026-12-22
---

# 0222 — Our own skills

## Context

The game had all 129 skills of the source MMO, under the same parents and with
the same links to the characteristics. This ticket cuts and merges them and
reworks the tree. Nick, 2026-12-22: "ok so we prob cut SOME", then of the list
of cuts and merges: "mostly agree, I kinda like paving, exorcism, and
preacching, well, what can we turn these 3 into instead", and "Go ahead" to the
three new skills.

## Nick input

None: answered above. His words and the list are in `docs/design/skills.md` §5.

## Scope

**In:** the cuts, the merges and the three new skills in the tree, its text and
its icons; everything that names a skill that went; parents and characteristics
of our own; the Arms page with fewer rows; tickets 0227 to 0229 for the new
skills; the design documents and the GDD.

**Out (do not do):** any rule or page for the new skills; carrying old levels
over (Nick: "we dont rly need this I was the only one playtesting"); the
characteristics themselves; improving (0220).

## Acceptance criteria

- [x] 85 skills: 11 cut, 3 replaced by new ones, 31 merged, 2 that were only
      parents gone.
- [x] No content, text or icon names a skill that went (the tests' own tiny
      content keeps its made-up ones).
- [x] Each skill trains one main characteristic (2%) and a second (1%).
- [x] The three new skills have a name, a sentence and a hidden page, and the
      skill tree lists them first under "Not started yet".
- [x] Every skill's id is the name it shows.
- [x] The pacing bots' targets come out as before.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `every_skill_trains_two_characteristics_and_those_to_come_wait`.
- `arms_and_tools_show_every_hosted_skill_and_character_its_tree`: the three
  to come first, in order, with their sentences, in a list that scrolls to them.
- `the_arms_page_shows_what_is_in_hand_and_changes_it`, on the merged skills.
- `a_page_with_no_skill_warns_on_stand_ins_and_refuses_a_private_build`: the
  character page is the one that may host none.
- `the_lead_skill_and_the_characteristics_show_their_levels`: a sheet has none.

## Completion notes

**The tree** is in [`roster.md`](../../docs/design/roster.md) §5: each skill
with its parent and its two characteristics. 38 skills have a parent (91
before); 25 of those keep the one they had, such as Baking under Cooking.

**Decided on the way** (the agent's, in the spirit of the list):

- *Nature* and *Tools* had no work of their own and were only parents, so they
  went with the old tree. The character page hosts no skill now: it shows all.
- Ten names changed: Joinery, Boatbuilding, Charcoal burning, Herb picking,
  Remedies, Dyes and salves, Livestock, Taming, Devotion, Jewelry making. The
  page of Ropemaking has its name.
- The ids follow the names (`herb_picking`, `joinery`, `footwork`...), in the
  content, the icons and the cookbook's table, while no save has to be carried
  over. The tests' own tiny content keeps its ids: its frozen saves hold them.
- Healing gets work of its own in the roster (healing covers, deep wounds), so
  it isn't only First aid's parent; Mapmaking surveys on cloth, not papyrus.
- Polearms shows a halberd and Hammers a maul: they looked like the Shovel and
  the Hammer of the Tools page.
- A sheet (Arms, Tools) shows no level in the sidebar: it was its first skill's,
  which says nothing of the rest.
- The Arms page is one list, its eight skills under one heading.
- A new character's 1.7 in Hatchet is now 1.7 in Axes.

**Old saves:** nothing is carried over. A save from before keeps the ids it no
longer knows aside, as for any retired id, and the merged skills start at 1.

**Pacing,** ten players a persona over seven days, by the middle one: every
target reads the same before and after (first kill 12m03s, first tool made
7m06s, Woodcutting 50 in 8h58m, Mining 50 in 10h03m). Over all first times the
middle change is nothing for every persona but the forager, 1% sooner.

**Left for Nick:** seven more skills could merge into their parents, for 78 in
all (`roster.md` §6); the ten names; Nature and Tools; whether
*Hammers* should be *War hammers*, one letter from the tool skill *Hammer*.

GDD: parts 01, 03, 05 and 06 and its README, in the private pull request, which
must merge with this one: its icons and this content name the same skills.

### For the next playtest

- Whether one skill for every axe, felling trees included, feels right: chopping
  makes you better at fighting with a hatchet.
- Whether the new names read well.
