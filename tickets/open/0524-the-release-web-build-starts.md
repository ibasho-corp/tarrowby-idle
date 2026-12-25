---
id: "0524"
title: CI opens the release web build in a browser
type: bug
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0524 — CI opens the release web build in a browser

## Context

The packed web build (`cargo shuyi export web --release`) used to stop with "the game
didn't load": the engine read the pack before it had arrived. The engine pinned on
2026-12-24 (ticket 0640) waits for it, and ticket 0642 made the packed build the one that
is published, after a look at it by hand in a headless browser. Nothing on CI would tell if
it stopped starting again.

`export.beside` and `web.music` are still told apart by path (`engine-notes.md`); ticket
0520's way round it holds.

## Nick input

None.

## Scope

**In:**
- A CI job that runs `scripts/web-build.sh`, opens the page in a headless browser and waits
  for the title. It holds the private files, so it uploads nothing and caches no `target/`.

**Out (do not do):**
- Setting `export.wasm_opt: optional`: an unoptimised program could ship.

Estimated size: about 120 changed lines.

## Acceptance criteria

- [ ] The exported web page shows the title in a headless browser on CI.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- The CI job itself.

## Completion notes

*(Filled in by the session that completes the ticket.)*
