---
id: "0642"
title: The web build is run through wasm-opt and has its icon
type: infra
milestone: M4 Release
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0640"]
nick_input: none
completed: 2026-12-24
---

# 0642 — The web build is run through wasm-opt and has its icon

## Context

The web game was published from `cargo shuyi web --release` with everything in one program,
as the packed export didn't start (0524) and `wasm-opt` crashed here. The engine waits for
the pack now.

## Nick input

None.

## Scope

**In:**
- `bash scripts/web-build.sh`: one zip to upload, the program run through `wasm-opt`, the
  files in a pack beside it, the game's icon on the page.
- `BINARYEN_CORES` in `.cargo/config.toml`, so that `wasm-opt` ends on Windows.

**Out (do not do):**
- The page resting between frames (0525): the new engine still draws the picture again in a
  frame that isn't due, and its page can't be changed from here.

## Acceptance criteria

- [x] The packed page shows the title and starts a game in a headless browser.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- By hand, in a headless browser: the title, New game, a reload.

## Completion notes

The program was 20.6 MB with every file in it. It is 12.9 MB now, 15.0 before `wasm-opt`,
with a pack of 5.3 MB beside it. Packed for the way over the net it is 9.1 MB in all, about
what it was (8.6). The pack comes
beside the program and is there before it, so the page is black until the program has come
(ticket 0643). `wasm-opt` takes
about 4 minutes on one core. What is left of 0524 is a CI job that opens the page.
