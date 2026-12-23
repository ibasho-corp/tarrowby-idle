---
id: "0524"
title: The release web build starts, and its export ends
type: bug
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0524 — The release web build starts, and its export ends

## Context

Measured in headless Edge at the engine's pin (`engine-notes.md`, the last
notes):

- `cargo shuyi export web --release` builds a page whose game stops with "the
  game didn't load". The page streams `tarrowby-idle.pack` as the game starts,
  and the engine's `BasicGame::start` reads every file at once without waiting.
- On Windows the same command crashes in `wasm-opt` unless
  `BINARYEN_CORES=1` is set.
- The web export shipped the music twice and refused itself. Fixed here in
  ticket 0520 by giving `export.beside` the same path as `web.music`; the
  engine should compare the names the folders ship under.

**Until then** the web game is published from `cargo shuyi web --release`,
which embeds its files and starts.

## Nick input

**Sign-off:** two engine pull requests (the `engine-change` skill), one
sentence each: the short path waits for its pack before it reads it; and the
export tries `wasm-opt` again on one core when it crashes, and says so.
*Default: ask when the web build is next worked on; publish from `cargo shuyi
web --release` meanwhile.*

## Scope

**In:**
- The engine changes above, and the pin move.
- A CI job that opens the exported page in a headless browser and waits for the
  title.

**Out (do not do):**
- Setting `export.wasm_opt: optional`: an unoptimised program could ship.
- A loader of our own in `run()`.

## Implementation steps

1. Engine: `BasicGame::start` through `Start::in_steps`, waiting until
   `bundle().arrived("")`, its `made()` worked out after that.
2. Engine: `in_web_build` compares the shipped name with `web.music`.
3. Engine: `RealWasmOpt::optimize`'s second try.
4. The game: the pin, the CI job, the notes taken out.

Estimated size: about 250 changed lines, engine and game.

## Acceptance criteria

- [ ] The exported web page shows the title in a headless browser on CI.
- [ ] `cargo shuyi export web --release` ends without a variable set on Windows.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Engine: a pack that arrives late; two folders of one name. The CI job itself.

## Completion notes

*(Filled in by the session that completes the ticket.)*
