---
id: "0754"
title: "The Almanac's slowest pages take half the time"
type: chore
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0754 — The Almanac's slowest pages take half the time

## Context

`it_is_quick` wants every page of the Almanac made within 1 ms. The longest (a hammer names 367 works, Cooking 700)
came to that on GitHub's machines, so the check failed now and then.

## Nick input

`None.`

## Scope

- Each row looked its name up by a key put together anew, in the UI's texts and then in the content's. The Almanac
  now holds the names of items and actions, with their keys.
- "Needs Blacksmithing 42" is put together from parts filled in once for each skill, with no text kept for each level.
- What opens a skill asked of each of its works whether the skills it waits for can rise, which looks at all their
  work, and sorted the answers by copies made anew at each comparison. Each skill is asked about once now.
- What goes with an item is looked for among what is made on the same tab, not among all items; the tools a skill's
  work takes are in the index; the bonus to prices is added up once a table.
- A row's note is no longer copied to find rows that are there twice, a station is asked for only where all else is
  met, and a lump's page looks at the material before the index.
- `it_is_quick` is in a test file of its own, `almanac_quick.rs`: cargo runs those one after another, so none of the
  Almanac's other tests is timed with it. Its limits are the same.

Measured here, the least of 40 runs: Cooking 0.54 ms before and 0.32 after, the hammers 0.33 and 0.17, all pages
together 168 and 96. The index takes about 4 ms, as before.

## Out of scope

A row's own texts: to share them between rows, not copy them, would change the type of every view.

## Acceptance criteria

- [x] Every page is the same to the byte, in a new world and in one that knows every dish.
- [x] `it_is_quick` passes with its limits as they were.
