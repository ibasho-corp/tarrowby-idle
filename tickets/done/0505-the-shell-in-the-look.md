---
id: "0505"
title: The shell in the look
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0504"]
nick_input: none
completed: 2026-12-21
---

# 0505 — The shell in the look

## Context

[`look.md`](../../docs/design/look.md) and its kit (0504, ADR-0013) are
in; this puts what is on every page in them, so the page tickets that
follow repaint only their own body. Split from 0504 by size (AGENTS.md rule
10).

## Nick input

`None.` The look is a proposal he confirms or changes in his own time, with
the pictures on the private pull request.

## Scope

**In:**
- The sidebar, the header, the pages' heads with their painted place and
  the lamp, the modals, the menu, the toasts, the gains, the scroll bars,
  hover and held.
- Every page still works on the new layout.
- The gallery draws the kit, hover and held.

**Out (do not do):**
- Repainting the pages' bodies and the title.

## Acceptance criteria

- [x] Every page and state of the gallery paints in the new shell; no list
  lost a row.
- [x] The game passes its tests and reads without the private files.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the regions under both heads, the sidebar's row height.
- Integration: no word of the shell is cut on any page; the goldens.

## Completion notes

Done as scoped. In passing:

- The skill tree is in three wider columns and scrolls: on the shorter page
  its last skills no longer fit in four, and its names were cut there
  before.
- The bank's slots, tabs and search and the shop's tabs are the kit's
  already, since their old frames no longer fit their cells.
- The `look_` debug channels draw a thing under the pointer, held, or the
  whole kit, for the gallery's four new pictures of them.

GDD: no system change (0504 updated the look).

### For the next playtest

- The page's head takes 80 to 144 pixels from every page.
- A gain rises over the page's place, no longer over the toasts.
