---
id: "0643"
title: The web page shows how far the game has come
type: feature
milestone: M4 Release
model: opus-5.6 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0643 — The web page shows how far the game has come

## Context

The web page is black until the program (12.9 MB) has come and started: more than 5 seconds at
20 Mbit/s in a headless browser. The engine draws a bar while the pack comes, but the pack
is fetched beside the program and is there first, so the bar never shows. A player may take
the black page for a broken one.

## Nick input

None.

## Scope

**In:**
- The page shows a bar and the game's name from the first moment until the game draws.
  `scripts/web-build.sh` already writes the icon into the engine's page; a bar can go in the
  same way. If the engine's page gets one of its own, that is taken instead.

**Out (do not do):**
- A smaller program.

Estimated size: about 60 changed lines.

## Acceptance criteria

- [ ] With the program slowed to 2.5 MB a second, the page is never black for longer than
  a second.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- By hand, in a headless browser with a slow server.

## Completion notes

*(Filled in by the session that completes the ticket.)*
