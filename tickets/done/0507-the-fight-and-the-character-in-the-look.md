---
id: "0507"
title: The fight, the sheets, the character and the settings in the look
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0505"]
nick_input: none
completed: 2026-12-21
---

# 0507 — The fight, the sheets, the character and the settings in the look

## Context

0505 put the shell in [`look.md`](../../docs/design/look.md)'s look and left
the pages' bodies in the console's letters. This repaints the combat page,
the Arms and Tools sheets, the character page and the settings, and makes a
fight something to watch. [`combat.md`](../../docs/design/combat.md) names
the threat words (Easy, Fair, Hard, Deadly) the list now shows.

## Nick input

`None.`

## Scope

**In:**
- Combat: large portraits, what each side can do in numbers, blows seen
  where they land, the fallen foe, the fight's spoils, its last blows in
  words, a threat word on every creature.
- The sheets, the character page with what the character has done, its
  weapon and best skills, the settings.

**Out (do not do):**
- New rules, creatures or art; sounds; modes, stances, armour (T24, T47).

## Implementation steps

1. What the pages show, in their views; then their painters, with the kit.
2. Look at every page and state, and improve it, at least four times.

Size: about 2,700 changed lines, measured; no estimate was written before
the code, so there is no ratio to judge.

## Acceptance criteria

- [x] The four pages are painted with the kit alone, in the look's letters.
- [x] A blow, a miss, a kill and a drop each show on the page as they happen.
- [x] Every area and creature is reached by scrolling, however many.
- [x] The ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the threat's bands, who leans and who is knocked back, a long list
  scrolled through, the sheet's columns.
- Integration: the spoils add up and start afresh, stronger creatures are
  the greater threat, the goldens of each view.
- Scenario: a click on a creature fights it and its blows are told; Flee
  ends it.

## Completion notes

Done as scoped. In passing:

- The view tells a foe's prefix apart from its name, so no "Sickly Large
  rat"; the last kill's line lists drops without their quality, which the
  toast and the bank tell.
- The settings call the toasts "Notices to show".
- A sheet of few skills (Tools) shows them as tiles, one of many (Arms) as
  lines; the skill tree's lines are 34 pixels, so it scrolls further.

GDD: no system change.

### For the next playtest

The agent's starting rules:

- The threat word weighs the wounds a kill is expected to cost, as the
  character is now, against the line it flees at: under a tenth Easy, under
  35% Fair, under all of it Hard, else Deadly. A new character finds the
  rat Easy, the boar Hard, the wolf and the bear Deadly.
- The spoils gather over one fight, through every kill, and are cleared
  when the next fight's first foe comes. Going from one creature to another
  without stopping is one fight.
