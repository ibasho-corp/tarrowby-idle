---
id: "0669"
title: Every metal is worth its tool
type: chore
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: open
blocked_by: ["0665", "0668"]
nick_input: none
---

# 0669 — Every metal is worth its tool

## Context

With the tools in the game, what each metal is worth has to be measured on the real content.

## Nick input

None.

## Scope

**In:** a table of what an hour brings with each metal at skill 25, 50 and 85, by a test; the bots' runs, and the
blacksmith's pace against the other crafts; the documents brought up to date.

**Out (do not do):** new effects.

## Acceptance criteria

- [ ] Each metal beats iron of its quality in some work, and none is best in every kind of work at 50.
- [ ] A new tool of the next metal doesn't beat an upgraded one of the last at once.
- [ ] The bots that own no metal tool play as before; the blacksmith is within the bands of the other crafts.
- [ ] `docs/design/smithing.md`, `quality.md` and `ui.md` and the GDD say what is built.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/metal_tools.rs`: the table; 12 hours away and live with all metals in use.
