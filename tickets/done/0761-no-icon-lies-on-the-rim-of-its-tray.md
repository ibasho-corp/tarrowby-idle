---
id: "0761"
title: "No icon lies on the rim of its tray"
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0761 — No icon lies on the rim of its tray

## Context

In the bank a rare thing's icon lay over the top of its rim: the icons began 2
pixels under the tray's top, and the rim is 4 wide.

## What was done

- The icons of the bank, the pantry and the hold begin where the rim ends. They
  keep their size, and one place with names and with qualities.
- Every other tray with a rim of rarity has its icon inside it already; a test
  holds that now.
- The first of two lines of a name still lies on its dark plate over the icon's
  foot: the tray has no room for the icon and two lines.

## Acceptance criteria

- [x] No pixel of an icon that is seen lies on a rim, for every item, in the bank
      and the pantry, with names and with qualities, and in the hold.
- [x] A quality and a name of one line are clear of the icon.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
