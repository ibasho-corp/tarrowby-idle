---
id: "0724"
title: "What is needed reads the right way round, a stretch is one circle, and the dig site"
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0724 — What is needed reads the right way round, a stretch is one circle, and the dig site

## Context

The card of a road said "Sand, 14.9K of 103", where 14.9K were in the bank and 103 were needed. The Homestead, a new
plot and a pen used the same words. The card also spoke of a "next stretch" without saying that each circle is one,
and the road to the place for Digging was called "Diggings". Builds on 0227 (roads) and 0615 (what is needed leads to
where it is had).

## Nick input

None.

## Scope

**In:**
- What is needed comes first and then what there is and where: "Needs 103 · 14.9K in bank", or "in pantry". In a narrow
  column that is two lines, and in a list "200 × Iron nails" with "8.2K in bank" at the right.
- The circle of the stretch to lay has a lit rim and fills as its yards are laid. The line below says which it is:
  "Next: Sand, stretch 1 of 5", and "Laying: Sand, stretch 1 of 5" while the work goes on.
- Building a station counts "Steps: 0 of 20", not courses, as upgrading a tool does.
- "Dig Site" on the map and the card, "the dig site" in the names of its three works.

**Out (do not do):**
- The ids `diggings`, `lay_diggings_*` and `course`: saves hold them.
- Any number of a road, a pen, a plot or a project.

## Implementation steps

1. `pages/need.rs`: `counted` says both halves; `skin/need.rs` paints them on one line or two. 2. `pages/roads.rs`: a
grade knows how far its next stretch is; `Kit::filling` paints it. 3. The texts, in the private files too.

Estimated size: about 350 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] Roads, the Homestead, a new plot and a pen say what is needed first, neither half cut or left out.
- [x] The page says which stretch is next, on a road that is open, being laid or locked, and fills no circle on a locked or finished one.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `need::tests::what_is_needed_comes_before_what_there_is`, the bank and the pantry.
- Integration (`it`): roads, homestead, plots and ranch, with nothing in the bank and with a full one.

## Completion notes

The heading "Still needs" on a road's card is now "For this stretch", since each line under it begins with "Needs".
The hint of a pen's Widen button follows the same order: "Iron nails: 24 needed, 16 in bank".

A boat takes ten to thirteen things. They stood in four narrow columns and are now a list of two.

The game has one text size: its console is always 1280 by 720 pixels, and a larger window shows it larger. So the fit
was looked at on that one layout.
