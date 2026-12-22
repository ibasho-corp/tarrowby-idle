---
id: "0303"
title: Plain words in the guide and on every page
type: content
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0303 — Plain words in the guide and on every page

## Context

Nick, playing the third build: "Into the hill" with "bring up iron ore" reads
weird; he wasn't sure players would know what "Time away that counts" is; the
guide's arrow looks cut off; the Knacks tab is empty and he couldn't tell what
a knack is.

## Nick input

None left. Knacks are called Talents ("yes this is more natural"), and the
quality box says Skill, Material quality and Tool bonus at his word.

## Scope

**In:** the guide's goals and about a hundred other lines, by the rules of
0302 (`docs/design/naming.md` section 5); the arrow's rim; the Knacks tab goes until
there are some to show (T41).

**Out (do not do):** names of places, creatures and skills.

## Acceptance criteria

- [x] Each goal says what to do, and its line where.
- [x] No word is cut short on any page (`no_word_of_a_page_is_cut_short`).
- [x] The GDD needs no change: no game system changes.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The existing guide and page tests.

## Completion notes

The offline limit is "Max offline progress", the genre's usual words.
