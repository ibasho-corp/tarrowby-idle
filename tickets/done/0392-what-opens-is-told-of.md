---
id: "0392"
title: What opens is told of, and what is closed says why
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0390"]
nick_input: none
completed: 2026-12-23
---

# 0392 — What opens is told of, and what is closed says why

## Context

Skills opened in silence, on tabs that were not drawn until then.

## Nick input

Decided (2026-12-23): "make it more apparent when a skill opens like forestry".
Woodcutting keeps its page's name; its tabs are Woodcutting, Forestry and Grove.

## Scope

**In:** a page or a skill that opens is told of once: a larger toast with what it is
and where, a click goes to its tab; a line in the log and the away report; the
word New on its row of the menu, its group when folded, and its tab, until it is
looked at. What opens at once is one toast. Skills beside a page's first one are
told of after six jobs there, when the guide has moved on. Closed tabs are drawn
with a padlock and say what opens them under the pointer; the skill tree says it
for every closed skill. All kept in the save.

**Out (do not do):** a page that lists all that is still to come.

## Acceptance criteria

- [x] A new world says nothing of what it has, and an old save is told nothing.
- [x] Forestry is told of after the first birches.
- [x] No mark is told by its colour alone.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/it/news.rs`.

## Completion notes

`shell/news.rs` holds it all. The rules know nothing of it: the save has one more
text of the game's own, as the guide's.
