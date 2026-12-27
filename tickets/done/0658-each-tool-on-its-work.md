---
id: "0658"
title: "Each tool on its work"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0516"]
nick_input: resolved
completed: 2026-12-25
---

# 0658 — Each tool on its work

## Context

After panning, every motion was drawn as a strip and looked at. Many borrowed
one that didn't fit, or had a tool beside its work: a hatchet's icon in the air,
two arms over a cow's back, a mortar with no pestle, two arms across each other
over a string.

## Nick input

"panning the brook animation looks ridiculous", "stone cutting animation looks
provocative" (2026-12-25, after playing).

## Scope

**In:** every motion of the cards, the workbench and the upgrades; checks that
hold for new ones.

**Out (do not do):** the yard, the fights, which lean and flash as before.

## Acceptance criteria

- [x] Felling and mining swing a tool drawn for it into the trunk and the rock.
- [x] Tapping, peeling, picking and cutting from a bough, milking, shearing,
      shoeing, paring hooves, weaving, mixing, dipping, scraping and setting
      stones each have a scene of their own.
- [x] Stone is a squared block, split by a chisel that stands on it. The churn
      is turned by a crank, dough is rolled with a pin, a stick is shaved lying
      on the bench, the pestle goes round.
- [x] A kind of work with no motion chosen for it fails a test.
- [x] A tool more than three pixels from its work fails a test.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `view/work.rs`: `every_kind_of_work_has_the_motion_chosen_for_it`.
- `skin/glyph/work/tests.rs`: `each_tool_meets_what_it_works_on`.

## Completion notes

- `skin/cards.ron` has a mark for a picture: where the work goes on, how wide,
  and the animals' heads. A scene's focus is that mark at every size of card.
- `meets` in the tests has an arm for every motion, so a new one can't compile
  without saying where its tool meets its work.
- `bash scripts/gallery.sh <folder> motions-kinds-0` (to 3) shows one action of
  every kind with its id, but for the grove's, the pens' and the plots', whose
  pages show no motion.
- From the review: what is hunted is drawn whole and fine
  (`ranch_animals.py`), the shears are scissors, and healing lays the remedy on
  the wound where a cloth rubbed a bare arm.
  `no_work_shows_the_sign_of_a_missing_picture` reads the icons of every
  action's work.
