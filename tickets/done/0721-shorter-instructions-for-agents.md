---
id: "0721"
title: Shorter instructions and a light helper for coding agents
type: infra
milestone: M2 All skills
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0721 — Shorter instructions and a light helper for coding agents

## Context

`AGENTS.md` is loaded into every step of every agent. A third of it
repeated what the skills hold, or what `cargo shuyi --help` says. A helper
agent also started with every tool of the session, most of which a build
never uses.

## What was done

- `AGENTS.md` keeps every rule, with its number, and the headings other
  files point to. The steps that `shuyi-private-files`, `content-change`,
  `run-gates` and `shuyi-gates` already hold are left to them.
- `.claude/agents/builder.md`: a helper with only the tools a build needs,
  which doesn't wait on the full gates.

## Acceptance criteria

- [x] No numbered rule changed.
- [x] Every `AGENTS.md` heading that a skill names still exists.
- [x] `cargo shuyi check-skills .claude/skills` passes.
