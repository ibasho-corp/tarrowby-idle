---
id: "0511"
title: What the first critics saw
type: tuning
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0510"]
nick_input: none
completed: 2026-12-21
---

# 0511 — What the first critics saw

## Context

The look is on every page (0504 to 0510). Three critics (an art director, a
first-time player and an originality check) went through the gallery and
listed what breaks it: an unfinished log, metals and woods that share one
picture, fighters that are icons blown up, wrong objects on tools, a
borrowed set of rarity words, no way to stop work, and a guide that doesn't
point. Nick's goal is a demo that is playable and beautiful
([`look.md`](../../docs/design/look.md)).

## Nick input

`None.` The rarity words follow the recommendation of open question Q14 and
stay his to change.

## Scope

**In:**
- The critics' findings, worst first; the title and the rules now on `main`
  (0113, 0211, 0602) merged in.

**Out (do not do):**
- New rules, numbers or content. New names for coins and skills: design
  questions for Nick.

## Implementation steps

1. The art, by script, in the private repository: an icon to each wood and
   metal, the wrong tools drawn again, five figures and their places, a low
   room for six pages.
2. The log, the cards, the fight, the sheets, the bank, the dialogs, the
   strap, the toasts, the guide.
3. The gallery, before and after.

Estimated size: about 1,100 production lines, 2,400 changed.

## Acceptance criteria

- [x] The log has its own page: pictures, tabs, times, a tally, an empty
  state.
- [x] Birch, pine and oak, and iron, tin and copper, are told apart by their
  pictures alone.
- [x] A fighter and every creature of the woodland is drawn whole, and a
  blow shows where it lands.
- [x] Too wounded to fight says when that ends, and it ends then.
- [x] Work is stopped from any page; a card says what a click does.
- [x] The guide lights the next thing to click: the page, the tab, the card.
- [x] No sale is the lit button, and a rare thing or the last tool of its
  kind is asked about.
- [x] The player reads no set of names from another game.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: coins by kind, the log's lines and ages, the portraits of the
  content's creatures.
- Integration: the healing's countdown against the rules, the sale's
  question, the header's Stop, the guide's light, a missing material's link,
  the log's tabs, the sheets' skills.
- Scenario: the log's page.

## Completion notes

Done, with these left as they were and why:

- **Six decimals** stay in a skill page's head (`ui.md`: the decimals are the
  point). The gains rising beside it have four, and say whose they are.
- **Coins** keep iron, copper, silver and gold by hundreds; the letters gave
  way to coins drawn beside each count. A coin of our own is a design question.
- **The skill tree's names and groups** are as they were; the skills nothing
  in the game raises yet are now counted in a line, not listed.
- Stamina is the one meter shown: nothing in the demo can be eaten, and Rested
  isn't built (0441).
- Starting tools aren't locked by default, which would be a rule; selling the
  last of a kind asks first.

GDD: parts 05 and 06 updated.

### For the next playtest

- Whether Rare, Masterwork and Fabled are the words (Q14).
- Whether the guide's light helps or nags.
- Whether a shop with two free crude tools on a second row is seen.
