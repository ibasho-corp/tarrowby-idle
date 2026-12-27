---
id: "0666"
title: The metal tools' pictures
type: content
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0665"]
nick_input: none
completed: 2026-12-25
---

# 0666 — The metal tools' pictures

## Context

The metal tools need icons of their own, and pictures in the character's hand at work.

## Nick input

None.

## Scope

**In:** an icon for each tool and head, dyed by its metal as the weapons' are, with the haft left as wood; the tool
in the hand at work; the iron picture where one lacks.

**Out (do not do):** new drawings of tools.

## Acceptance criteria

- [x] Iron, steel and hard silver tell apart at the bank's size, looked at side by side.
- [x] No hand is ever empty at work that takes a tool.
- [x] The sheets stay within the size `it/gpu.rs` allows.
- [x] No picture is committed to this repository.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Every tool and head has an icon of its own.

## Completion notes

- The scripts are in the private repository (`docs/art/raven_picks.py`, `own_props.py`). The iron tools are on iron's
  shades too, or steel looked the same. Hard silver is a little green, as its lump is not steel's blue.
- The needle and the chisel at work were props of one color; they are the tool in use now.
- A tool with no picture in the hand is held as the plain one of its kind.
