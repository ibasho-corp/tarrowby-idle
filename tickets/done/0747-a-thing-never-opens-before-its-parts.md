---
id: "0747"
title: "A thing never opens before its parts"
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0747 — A thing never opens before its parts

## Context

A playtester could make the iron shortsword at Blacksmithing 1 and its blade at 6. Design:
`docs/design/skills.md` §4.

## Nick input

None. Asked for on 2026-12-28: mended everywhere, and so that it can't come back.

## Scope

- What work needs can be had no later than the work opens: parts, kinds of part, tools, stations, and
  what those need in turn. The same work in a better material opens no earlier.
- The content's check names the product, the part and both levels. It fails a build with the private
  content and warns on the public stand-ins, as the check of what nothing gives does.
- The breaches there were are mended.

## How

- Rules: `content/opens.rs` works out from which level each item and station can be had, over whole
  chains; `content/validate.rs` reports what opens before that. A template can say the least a sum may
  be (`{m.rank+1>lump}`).
- Content: a tool is put together from the level of its head; a metal is smelted from the level that
  mines it, a wood sawn from the level that fells it; arms, armor and jewelry never open before their
  metal (`lump`). The first work of a trade keeps its level and asks for the other skill beside it.

## Out of scope

- How hard things are to make: it moved only with a level that moved by five or more, and with what the cloth and
  leather table works out.
- What a corpse asks for: Butchery cuts whatever a fight left.
