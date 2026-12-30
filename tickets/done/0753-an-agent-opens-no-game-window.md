---
id: "0753"
title: A coding agent opens no game window
type: infra
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0753 — A coding agent opens no game window

## Context

An agent ran `target/debug/tarrowby-idle.exe check-leaks` and two more like
it, taking the game's program for its tools. The game ignored the words and
opened on Nick's screen three times while he worked.

## What was done

- A debug build started from a coding agent's shell (Claude Code, Codex,
  Cursor or Gemini, by the variables they set) prints one line that says why
  and what to use instead, and exits with an error before it touches a file.
- `GAME_WINDOW=1` allows the window, for when the person there asked for it.
- A release build, an export, the engine's start check, the tools and the
  tests are as before.
- `AGENTS.md` rule 16. The wish for the engine is in `engine-notes.md`.

## Acceptance criteria

- [x] The decision is a pure function, tested without starting the game.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).
