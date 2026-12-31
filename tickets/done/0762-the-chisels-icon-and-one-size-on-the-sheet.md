---
id: "0762"
title: "The chisel's icon, and one size of picture on the sheet"
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0762 — The chisel's icon, and one size of picture on the sheet

## Context

The flint chisel's icon looked far smaller than others on the bank's sheet. Its
picture was a thin line, 71 pixels where most items have about 160, and the
sheet drew pictures at six, four or three times their size, by how much there
was to say of the thing.

## What was done

- The seven stone chisels have a stouter picture, 107 pixels (private files).
- An item's sheet draws its picture at four times its size. Where facts and
  buttons need room, the ring goes first, then the name stands beside the
  picture. Only the few with no room even so have it at three times.
- The words about a thing are left out no sooner than before.
- The sheet of the whole bank keeps its large picture.

## Acceptance criteria

- [x] Over all items the picture is 64 pixels wide, or 48 for fewer than one in 25.
- [x] The flint chisel, the stone chisel and the hatchet have it at 64.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
