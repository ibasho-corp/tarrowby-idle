---
id: "0748"
title: "Tailoring, Thievery and Devotion are no skills"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: done
completed: 2026-12-30
---

# 0748 — Tailoring, Thievery and Devotion are no skills

## Context

Three skills had no work of their own: they rose by a fifth of what the skills under them gained, and gave a
tenth of their level back. Design: `docs/design/skills.md` §5.

## Nick input

Decided on 2026-12-28: they are names of pages alone. Devotion becomes a level raised at the shrine.

## Scope

- Tailoring's page has Cloth tailoring and Leatherworking, Thievery's Lockpicking and Stealing, the Shrine Prayer
  and Channeling. Each is a skill without a parent. There are 48 skills.
- An old save loads and keeps the levels and lessons of the six. What the three gave by themselves is gone: their
  level and the tenth of it that helped. Lessons in them are paid back, and the log names them once.
- The menu and the header show the first skill's level on such a page, as they do on Wayfaring.
- Devotion as a level at the shrine is written down in `docs/design/spirit.md` §2.

## How

- Content: the three rows, their words and icons go; `old_ids.ron` has what they were called, and no `renames`.
- Game: a locked skill's line no longer looks at the skills under it.

## Out of scope

- The shrine, prayer, thieves' work: none is built yet.
